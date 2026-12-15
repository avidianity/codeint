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
    let mut scanner = SfcScanner {
        text,
        cursor: 0,
        line: 1,
        template_depth: 0,
        track_templates: path.ends_with(".vue"),
        blocks: Vec::new(),
        header_comments: Vec::new(),
    };
    scanner.run()?;
    Ok(SfcStyleExtracted {
        blocks: scanner.blocks,
        header_comments: scanner.header_comments,
    })
}

struct SfcScanner<'a> {
    text: &'a str,
    cursor: usize,
    line: u32,
    template_depth: usize,
    track_templates: bool,
    blocks: Vec<StyleBlock<'a>>,
    header_comments: Vec<String>,
}

impl<'a> SfcScanner<'a> {
    fn run(&mut self) -> Result<(), LowerError> {
        while let Some(rel) = self.text[self.cursor..].find('<') {
            self.advance(rel);
            let slice = &self.text[self.cursor..];
            if slice.starts_with("<!--") {
                self.consume_comment(slice);
            } else if self.track_templates && is_open_tag(slice, "template") {
                self.enter_template(slice);
            } else if self.track_templates && self.template_depth > 0 {
                self.step_inside_template(slice);
            } else if is_open_tag(slice, "script") {
                self.skip_script(slice);
            } else if is_open_tag(slice, "style") {
                self.consume_style_block(slice)?;
            } else {
                self.cursor += 1;
            }
        }
        Ok(())
    }

    fn advance(&mut self, span: usize) {
        self.line += count_newlines(&self.text[self.cursor..self.cursor + span]);
        self.cursor += span;
    }

    fn consume_comment(&mut self, slice: &str) {
        let span = slice.find("-->").map_or(slice.len(), |end| end + 3);
        if self.blocks.is_empty() && self.template_depth == 0 {
            self.header_comments.push(slice[..span].to_owned());
        }
        self.advance(span);
    }

    fn enter_template(&mut self, slice: &str) {
        let span = tag_close_offset(slice).map_or(slice.len(), |end| {
            if !slice[..end].trim_end().ends_with('/') {
                self.template_depth += 1;
            }
            end + 1
        });
        self.advance(span);
    }

    fn step_inside_template(&mut self, slice: &str) {
        if is_close_tag(slice, "template") {
            self.template_depth -= 1;
        }
        let span = slice.find('>').map_or(1, |end| end + 1);
        self.advance(span);
    }

    fn skip_script(&mut self, slice: &str) {
        let open_span = tag_close_offset(slice).map_or(slice.len(), |end| end + 1);
        self.advance(open_span);
        if let Some(close_rel) = locate_closing_tag(&self.text[self.cursor..], "script") {
            let close_end = close_tag_span(&self.text[self.cursor..], close_rel);
            self.advance(close_end);
        } else {
            self.cursor = self.text.len();
        }
    }

    fn consume_style_block(&mut self, slice: &str) -> Result<(), LowerError> {
        let open_line = self.line;
        let Some(open_end) = tag_close_offset(slice) else {
            return Err(LowerError::Unparsable(format!(
                "unclosed <style> tag at line {open_line}"
            )));
        };
        let attrs = &slice[6..open_end];
        let self_closing = attrs.trim_end().ends_with('/');
        let src = read_attribute(attrs, "src").map(str::to_owned);
        let lang = parse_style_lang(read_attribute(attrs, "lang"));
        self.advance(open_end + 1);
        if self_closing {
            if src.is_some() {
                self.blocks.push(StyleBlock {
                    lang,
                    start_line: open_line,
                    body: "",
                    src,
                });
            }
            return Ok(());
        }
        let body_start_line = self.line;
        let Some(close_rel) = locate_closing_tag(&self.text[self.cursor..], "style") else {
            return Err(LowerError::Unparsable(format!(
                "missing </style> closing tag for <style> at line {open_line}"
            )));
        };
        let body = &self.text[self.cursor..self.cursor + close_rel];
        let close_end = close_tag_span(&self.text[self.cursor..], close_rel);
        self.advance(close_end);
        if src.is_some() || !body.trim().is_empty() {
            self.blocks.push(StyleBlock {
                lang,
                start_line: body_start_line,
                body,
                src,
            });
        }
        Ok(())
    }
}

fn close_tag_span(rest: &str, close_rel: usize) -> usize {
    rest[close_rel..]
        .find('>')
        .map_or(close_rel, |i| close_rel + i + 1)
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

fn matches_tag(slice: &str, prefix: &str, name: &str, allow_slash: bool) -> bool {
    let Some(after) = slice.strip_prefix(prefix) else {
        return false;
    };
    if after.len() <= name.len()
        || !after.as_bytes()[..name.len()].eq_ignore_ascii_case(name.as_bytes())
    {
        return false;
    }
    let next = after.as_bytes()[name.len()];
    next == b'>' || next.is_ascii_whitespace() || (allow_slash && next == b'/')
}

fn is_open_tag(slice: &str, name: &str) -> bool {
    matches_tag(slice, "<", name, true)
}

fn is_close_tag(slice: &str, name: &str) -> bool {
    matches_tag(slice, "</", name, false)
}

fn tag_close_offset(slice: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    slice.bytes().position(|b| match quote {
        Some(q) => {
            if b == q {
                quote = None;
            }
            false
        }
        None if b == b'"' || b == b'\'' => {
            quote = Some(b);
            false
        }
        None => b == b'>',
    })
}

fn locate_closing_tag(slice: &str, name: &str) -> Option<usize> {
    slice
        .match_indices("</")
        .find_map(|(pos, _)| is_close_tag(&slice[pos..], name).then_some(pos))
}

fn read_attribute<'a>(attrs: &'a str, target: &str) -> Option<&'a str> {
    let bytes = attrs.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        skip_bytes(bytes, &mut i, |b| b.is_ascii_whitespace() || b == b'/');
        let key_start = i;
        skip_bytes(bytes, &mut i, |b| {
            !b.is_ascii_whitespace() && b != b'=' && b != b'/'
        });
        let key = &attrs[key_start..i];
        skip_bytes(bytes, &mut i, |b| b.is_ascii_whitespace());
        let value = read_optional_attr_value(attrs, &mut i);
        if key.eq_ignore_ascii_case(target) {
            return value;
        }
    }
    None
}

fn skip_bytes(bytes: &[u8], i: &mut usize, predicate: impl Fn(u8) -> bool) {
    while *i < bytes.len() && predicate(bytes[*i]) {
        *i += 1;
    }
}

fn read_optional_attr_value<'a>(attrs: &'a str, i: &mut usize) -> Option<&'a str> {
    let bytes = attrs.as_bytes();
    if bytes.get(*i) != Some(&b'=') {
        return None;
    }
    *i += 1;
    skip_bytes(bytes, i, |b| b.is_ascii_whitespace());
    if let Some(&q @ (b'"' | b'\'')) = bytes.get(*i) {
        *i += 1;
        let start = *i;
        skip_bytes(bytes, i, |b| b != q);
        let value = &attrs[start..*i];
        *i = (*i + 1).min(bytes.len());
        return Some(value);
    }
    let start = *i;
    skip_bytes(bytes, i, |b| !b.is_ascii_whitespace() && b != b'/');
    Some(&attrs[start..*i])
}
