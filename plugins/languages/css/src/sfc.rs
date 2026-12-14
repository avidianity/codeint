use codeint_model::language::LowerError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StyleLang {
    Css,
    Scss,
    Less,
    Unsupported,
}

pub(crate) struct StyleBlock<'a> {
    pub(crate) lang: StyleLang,
    pub(crate) start_line: u32,
    pub(crate) body: &'a str,
    pub(crate) src: Option<String>,
}

pub(crate) struct SfcStyleExtracted<'a> {
    pub(crate) blocks: Vec<StyleBlock<'a>>,
    pub(crate) header_comments: Vec<String>,
}

pub(crate) fn is_sfc(path: &str) -> bool {
    path.ends_with(".vue") || path.ends_with(".svelte")
}

pub(crate) fn extract_styles<'a>(
    path: &str,
    text: &'a str,
) -> Result<SfcStyleExtracted<'a>, LowerError> {
    let mut blocks = Vec::new();
    let mut header_comments = Vec::new();
    let mut cursor = 0usize;
    let mut line = 1u32;
    let mut template_depth = 0usize;
    let track_templates = path.ends_with(".vue");

    while let Some(rel) = text[cursor..].find('<') {
        line += count_newlines(&text[cursor..cursor + rel]);
        cursor += rel;
        let slice = &text[cursor..];
        if slice.starts_with("<!--") {
            let span = slice.find("-->").map_or(slice.len(), |end| end + 3);
            if blocks.is_empty() && template_depth == 0 {
                header_comments.push(slice[..span].to_owned());
            }
            line += count_newlines(&slice[..span]);
            cursor += span;
            continue;
        }
        if track_templates && is_open_tag(slice, "template") {
            let span = tag_close_offset(slice).map_or(slice.len(), |end| {
                if !slice[..end].trim_end().ends_with('/') {
                    template_depth += 1;
                }
                end + 1
            });
            line += count_newlines(&slice[..span]);
            cursor += span;
            continue;
        }
        if track_templates && template_depth > 0 {
            if is_close_tag(slice, "template") {
                template_depth -= 1;
            }
            let span = slice.find('>').map_or(1, |end| end + 1);
            line += count_newlines(&slice[..span]);
            cursor += span;
            continue;
        }
        if is_open_tag(slice, "script") {
            let open_span = tag_close_offset(slice).map_or(slice.len(), |end| end + 1);
            line += count_newlines(&slice[..open_span]);
            cursor += open_span;
            if let Some(close_rel) = locate_closing_tag(&text[cursor..], "script") {
                let close_end = text[cursor + close_rel..]
                    .find('>')
                    .map_or(close_rel, |i| close_rel + i + 1);
                line += count_newlines(&text[cursor..cursor + close_end]);
                cursor += close_end;
            } else {
                cursor = text.len();
            }
            continue;
        }
        if is_open_tag(slice, "style") {
            let open_line = line;
            let Some(open_end) = tag_close_offset(slice) else {
                return Err(LowerError::Unparsable(format!(
                    "unclosed <style> tag at line {open_line}"
                )));
            };
            let attrs = &slice[6..open_end];
            let self_closing = attrs.trim_end().ends_with('/');
            let src = read_attribute(attrs, "src").map(str::to_owned);
            let lang = parse_style_lang(read_attribute(attrs, "lang"));
            line += count_newlines(&slice[..open_end + 1]);
            cursor += open_end + 1;
            if self_closing {
                if src.is_some() {
                    blocks.push(StyleBlock {
                        lang,
                        start_line: open_line,
                        body: "",
                        src,
                    });
                }
                continue;
            }
            let body_start_line = line;
            let Some(close_rel) = locate_closing_tag(&text[cursor..], "style") else {
                return Err(LowerError::Unparsable(format!(
                    "missing </style> closing tag for <style> at line {open_line}"
                )));
            };
            let body = &text[cursor..cursor + close_rel];
            let close_end = text[cursor + close_rel..]
                .find('>')
                .map_or(close_rel, |i| close_rel + i + 1);
            line += count_newlines(&text[cursor..cursor + close_end]);
            cursor += close_end;
            if src.is_some() || !body.trim().is_empty() {
                blocks.push(StyleBlock {
                    lang,
                    start_line: body_start_line,
                    body,
                    src,
                });
            }
            continue;
        }
        cursor += 1;
    }

    Ok(SfcStyleExtracted {
        blocks,
        header_comments,
    })
}

fn count_newlines(text: &str) -> u32 {
    text.bytes().filter(|&b| b == b'\n').count() as u32
}

fn parse_style_lang(attr: Option<&str>) -> StyleLang {
    match attr.map(|raw| raw.trim().to_ascii_lowercase()).as_deref() {
        None | Some("" | "css" | "postcss" | "pcss") => StyleLang::Css,
        Some("scss") => StyleLang::Scss,
        Some("less") => StyleLang::Less,
        Some(_) => StyleLang::Unsupported,
    }
}

fn is_open_tag(slice: &str, name: &str) -> bool {
    let Some(after) = slice.strip_prefix('<') else {
        return false;
    };
    after.len() > name.len()
        && after[..name.len()].eq_ignore_ascii_case(name)
        && matches!(
            after.as_bytes()[name.len()],
            b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n'
        )
}

fn is_close_tag(slice: &str, name: &str) -> bool {
    let Some(after) = slice.strip_prefix("</") else {
        return false;
    };
    after.len() > name.len()
        && after[..name.len()].eq_ignore_ascii_case(name)
        && matches!(
            after.as_bytes()[name.len()],
            b'>' | b' ' | b'\t' | b'\r' | b'\n'
        )
}

fn tag_close_offset(slice: &str) -> Option<usize> {
    let mut active_quote = None;
    for (idx, b) in slice.bytes().enumerate() {
        match active_quote {
            Some(q) if b == q => active_quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => active_quote = Some(b),
            None if b == b'>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn locate_closing_tag(slice: &str, name: &str) -> Option<usize> {
    let mut pos = 0usize;
    while let Some(rel) = slice[pos..].find("</") {
        let candidate = pos + rel;
        if is_close_tag(&slice[candidate..], name) {
            return Some(candidate);
        }
        pos = candidate + 2;
    }
    None
}

fn read_attribute<'a>(attrs: &'a str, target: &str) -> Option<&'a str> {
    let bytes = attrs.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let key = &attrs[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = None;
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                value = Some(&attrs[start..i]);
                i = (i + 1).min(bytes.len());
            } else {
                let start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'/' {
                    i += 1;
                }
                value = Some(&attrs[start..i]);
            }
        }
        if key.eq_ignore_ascii_case(target) {
            return value;
        }
    }
    None
}
