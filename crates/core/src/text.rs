use pulldown_cmark::{CowStr, Event, Options as Extensions, Parser, Tag, TagEnd, html};

use crate::{ConvertError, ErrorCode, Format, lang::tr};

const STYLE: &str = "body{max-width:44rem;margin:2rem auto;padding:0 1rem;font:1rem/1.6 system-ui,sans-serif}\
pre{overflow-x:auto}pre.text{white-space:pre-wrap;overflow-wrap:anywhere}img{max-width:100%}\
table{border-collapse:collapse}td,th{border:1px solid #999;padding:.25rem .5rem}";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n\
<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'none'; object-src 'none'\">\n\
<meta name=\"viewport\" content=\"width=device-width\">\n\
<title>{}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        escape(title)
    )
}

pub(crate) fn parse(text: &str) -> Parser<'_> {
    let ext =
        Extensions::ENABLE_TABLES | Extensions::ENABLE_STRIKETHROUGH | Extensions::ENABLE_TASKLISTS;
    Parser::new_ext(text, ext)
}

/// Link relatif, http(s), dan mailto saja. `javascript:` dan `data:` bisa menjalankan kode.
fn is_safe_url(url: &str) -> bool {
    // Browser mengabaikan karakter kontrol di dalam skema.
    let url: String = url.chars().filter(|c| !c.is_control()).collect();
    let url = url.trim_start();
    match url.find([':', '/', '?', '#']) {
        Some(i) if url[i..].starts_with(':') => {
            matches!(
                url[..i].to_ascii_lowercase().as_str(),
                "http" | "https" | "mailto"
            )
        }
        _ => true,
    }
}

fn markdown_to_html(text: &str, title: &str, warnings: &mut Vec<String>) -> String {
    let (mut raw, mut unsafe_links) = (false, false);
    let mut clean = |url: CowStr<'_>| {
        if is_safe_url(&url) {
            url.into_string().into()
        } else {
            unsafe_links = true;
            CowStr::Borrowed("")
        }
    };
    let events = parse(text).map(|event| match event {
        Event::Html(s) | Event::InlineHtml(s) => {
            raw = true;
            Event::Text(s)
        }
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Link {
            link_type,
            dest_url: clean(dest_url),
            title,
            id,
        }),
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Image {
            link_type,
            dest_url: clean(dest_url),
            title,
            id,
        }),
        other => other,
    });
    let mut body = String::new();
    html::push_html(&mut body, events);
    if raw {
        warnings.push(tr!(
            "HTML di dalam Markdown ditampilkan sebagai teks",
            "HTML inside the Markdown is shown as text"
        ));
    }
    if unsafe_links {
        warnings.push(tr!(
            "link dengan skema berbahaya dikosongkan",
            "links with an unsafe scheme were emptied"
        ));
    }
    page(title, &body)
}

fn markdown_to_text(text: &str) -> String {
    fn line(out: &mut String) {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
    }
    fn blank(out: &mut String) {
        line(out);
        if !out.is_empty() && !out.ends_with("\n\n") {
            out.push('\n');
        }
    }
    let mut out = String::new();
    // Nomor berikutnya untuk tiap daftar yang sedang terbuka; None berarti daftar titik.
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut links: Vec<(String, usize)> = Vec::new();
    for event in parse(text) {
        match event {
            Event::Text(s) | Event::Code(s) | Event::Html(s) | Event::InlineHtml(s) => {
                out.push_str(&s);
            }
            Event::SoftBreak | Event::HardBreak => out.push('\n'),
            Event::Rule => {
                blank(&mut out);
                out.push_str("---\n\n");
            }
            Event::TaskListMarker(done) => out.push_str(if done { "[x] " } else { "[ ] " }),
            Event::Start(Tag::List(first)) => {
                line(&mut out);
                lists.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                if lists.is_empty() {
                    blank(&mut out);
                }
            }
            Event::Start(Tag::Item) => {
                line(&mut out);
                out.push_str(&"  ".repeat(lists.len().saturating_sub(1)));
                match lists.last_mut() {
                    Some(Some(n)) => {
                        out.push_str(&format!("{n}. "));
                        *n += 1;
                    }
                    _ => out.push_str("- "),
                }
            }
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                links.push((dest_url.into_string(), out.len()));
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                if let Some((url, start)) = links.pop()
                    && !url.is_empty()
                    && out[start..] != url
                {
                    out.push_str(&format!(" ({url})"));
                }
            }
            Event::End(TagEnd::TableCell) => out.push('\t'),
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                out.truncate(out.trim_end_matches('\t').len());
                out.push('\n');
            }
            Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::CodeBlock
                | TagEnd::HtmlBlock
                | TagEnd::Table,
            ) => {
                if lists.is_empty() {
                    blank(&mut out);
                } else {
                    line(&mut out);
                }
            }
            _ => {}
        }
    }
    out.truncate(out.trim_end().len());
    out.push('\n');
    out
}

pub(crate) fn convert(
    text: &str,
    title: &str,
    from: Format,
    to: Format,
    warnings: &mut Vec<String>,
) -> Result<String, ConvertError> {
    match (from, to) {
        (Format::Md, Format::Html) => Ok(markdown_to_html(text, title, warnings)),
        (Format::Md, Format::Txt) => Ok(markdown_to_text(text)),
        (Format::Txt, Format::Html) => Ok(page(
            title,
            &format!("<pre class=\"text\">{}</pre>\n", escape(text)),
        )),
        _ => Err(ConvertError::new(
            ErrorCode::InternalError,
            "pasangan teks tidak dikenal",
        )),
    }
}
