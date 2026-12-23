use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

use serde_json::{Map, Value};

use crate::{CancelToken, ConvertError, ErrorCode, Format, Options};

const MAX_BYTES: u64 = 64 << 20;

fn corrupt(e: impl std::fmt::Display) -> ConvertError {
    ConvertError::new(ErrorCode::CorruptInput, e.to_string())
}

fn structure(message: impl Into<String>) -> ConvertError {
    ConvertError::new(ErrorCode::UnsupportedStructure, message)
}

fn read_text(path: &Path) -> Result<String, ConvertError> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ConvertError::new(
            ErrorCode::LimitExceeded,
            "file data maksimum 64 MB",
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| corrupt("teks harus UTF-8"))?;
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
                    return Err(structure(format!(
                        "angka {shown} terlalu presisi dan nilainya akan berubah; simpan sebagai teks"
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
        return Err(structure(format!("nama kolom ganda: \"{dup}\"")));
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

fn write_csv(value: &Value, delimiter: u8, out: &mut impl Write) -> Result<(), ConvertError> {
    let shape = || structure("JSON ke CSV butuh array berisi objek, misalnya [{\"nama\": \"A\"}]");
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
        return Err(structure("tidak ada kolom untuk ditulis ke CSV"));
    }
    let internal = |e: csv::Error| match e.into_kind() {
        csv::ErrorKind::Io(io) => io.into(),
        other => ConvertError::new(ErrorCode::InternalError, format!("{other:?}")),
    };
    let mut writer = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .from_writer(out);
    writer.write_record(&columns).map_err(internal)?;
    for (n, row) in rows.iter().enumerate() {
        let mut record = Vec::with_capacity(columns.len());
        for column in &columns {
            record.push(match row.get(*column) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(v @ (Value::Bool(_) | Value::Number(_))) => v.to_string(),
                Some(Value::Array(_) | Value::Object(_)) => {
                    return Err(structure(format!(
                        "baris {}: kolom \"{column}\" berisi data bertingkat, CSV hanya menampung nilai datar",
                        n + 1
                    )));
                }
            });
        }
        writer.write_record(&record).map_err(internal)?;
    }
    writer.flush()?;
    Ok(())
}

fn json_to_toml(value: Value, at: &str) -> Result<toml::Value, ConvertError> {
    Ok(match value {
        Value::Null => {
            return Err(structure(format!("TOML tidak punya null (di {at})")));
        }
        Value::Bool(b) => b.into(),
        Value::String(s) => s.into(),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => i.into(),
            (None, Some(f)) if n.is_f64() => f.into(),
            _ => return Err(structure(format!("angka {n} di luar batas TOML (di {at})"))),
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
            .ok_or_else(|| structure("JSON tidak punya nilai inf atau nan"))?,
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

fn write_json(value: &Value, out: &mut impl Write) -> Result<(), ConvertError> {
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|e| ConvertError::new(ErrorCode::InternalError, e.to_string()))?;
    text.push('\n');
    Ok(out.write_all(text.as_bytes())?)
}

pub(crate) fn convert(
    input: &Path,
    from: Format,
    to: Format,
    options: &Options,
    out: &mut File,
    cancel: &CancelToken,
) -> Result<Vec<String>, ConvertError> {
    let text = read_text(input)?;
    cancel.check()?;
    let out = &mut cancel.guard(out);
    let mut warnings = Vec::new();
    match (from, to) {
        (Format::Json, Format::Csv) => {
            write_csv(&parse_json(&text)?, options.delimiter_byte(), out)?;
        }
        (Format::Csv, Format::Json) => {
            write_json(&parse_csv(&text, options.delimiter_byte())?, out)?;
        }
        (Format::Json, Format::Toml) => {
            let value = parse_json(&text)?;
            if !value.is_object() {
                return Err(structure("JSON ke TOML butuh objek di tingkat teratas"));
            }
            let text = toml::to_string_pretty(&json_to_toml(value, "root")?)
                .map_err(|e| ConvertError::new(ErrorCode::InternalError, e.to_string()))?;
            out.write_all(text.as_bytes())?;
        }
        (Format::Toml, Format::Json) => {
            let table: toml::Table = toml::from_str(&text).map_err(corrupt)?;
            let mut dates = false;
            write_json(&toml_to_json(toml::Value::Table(table), &mut dates)?, out)?;
            if dates {
                warnings.push("tanggal TOML disimpan sebagai teks".to_owned());
            }
        }
        _ => {
            return Err(ConvertError::new(
                ErrorCode::InternalError,
                "pasangan data tidak dikenal",
            ));
        }
    }
    Ok(warnings)
}

/// Membaca ulang hasil dengan parser formatnya.
pub(crate) fn verify(path: &Path, format: Format, options: &Options) -> Result<(), ConvertError> {
    let invalid = |m: String| ConvertError::new(ErrorCode::OutputInvalid, m);
    let text = std::fs::read_to_string(path)?;
    match format {
        Format::Json => serde_json::from_str::<Value>(&text)
            .map(|_| ())
            .map_err(|e| invalid(e.to_string())),
        Format::Toml => toml::from_str::<toml::Table>(&text)
            .map(|_| ())
            .map_err(|e| invalid(e.to_string())),
        _ => parse_csv(&text, options.delimiter_byte())
            .map(|_| ())
            .map_err(|e| invalid(e.message)),
    }
}
