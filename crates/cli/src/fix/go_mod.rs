pub(crate) fn remove_go_mod_dependency(text: &str, dependency: &str) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let idx_to_remove = find_dependency_line(&lines, dependency)?;
    let mut out = String::with_capacity(text.len());
    for (idx, line) in lines.iter().enumerate() {
        if idx != idx_to_remove {
            out.push_str(line);
        }
    }
    Some(out)
}

enum RequireLineAction {
    Continue,
    EnterBlock,
    ExitBlock,
    Match,
}

fn find_dependency_line(lines: &[&str], dependency: &str) -> Option<usize> {
    let mut in_require_block = false;
    for (idx, line) in lines.iter().enumerate() {
        let code = strip_line_comment(line).trim();
        if code.is_empty() {
            continue;
        }
        let action = if in_require_block {
            classify_block_line(code, dependency)
        } else {
            classify_top_level_line(code, dependency)
        };
        match action {
            RequireLineAction::Continue => {}
            RequireLineAction::EnterBlock => in_require_block = true,
            RequireLineAction::ExitBlock => in_require_block = false,
            RequireLineAction::Match => return Some(idx),
        }
    }
    None
}

fn classify_top_level_line(code: &str, dependency: &str) -> RequireLineAction {
    let Some(rest) = code.strip_prefix("require") else {
        return RequireLineAction::Continue;
    };
    if !rest.starts_with(|c: char| c.is_ascii_whitespace() || c == '(') {
        return RequireLineAction::Continue;
    }
    let rest = rest.trim();
    if rest == "(" {
        return RequireLineAction::EnterBlock;
    }
    if first_go_token(rest) == Some(dependency) {
        RequireLineAction::Match
    } else {
        RequireLineAction::Continue
    }
}

fn classify_block_line(code: &str, dependency: &str) -> RequireLineAction {
    if code == ")" {
        return RequireLineAction::ExitBlock;
    }
    if first_go_token(code) == Some(dependency) {
        RequireLineAction::Match
    } else {
        RequireLineAction::Continue
    }
}

fn strip_line_comment(line: &str) -> &str {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let bytes = trimmed.as_bytes();
    let mut in_double = false;
    let mut in_backtick = false;
    let mut idx = 0;
    while idx < bytes.len() {
        match bytes[idx] {
            b'"' if !in_backtick => in_double = !in_double,
            b'`' if !in_double => in_backtick = !in_backtick,
            b'/' if !in_double && !in_backtick && bytes.get(idx + 1) == Some(&b'/') => {
                return &trimmed[..idx];
            }
            _ => {}
        }
        idx += 1;
    }
    trimmed
}

fn first_go_token(input: &str) -> Option<&str> {
    let trimmed = input.trim_start();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some(&rest[..end]);
    }
    if let Some(rest) = trimmed.strip_prefix('`') {
        let end = rest.find('`')?;
        return Some(&rest[..end]);
    }
    let token = trimmed.split_whitespace().next()?;
    (!token.is_empty()).then_some(token)
}
