use std::{fs::File, io::Read, path::Path};

use serde_json::{Map, Value};

use crate::{ConvertError, ErrorCode, Format, Options, lang::tr};

const MAX_BYTES: u64 = 64 << 20;

fn corrupt(e: impl std::fmt::Display) -> ConvertError {
    ConvertError::new(ErrorCode::CorruptInput, e.to_string())
}

fn internal(e: impl std::fmt::Display) -> ConvertError {
    ConvertError::new(ErrorCode::InternalError, e.to_string())
}

fn structure(message: impl Into<String>) -> ConvertError {
    ConvertError::new(ErrorCode::UnsupportedStructure, message)
}

pub(crate) fn read_text(path: &Path) -> Result<String, ConvertError> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ConvertError::new(
            ErrorCode::LimitExceeded,
            tr!(
                "file teks maksimum 64 MB",
                "text files are limited to 64 MB"
            ),
        ));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| corrupt(tr!("teks harus UTF-8", "text must be UTF-8")))?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

/// Menolak angka JSON yang akan berubah nilainya kalau disimpan sebagai i64/u64/f64.
fn check_numbers(text: &str) -> Result<(), ConvertError> {
    let bytes = text.as_bytes();
    let (mut i, mut in_string) = (0, false);
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_string => i += 1,
            b'"' => in_string = !in_string,
            b'-' | b'0'..=b'9' if !in_string => {
                let start = i;
                while i < bytes.len()
                    && matches!(bytes[i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                {
                    i += 1;
                }
                let token = &text[start..i];
                let exact = if token.contains(['.', 'e', 'E']) {
                    let mantissa = token.split(['e', 'E']).next().unwrap_or_default();
                    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
                    digits.trim_matches('0').len() <= 15
                        || token
                            .parse::<f64>()
                            .is_ok_and(|n| n.to_string() == mantissa && mantissa == token)
                } else {
                    token.parse::<i64>().is_ok() || token.parse::<u64>().is_ok()
                };
                if !exact {
                    let shown: String = token.chars().take(40).collect();
                    return Err(structure(tr!(
                        "angka {shown} terlalu presisi dan nilainya akan berubah; simpan sebagai teks",
                        "number {shown} is too precise and would change; store it as text"
                    )));
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    Ok(())
}

fn parse_json(text: &str) -> Result<Value, ConvertError> {
    let value = serde_json::from_str(text).map_err(corrupt)?;
    check_numbers(text)?;
    Ok(value)
}

fn parse_csv(text: &str, delimiter: u8) -> Result<Value, ConvertError> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    let headers = reader.headers().map_err(corrupt)?.clone();
    let mut seen = std::collections::HashSet::new();
    if let Some(dup) = headers.iter().find(|h| !seen.insert(*h)) {
        return Err(structure(tr!(
            "nama kolom ganda: \"{dup}\"",
            "duplicate column name: \"{dup}\""
        )));
    }
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(corrupt)?;
        let row: Map<_, _> = headers
            .iter()
            .zip(record.iter())
            .map(|(k, v)| (k.to_owned(), Value::from(v)))
            .collect();
        rows.push(Value::Object(row));
    }
    Ok(Value::Array(rows))
}

/// Spreadsheet membaca sel berawalan ini sebagai rumus.
fn looks_like_formula(cell: &str) -> bool {
    cell.starts_with(['=', '+', '-', '@', '\t', '\r'])
}

fn write_csv(
    value: &Value,
    options: &Options,
    warnings: &mut Vec<String>,
) -> Result<String, ConvertError> {
    let shape = || {
        structure(tr!(
            "CSV butuh array berisi objek, misalnya [{{\"nama\": \"A\"}}]",
            "CSV needs an array of objects, for example [{{\"name\": \"A\"}}]"
        ))
    };
    let rows = value.as_array().ok_or_else(shape)?;
    let mut columns: Vec<&str> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for row in rows {
        for key in row.as_object().ok_or_else(shape)?.keys() {
            if seen.insert(key.as_str()) {
                columns.push(key);
            }
        }
    }
    if columns.is_empty() {
        return Err(structure(tr!(
            "tidak ada kolom untuk ditulis ke CSV",
            "there are no columns to write to CSV"
        )));
    }
    let safe = options.safe_csv == Some(true);
    let mut formulas = 0;
    let mut cell = |text: &str| {
        if !looks_like_formula(text) {
            return text.to_owned();
        }
        formulas += 1;
        if safe {
            format!("'{text}")
        } else {
            text.to_owned()
        }
    };
    let mut writer = csv::WriterBuilder::new()
        .delimiter(options.delimiter_byte())
        .from_writer(Vec::new());
    writer
        .write_record(columns.iter().map(|c| cell(c)))
        .map_err(internal)?;
    for (n, row) in rows.iter().enumerate() {
        let mut record = Vec::with_capacity(columns.len());
        for column in &columns {
            record.push(match row.get(*column) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => cell(s),
                Some(v @ (Value::Bool(_) | Value::Number(_))) => v.to_string(),
                Some(Value::Array(_) | Value::Object(_)) => {
                    return Err(structure(tr!(
                        "baris {}: kolom \"{column}\" berisi data bertingkat, CSV hanya menampung nilai datar",
                        "row {}: column \"{column}\" holds nested data, CSV only stores flat values",
                        n + 1
                    )));
                }
            });
        }
        writer.write_record(&record).map_err(internal)?;
    }
    if formulas > 0 {
        warnings.push(if safe {
            tr!(
                "{formulas} sel diberi awalan ' supaya tidak dibaca sebagai rumus",
                "{formulas} cells were prefixed with ' so they are not read as formulas"
            )
        } else {
            tr!(
                "{formulas} sel bisa dibaca spreadsheet sebagai rumus; opsi CSV aman mencegahnya",
                "{formulas} cells may be read as formulas by a spreadsheet; safe CSV prevents this"
            )
        });
    }
    String::from_utf8(writer.into_inner().map_err(internal)?).map_err(internal)
}

fn json_to_toml(value: Value, at: &str) -> Result<toml::Value, ConvertError> {
    Ok(match value {
        Value::Null => {
            return Err(structure(tr!(
                "TOML tidak punya null (di {at})",
                "TOML has no null (at {at})"
            )));
        }
        Value::Bool(b) => b.into(),
        Value::String(s) => s.into(),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => i.into(),
            (None, Some(f)) if n.is_f64() => f.into(),
            _ => {
                return Err(structure(tr!(
                    "angka {n} di luar batas TOML (di {at})",
                    "number {n} is out of range for TOML (at {at})"
                )));
            }
        },
        Value::Array(items) => toml::Value::Array(
            items
                .into_iter()
                .enumerate()
                .map(|(i, v)| json_to_toml(v, &format!("{at}[{i}]")))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(map) => toml::Value::Table(
            map.into_iter()
                .map(|(k, v)| {
                    let v = json_to_toml(v, &format!("{at}.{k}"))?;
                    Ok((k, v))
                })
                .collect::<Result<_, ConvertError>>()?,
        ),
    })
}

fn toml_to_json(value: toml::Value, dates: &mut bool) -> Result<Value, ConvertError> {
    Ok(match value {
        toml::Value::String(s) => s.into(),
        toml::Value::Integer(i) => i.into(),
        toml::Value::Boolean(b) => b.into(),
        toml::Value::Float(f) => serde_json::Number::from_f64(f)
            .map(Value::Number)
            .ok_or_else(|| {
                structure(tr!(
                    "nilai inf atau nan tidak didukung",
                    "inf and nan are not supported"
                ))
            })?,
        toml::Value::Datetime(d) => {
            *dates = true;
            d.to_string().into()
        }
        toml::Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|v| toml_to_json(v, dates))
                .collect::<Result<_, _>>()?,
        ),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(k, v)| Ok((k, toml_to_json(v, dates)?)))
                .collect::<Result<_, ConvertError>>()?,
        ),
    })
}

/// `trusted` untuk YAML buatan sendiri, yang tidak perlu dibatasi.
fn parse_yaml(text: &str, trusted: bool) -> Result<Value, ConvertError> {
    let scale = if trusted { 1000 } else { 1 };
    let options = serde_saphyr::options! {
        with_snippet: false,
        // Tag khusus seperti `!Ref` punya arti yang akan hilang.
        reject_unsupported_tags: true,
        budget: serde_saphyr::budget! {
            max_nodes: 2_000_000 * scale,
            max_events: 5_000_000 * scale,
            max_documents: 1,
            max_total_scalar_bytes: (64 << 20) * scale,
        },
    };
    serde_saphyr::from_str_with_options(text, options).map_err(corrupt)
}

/// Angka YAML dengan lebih dari 17 digit dibulatkan oleh f64.
fn has_long_decimal(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || ",[]{}".contains(c))
        .any(|t| {
            t.len() > 17
                && t.contains('.')
                && t.bytes().filter(u8::is_ascii_digit).count() > 17
                && t.parse::<f64>().is_ok()
        })
}

fn parse(
    text: &str,
    format: Format,
    options: &Options,
    warnings: &mut Vec<String>,
) -> Result<Value, ConvertError> {
    match format {
        Format::Json => parse_json(text),
        Format::Csv => parse_csv(text, options.delimiter_byte()),
        Format::Yaml => {
            if has_long_decimal(text) {
                warnings.push(tr!(
                    "angka desimal yang sangat panjang dibulatkan",
                    "very long decimal numbers were rounded"
                ));
            }
            parse_yaml(text, false)
        }
        Format::Toml => {
            let table: toml::Table = toml::from_str(text).map_err(corrupt)?;
            let mut dates = false;
            let value = toml_to_json(toml::Value::Table(table), &mut dates)?;
            if dates {
                warnings.push(tr!(
                    "tanggal TOML disimpan sebagai teks",
                    "TOML dates are stored as text"
                ));
            }
            Ok(value)
        }
        _ => Err(internal("bukan format data")),
    }
}

pub(crate) fn convert(
    text: &str,
    from: Format,
    to: Format,
    options: &Options,
    warnings: &mut Vec<String>,
) -> Result<String, ConvertError> {
    let value = parse(text, from, options, warnings)?;
    let output = match to {
        // Tipe data memang hilang di CSV, jadi tidak bisa dibandingkan seperti format lain.
        Format::Csv => {
            let output = write_csv(&value, options, warnings)?;
            parse_csv(&output, options.delimiter_byte())
                .map_err(|e| ConvertError::new(ErrorCode::OutputInvalid, e.message))?;
            return Ok(output);
        }
        Format::Json => serde_json::to_string_pretty(&value).map_err(internal)? + "\n",
        Format::Yaml => serde_saphyr::to_string_with_options(
            &value,
            serde_saphyr::ser_options! { prefer_block_scalars: false },
        )
        .map_err(internal)?,
        Format::Toml => {
            if !value.is_object() {
                return Err(structure(tr!(
                    "TOML butuh objek di tingkat teratas",
                    "TOML needs an object at the top level"
                )));
            }
            toml::to_string_pretty(&json_to_toml(value.clone(), "root")?).map_err(internal)?
        }
        _ => return Err(internal("tujuan bukan format data")),
    };
    let back = match to {
        Format::Yaml => parse_yaml(&output, true),
        _ => parse(&output, to, options, &mut Vec::new()),
    };
    if !back.is_ok_and(|v| v == value) {
        return Err(ConvertError::new(
            ErrorCode::OutputInvalid,
            tr!(
                "hasil tidak sama dengan data asal, jadi tidak disimpan",
                "the result does not match the source data, so it was not saved"
            ),
        ));
    }
    Ok(output)
}
