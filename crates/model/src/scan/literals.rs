const FAILED_REGEX_OUTSIDE_CLASS: u8 = 1;
const FAILED_REGEX_IN_CLASS: u8 = 2;

#[derive(Default)]
pub struct JsRegexState {
    paren_stack: Vec<bool>,
    last_closed_control_paren: Option<usize>,
    failed_states: Vec<u8>,
}

impl JsRegexState {
    pub fn begin_line(&mut self) {
        self.last_closed_control_paren = None;
        self.failed_states.clear();
    }

    pub fn record_open_paren(&mut self, bytes: &[u8], pos: usize) {
        self.paren_stack.push(is_js_control_flow_paren(bytes, pos));
    }

    pub fn record_close_paren(&mut self, pos: usize) {
        self.last_closed_control_paren = self
            .paren_stack
            .pop()
            .filter(|&is_control| is_control)
            .map(|_| pos);
    }

    pub fn closed_control_paren_at(&self, pos: usize) -> bool {
        self.last_closed_control_paren == Some(pos)
    }

    pub fn failed_states_mut(&mut self) -> &mut Vec<u8> {
        &mut self.failed_states
    }
}

pub fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_js_ident_byte(byte: u8) -> bool {
    is_ident_byte(byte) || byte == b'$'
}

fn is_js_regex_prefix_keyword(bytes: &[u8], end_idx: usize) -> bool {
    if !is_js_ident_byte(bytes[end_idx]) {
        return false;
    }
    let start = bytes[..=end_idx]
        .iter()
        .rposition(|&byte| !is_js_ident_byte(byte))
        .map_or(0, |idx| idx + 1);
    if start > 0 && bytes[start - 1] == b'.' {
        return false;
    }
    matches!(
        &bytes[start..=end_idx],
        b"return"
            | b"case"
            | b"throw"
            | b"in"
            | b"of"
            | b"typeof"
            | b"void"
            | b"delete"
            | b"yield"
            | b"await"
            | b"new"
            | b"else"
            | b"do"
            | b"export"
            | b"default"
    )
}

fn js_word_before(bytes: &[u8], pos: usize) -> Option<(usize, &[u8])> {
    let end = bytes[..pos]
        .iter()
        .rposition(|byte| !matches!(*byte, b' ' | b'\t'))?;
    if !is_js_ident_byte(bytes[end]) {
        return None;
    }
    let start = bytes[..=end]
        .iter()
        .rposition(|&byte| !is_js_ident_byte(byte))
        .map_or(0, |idx| idx + 1);
    let preceded_by_dot = bytes[..start]
        .iter()
        .rposition(|byte| !matches!(*byte, b' ' | b'\t'))
        .is_some_and(|idx| bytes[idx] == b'.');
    (!preceded_by_dot).then_some((start, &bytes[start..=end]))
}

fn is_js_control_flow_paren(bytes: &[u8], open_paren_pos: usize) -> bool {
    let Some((start, word)) = js_word_before(bytes, open_paren_pos) else {
        return false;
    };
    if matches!(word, b"if" | b"while" | b"for" | b"with") {
        return true;
    }
    word == b"await" && js_word_before(bytes, start).is_some_and(|(_, prev)| prev == b"for")
}

pub fn js_regex_can_start(bytes: &[u8], pos: usize, js: &JsRegexState) -> bool {
    let Some(prev_idx) = bytes[..pos]
        .iter()
        .rposition(|byte| !matches!(*byte, b' ' | b'\t'))
    else {
        return true;
    };
    let prev = bytes[prev_idx];
    if prev == b')' {
        return js.closed_control_paren_at(prev_idx);
    }
    if matches!(
        prev,
        b'=' | b'('
            | b'['
            | b'{'
            | b','
            | b':'
            | b';'
            | b'!'
            | b'&'
            | b'|'
            | b'?'
            | b'*'
            | b'%'
            | b'^'
            | b'~'
            | b'>'
    ) {
        return true;
    }
    if prev == b'<' {
        return prev_idx + 1 < pos;
    }
    if prev == b'+' || prev == b'-' {
        return prev_idx == 0 || bytes[prev_idx - 1] != prev;
    }
    is_js_regex_prefix_keyword(bytes, prev_idx)
}

fn is_comment_after_slash(bytes: &[u8], slash_pos: usize) -> bool {
    match bytes.get(slash_pos + 1) {
        Some(b'*') => true,
        Some(b'/') => bytes.get(slash_pos + 2) != Some(&b'/'),
        _ => false,
    }
}

pub fn scan_js_regex_literal(bytes: &[u8], pos: usize, js: &mut JsRegexState) -> usize {
    if !js_regex_can_start(bytes, pos, js) {
        return pos + 1;
    }
    find_js_regex_end(bytes, pos + 1, &mut js.failed_states).map_or(pos + 1, |end| end + 1)
}

fn regex_state_bit(in_class: bool) -> u8 {
    if in_class {
        FAILED_REGEX_IN_CLASS
    } else {
        FAILED_REGEX_OUTSIDE_CLASS
    }
}

fn advance_js_regex_byte(byte: u8, cursor: usize, in_class: &mut bool) -> usize {
    if byte == b'\\' {
        return cursor + 2;
    }
    if *in_class {
        *in_class = byte != b']';
    } else if byte == b'[' {
        *in_class = true;
    }
    cursor + 1
}

pub fn find_js_regex_end(bytes: &[u8], start: usize, failed_states: &mut Vec<u8>) -> Option<usize> {
    let mut cursor = start;
    let mut in_class = false;
    while cursor < bytes.len() {
        let bit = regex_state_bit(in_class);
        if failed_states
            .get(cursor)
            .is_some_and(|flags| flags & bit != 0)
        {
            mark_failed_regex_path(bytes, start, cursor, failed_states);
            return None;
        }
        let byte = bytes[cursor];
        if !in_class && byte == b'/' {
            if !is_comment_after_slash(bytes, cursor) {
                return Some(cursor);
            }
            mark_failed_regex_path(bytes, start, cursor + 1, failed_states);
            return None;
        }
        cursor = advance_js_regex_byte(byte, cursor, &mut in_class);
    }
    mark_failed_regex_path(bytes, start, bytes.len(), failed_states);
    None
}

fn mark_failed_regex_path(bytes: &[u8], start: usize, stop: usize, failed_states: &mut Vec<u8>) {
    if start >= stop {
        return;
    }
    if failed_states.len() < bytes.len() {
        failed_states.resize(bytes.len(), 0);
    }
    let mut cursor = start;
    let mut in_class = false;
    while cursor < stop {
        let bit = regex_state_bit(in_class);
        if failed_states[cursor] & bit != 0 {
            break;
        }
        failed_states[cursor] |= bit;
        cursor = advance_js_regex_byte(bytes[cursor], cursor, &mut in_class);
    }
}

pub fn rust_raw_string_opener(bytes: &[u8], pos: usize) -> Option<(usize, usize)> {
    if bytes[pos] != b'r' {
        return None;
    }
    let valid_prefix = if pos == 0 {
        true
    } else if matches!(bytes[pos - 1], b'b' | b'c') {
        pos < 2 || !is_ident_byte(bytes[pos - 2])
    } else {
        !is_ident_byte(bytes[pos - 1])
    };
    if !valid_prefix {
        return None;
    }
    let mut cursor = pos + 1;
    while bytes.get(cursor) == Some(&b'#') {
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'"') {
        return Some((cursor + 1, cursor - pos - 1));
    }
    None
}

pub fn csharp_verbatim_string_quote(bytes: &[u8], pos: usize) -> Option<usize> {
    if bytes.get(pos..pos + 2) == Some(b"@\"") {
        return Some(pos + 1);
    }
    if matches!(bytes.get(pos..pos + 3), Some(b"@$\"" | b"$@\"")) {
        return Some(pos + 2);
    }
    None
}

pub fn csharp_raw_string_quotes(bytes: &[u8], pos: usize) -> Option<usize> {
    if bytes[pos] != b'"' {
        return None;
    }
    let run = bytes[pos..]
        .iter()
        .take_while(|&&byte| byte == b'"')
        .count();
    (run >= 3).then_some(run)
}

pub fn dart_raw_string_opener(bytes: &[u8], pos: usize) -> Option<(u8, usize)> {
    if bytes[pos] != b'r' || (pos > 0 && is_ident_byte(bytes[pos - 1])) {
        return None;
    }
    let &quote = bytes.get(pos + 1)?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let delim_len = if bytes.get(pos + 2) == Some(&quote) && bytes.get(pos + 3) == Some(&quote) {
        3
    } else {
        1
    };
    Some((quote, delim_len))
}

pub fn find_doubled_delimiter(bytes: &[u8], start: usize, delim: u8) -> Option<usize> {
    let mut cursor = start;
    while cursor < bytes.len() {
        if bytes[cursor] == delim {
            if bytes.get(cursor + 1) == Some(&delim) {
                cursor += 2;
                continue;
            }
            return Some(cursor);
        }
        cursor += 1;
    }
    None
}
