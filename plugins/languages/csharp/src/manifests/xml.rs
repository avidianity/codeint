use std::collections::HashSet;

use codeint_model::language::WorkspaceError;

const MAX_XML_DEPTH: usize = 128;

#[derive(Clone, Debug)]
pub(crate) struct XmlElement {
    pub(crate) name: String,
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) text: String,
    pub(crate) children: Vec<XmlElement>,
}

impl XmlElement {
    pub(crate) fn local_name(&self) -> &str {
        self.name
            .rsplit_once(':')
            .map_or(self.name.as_str(), |(_, local)| local)
    }

    pub(crate) fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn child_text(&self, name: &str) -> Option<&str> {
        self.children
            .iter()
            .find(|child| child.local_name().eq_ignore_ascii_case(name))
            .map(|child| child.text.trim())
            .filter(|value| !value.is_empty())
    }
}

pub(crate) fn parse_xml_root(
    path: &str,
    text: &str,
    kind_label: &str,
    expected_root: &str,
) -> Result<XmlElement, WorkspaceError> {
    let root = parse_xml(text).map_err(|reason| WorkspaceError {
        path: path.to_owned(),
        message: format!("malformed {kind_label} XML: {reason}"),
    })?;
    if !root.local_name().eq_ignore_ascii_case(expected_root) {
        return Err(WorkspaceError {
            path: path.to_owned(),
            message: format!("malformed {kind_label} XML: expected <{expected_root}> root element"),
        });
    }
    Ok(root)
}

pub(crate) fn parse_xml(raw: &str) -> Result<XmlElement, String> {
    let mut cursor = Cursor(raw.strip_prefix('\u{feff}').unwrap_or(raw));
    let mut open: Vec<XmlElement> = Vec::new();
    let mut finished_root: Option<XmlElement> = None;

    while !cursor.0.is_empty() {
        if cursor.0.starts_with('<') {
            cursor.parse_node(&mut open, &mut finished_root)?;
        } else {
            let chunk = cursor.take_text()?;
            if let Some(current) = open.last_mut() {
                current.text.push_str(&chunk);
            } else if !chunk.trim().is_empty() {
                return Err("unexpected text outside root element".to_owned());
            }
        }
    }

    if let Some(leftover) = open.last() {
        return Err(format!("unclosed XML element <{}>", leftover.name));
    }
    finished_root.ok_or_else(|| "XML document has no root element".to_owned())
}

struct Cursor<'a>(&'a str);

impl<'a> Cursor<'a> {
    fn parse_node(
        &mut self,
        open: &mut Vec<XmlElement>,
        finished_root: &mut Option<XmlElement>,
    ) -> Result<(), String> {
        if let Some(rest) = self.0.strip_prefix("<!--") {
            return self.skip_comment(rest);
        }
        if let Some(rest) = self.0.strip_prefix("<![CDATA[") {
            return self.take_cdata(rest, open);
        }
        if let Some(rest) = self.0.strip_prefix("<?") {
            return self.skip_pi(rest);
        }
        if let Some(rest) = self.0.strip_prefix("<!") {
            return self.skip_doctype(rest);
        }
        if let Some(rest) = self.0.strip_prefix("</") {
            return self.close_tag(rest, open, finished_root);
        }
        self.open_tag(open, finished_root)
    }

    fn skip_comment(&mut self, rest: &'a str) -> Result<(), String> {
        let Some((body, after)) = rest.split_once("-->") else {
            return Err("unclosed XML comment".to_owned());
        };
        if body.contains("--") {
            return Err("XML comment must not contain '--'".to_owned());
        }
        self.0 = after;
        Ok(())
    }

    fn take_cdata(&mut self, rest: &'a str, open: &mut [XmlElement]) -> Result<(), String> {
        let Some((content, after)) = rest.split_once("]]>") else {
            return Err("unclosed CDATA section".to_owned());
        };
        let Some(current) = open.last_mut() else {
            return Err("CDATA section is not allowed outside root element".to_owned());
        };
        current.text.push_str(content);
        self.0 = after;
        Ok(())
    }

    fn skip_pi(&mut self, rest: &'a str) -> Result<(), String> {
        self.0 = rest;
        let _ = self.take_name()?;
        let Some((_, after)) = self.0.split_once("?>") else {
            return Err("unclosed XML processing instruction".to_owned());
        };
        self.0 = after;
        Ok(())
    }

    fn skip_doctype(&mut self, rest: &'a str) -> Result<(), String> {
        let prefix = rest.get(..7).unwrap_or_default();
        if !prefix.eq_ignore_ascii_case("DOCTYPE") {
            return Err("unsupported XML markup declaration".to_owned());
        }
        let mut depth = 0usize;
        let mut active_quote: Option<char> = None;
        for (idx, ch) in rest[7..].char_indices() {
            if let Some(q) = active_quote {
                if ch == q {
                    active_quote = None;
                }
                continue;
            }
            match ch {
                '"' | '\'' => active_quote = Some(ch),
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                '>' if depth == 0 => {
                    self.0 = &rest[7 + idx + 1..];
                    return Ok(());
                }
                _ => {}
            }
        }
        Err("unclosed XML DOCTYPE declaration".to_owned())
    }

    fn open_tag(
        &mut self,
        open: &mut Vec<XmlElement>,
        finished_root: &mut Option<XmlElement>,
    ) -> Result<(), String> {
        if finished_root.is_some() && open.is_empty() {
            return Err("unexpected element after root element".to_owned());
        }
        if open.len() + 1 > MAX_XML_DEPTH {
            return Err(format!("XML nesting exceeds {MAX_XML_DEPTH} levels"));
        }
        self.0 = &self.0[1..];
        let name = self.take_name()?.to_owned();
        let (attrs, self_closing) = self.take_attrs()?;
        let element = XmlElement {
            name,
            attrs,
            text: String::new(),
            children: Vec::new(),
        };
        if self_closing {
            attach(element, open, finished_root);
        } else {
            open.push(element);
        }
        Ok(())
    }

    fn close_tag(
        &mut self,
        rest: &'a str,
        open: &mut Vec<XmlElement>,
        finished_root: &mut Option<XmlElement>,
    ) -> Result<(), String> {
        self.0 = rest;
        let close_name = self.take_name()?;
        self.eat_ws();
        let Some(after) = self.0.strip_prefix('>') else {
            return Err("expected '>' at end of closing tag".to_owned());
        };
        self.0 = after;
        let Some(element) = open.pop() else {
            return Err(format!("unexpected closing tag </{close_name}>"));
        };
        if element.name != close_name {
            return Err(format!(
                "mismatched closing tag </{close_name}> for <{}>",
                element.name
            ));
        }
        attach(element, open, finished_root);
        Ok(())
    }

    fn take_attrs(&mut self) -> Result<(Vec<(String, String)>, bool), String> {
        let mut attrs: Vec<(String, String)> = Vec::new();
        let mut seen: HashSet<&'a str> = HashSet::new();
        loop {
            let had_ws = self.eat_ws();
            if let Some(after) = self.0.strip_prefix("/>") {
                self.0 = after;
                return Ok((attrs, true));
            }
            if let Some(after) = self.0.strip_prefix('>') {
                self.0 = after;
                return Ok((attrs, false));
            }
            if self.0.is_empty() {
                return Err("unclosed XML start tag".to_owned());
            }
            if !had_ws {
                return Err("expected whitespace before XML attribute".to_owned());
            }
            let key = self.take_name()?;
            if !seen.insert(key) {
                return Err(format!("duplicate XML attribute {key:?}"));
            }
            self.eat_ws();
            let Some(after_eq) = self.0.strip_prefix('=') else {
                return Err("expected '=' after XML attribute name".to_owned());
            };
            self.0 = after_eq;
            self.eat_ws();
            let value = self.take_quoted()?;
            attrs.push((key.to_owned(), value));
        }
    }

    fn take_quoted(&mut self) -> Result<String, String> {
        let quote = self
            .0
            .chars()
            .next()
            .filter(|ch| matches!(ch, '"' | '\''))
            .ok_or_else(|| "expected quoted XML attribute value".to_owned())?;
        let rest = &self.0[1..];
        let Some((raw, after)) = rest.split_once(quote) else {
            return Err("unclosed XML attribute value".to_owned());
        };
        if raw.contains('<') {
            return Err("'<' is not allowed inside XML attribute value".to_owned());
        }
        self.0 = after;
        unescape_entities(raw)
    }

    fn take_name(&mut self) -> Result<&'a str, String> {
        let mut iter = self.0.char_indices();
        let Some((_, first)) = iter.next() else {
            return Err("unexpected end of XML while reading name".to_owned());
        };
        if !matches!(first, ':' | '_') && !first.is_alphabetic() {
            return Err("invalid XML name".to_owned());
        }
        let end = iter
            .find(|&(_, ch)| !matches!(ch, ':' | '_' | '-' | '.') && !ch.is_alphanumeric())
            .map_or(self.0.len(), |(idx, _)| idx);
        let name = &self.0[..end];
        self.0 = &self.0[end..];
        Ok(name)
    }

    fn take_text(&mut self) -> Result<String, String> {
        let split = self.0.find('<').unwrap_or(self.0.len());
        let raw = &self.0[..split];
        self.0 = &self.0[split..];
        if raw.contains("]]>") {
            return Err("']]>' is not allowed in XML text content".to_owned());
        }
        unescape_entities(raw)
    }

    fn eat_ws(&mut self) -> bool {
        let trimmed = self.0.trim_start_matches([' ', '\t', '\r', '\n']);
        let moved = trimmed.len() != self.0.len();
        self.0 = trimmed;
        moved
    }
}

fn attach(element: XmlElement, open: &mut [XmlElement], finished_root: &mut Option<XmlElement>) {
    if let Some(parent) = open.last_mut() {
        parent.children.push(element);
    } else {
        *finished_root = Some(element);
    }
}

fn unescape_entities(raw: &str) -> Result<String, String> {
    if !raw.contains('&') {
        return Ok(raw.to_owned());
    }
    let mut out = String::with_capacity(raw.len());
    let mut pending = raw;
    while let Some((head, tail)) = pending.split_once('&') {
        out.push_str(head);
        let Some((entity, after)) = tail.split_once(';') else {
            return Err("unterminated XML entity reference".to_owned());
        };
        if entity.is_empty() || entity.contains('&') {
            return Err("malformed XML entity reference".to_owned());
        }
        out.push(resolve_entity(entity)?);
        pending = after;
    }
    out.push_str(pending);
    Ok(out)
}

fn resolve_entity(entity: &str) -> Result<char, String> {
    match entity {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => resolve_numeric_entity(entity),
    }
}

fn resolve_numeric_entity(entity: &str) -> Result<char, String> {
    let Some(digits) = entity.strip_prefix('#') else {
        return Err(format!("unknown XML entity reference &{entity};"));
    };
    let parsed = match digits.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => digits.parse::<u32>(),
    };
    let code = parsed.map_err(|_| format!("invalid numeric character reference &{entity};"))?;
    let valid_xml_scalar = matches!(
        code,
        0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
    );
    if !valid_xml_scalar {
        return Err(format!(
            "character reference &{entity}; is out of XML range"
        ));
    }
    char::from_u32(code)
        .ok_or_else(|| format!("character reference &{entity}; is not valid Unicode"))
}
