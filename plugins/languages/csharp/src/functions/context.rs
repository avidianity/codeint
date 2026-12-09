use crate::lexer::{CSharpKind, CSharpToken};

pub(crate) struct TokenContext {
    pub(crate) matching_delim: Vec<Option<usize>>,
    pub(crate) switch_expr_arrows: Vec<bool>,
    pub(crate) switch_expr_arm_weight: Vec<u32>,
    pub(crate) case_is_non_fallthrough: Vec<bool>,
    pub(crate) in_pattern: Vec<bool>,
    pub(crate) ternary_mask: Vec<bool>,
}

impl TokenContext {
    pub(crate) fn analyze(tokens: &[CSharpToken]) -> Self {
        let len = tokens.len();
        let matching_delim = compute_matching_delims(tokens);
        let mut switch_expr_arrows = vec![false; len];
        let mut switch_expr_arm_weight = vec![0u32; len];
        let mut case_is_non_fallthrough = vec![false; len];
        let mut in_pattern = vec![false; len];

        for (idx, tok) in tokens.iter().enumerate() {
            if tok.is_kw("switch")
                && tokens.get(idx + 1).is_some_and(|next| next.text == "{")
                && let Some(close) = matching_delim[idx + 1]
            {
                scan_switch_expression(
                    tokens,
                    idx + 1,
                    close,
                    &mut switch_expr_arrows,
                    &mut switch_expr_arm_weight,
                    &mut in_pattern,
                );
            } else if tok.is_kw("case")
                && !is_goto_case(tokens, idx)
                && let Some(colon_idx) = mark_case_pattern(tokens, idx + 1, &mut in_pattern)
            {
                case_is_non_fallthrough[idx] = is_non_fallthrough_case(tokens, colon_idx);
            }
        }

        let in_type_args = compute_type_arg_mask(tokens);
        let ternary_mask = compute_ternary_mask(
            tokens,
            &switch_expr_arrows,
            &in_pattern,
            &in_type_args,
            &matching_delim,
        );

        for (idx, tok) in tokens.iter().enumerate() {
            if tok.is_kw("is") {
                mark_is_pattern(tokens, idx + 1, &ternary_mask, &mut in_pattern);
            }
        }

        Self {
            matching_delim,
            switch_expr_arrows,
            switch_expr_arm_weight,
            case_is_non_fallthrough,
            in_pattern,
            ternary_mask,
        }
    }

    pub(crate) fn is_pattern_combinator(&self, tokens: &[CSharpToken], idx: usize) -> bool {
        if !self.in_pattern[idx] {
            return false;
        }
        let tok = &tokens[idx];
        if tok.kind != CSharpKind::Ident || !matches!(tok.text.as_str(), "and" | "or") {
            return false;
        }
        let prev_ok = idx > 0
            && !matches!(
                tokens[idx - 1].text.as_str(),
                "var"
                    | "."
                    | "?."
                    | "::"
                    | ":"
                    | "is"
                    | "case"
                    | "("
                    | "["
                    | "?["
                    | "{"
                    | ","
                    | "not"
            );
        let next_ok = tokens.get(idx + 1).is_some_and(|next| {
            !matches!(
                next.text.as_str(),
                ")" | "]" | "}" | "," | ";" | ":" | "=>" | "&&" | "||" | "when"
            )
        });
        prev_ok && next_ok
    }

    pub(crate) fn matching_within(&self, open: usize, limit: usize) -> Option<usize> {
        self.matching_delim
            .get(open)
            .copied()
            .flatten()
            .filter(|&close| close > open && close < limit)
    }
}

pub(crate) fn angle_close_count(text: &str) -> usize {
    match text {
        ">" => 1,
        ">>" => 2,
        ">>>" => 3,
        _ => 0,
    }
}

pub(crate) fn is_open_delim(text: &str) -> bool {
    matches!(text, "(" | "[" | "?[" | "{")
}

pub(crate) fn is_close_delim(text: &str) -> bool {
    matches!(text, ")" | "]" | "}")
}

pub(crate) fn is_primitive_type_kw(tok: &CSharpToken) -> bool {
    tok.kind == CSharpKind::Keyword
        && matches!(
            tok.text.as_str(),
            "bool"
                | "byte"
                | "sbyte"
                | "char"
                | "decimal"
                | "double"
                | "float"
                | "int"
                | "uint"
                | "long"
                | "ulong"
                | "short"
                | "ushort"
                | "object"
                | "string"
                | "void"
        )
}

fn compute_matching_delims(tokens: &[CSharpToken]) -> Vec<Option<usize>> {
    let mut pairs = vec![None; tokens.len()];
    let mut stack: Vec<(u8, usize)> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind != CSharpKind::Punct {
            continue;
        }
        match tok.text.as_str() {
            "(" => stack.push((b'(', idx)),
            "{" => stack.push((b'{', idx)),
            "[" | "?[" => stack.push((b'[', idx)),
            ")" => pop_matching_delim(&mut stack, &mut pairs, b'(', idx),
            "}" => pop_matching_delim(&mut stack, &mut pairs, b'{', idx),
            "]" => pop_matching_delim(&mut stack, &mut pairs, b'[', idx),
            _ => {}
        }
    }
    pairs
}

fn pop_matching_delim(
    stack: &mut Vec<(u8, usize)>,
    pairs: &mut [Option<usize>],
    expected: u8,
    close_idx: usize,
) {
    if let Some(&(open_kind, open_idx)) = stack.last()
        && open_kind == expected
    {
        stack.pop();
        pairs[open_idx] = Some(close_idx);
        pairs[close_idx] = Some(open_idx);
    }
}

fn is_goto_case(tokens: &[CSharpToken], case_idx: usize) -> bool {
    case_idx > 0 && tokens[case_idx - 1].is_kw("goto")
}

fn is_non_fallthrough_case(tokens: &[CSharpToken], colon_idx: usize) -> bool {
    tokens
        .get(colon_idx + 1)
        .is_some_and(|next| !next.is_kw("case") && !next.is_kw("default"))
}

fn mark_case_pattern(
    tokens: &[CSharpToken],
    start: usize,
    in_pattern: &mut [bool],
) -> Option<usize> {
    let mut depth = 0usize;
    let mut saw_when = false;
    let mut idx = start;
    while idx < tokens.len() {
        let text = tokens[idx].text.as_str();
        if is_open_delim(text) {
            depth += 1;
        } else if is_close_delim(text) {
            if depth == 0 {
                return None;
            }
            depth -= 1;
        } else if depth == 0 {
            if text == ":" {
                return Some(idx);
            }
            if text == ";" {
                return None;
            }
            if tokens[idx].kind == CSharpKind::Ident && text == "when" {
                saw_when = true;
            }
        }
        if !saw_when {
            in_pattern[idx] = true;
        }
        idx += 1;
    }
    None
}

fn scan_switch_expression(
    tokens: &[CSharpToken],
    open_brace: usize,
    close_brace: usize,
    switch_expr_arrows: &mut [bool],
    switch_expr_arm_weight: &mut [u32],
    in_pattern: &mut [bool],
) {
    let mut depth = 0usize;
    let mut arm_start = open_brace + 1;
    let mut arm_when: Option<usize> = None;
    let mut seen_arrow = false;

    for idx in (open_brace + 1)..close_brace {
        let tok = &tokens[idx];
        let text = tok.text.as_str();
        if is_open_delim(text) {
            depth += 1;
            continue;
        }
        if is_close_delim(text) {
            depth = depth.saturating_sub(1);
            continue;
        }
        if depth > 0 {
            continue;
        }
        if tok.kind == CSharpKind::Ident && text == "when" && !seen_arrow && arm_when.is_none() {
            arm_when = Some(idx);
        } else if text == "=>" && !seen_arrow {
            switch_expr_arrows[idx] = true;
            let pattern_end = arm_when.unwrap_or(idx);
            in_pattern[arm_start..pattern_end].fill(true);
            let is_discard = arm_when.is_none()
                && pattern_end == arm_start + 1
                && tokens[arm_start].kind == CSharpKind::Ident
                && tokens[arm_start].text == "_";
            switch_expr_arm_weight[idx] = u32::from(!is_discard);
            seen_arrow = true;
        } else if text == "," {
            seen_arrow = false;
            arm_start = idx + 1;
            arm_when = None;
        }
    }
}

fn mark_is_pattern(
    tokens: &[CSharpToken],
    start: usize,
    ternary_mask: &[bool],
    in_pattern: &mut [bool],
) {
    let mut depth = 0usize;
    let mut idx = start;
    while idx < tokens.len() {
        let tok = &tokens[idx];
        let text = tok.text.as_str();
        if is_open_delim(text) {
            depth += 1;
        } else if is_close_delim(text) {
            if depth == 0 {
                break;
            }
            depth -= 1;
        } else if depth == 0
            && (ternary_mask[idx]
                || matches!(
                    text,
                    ";" | "," | "&&" | "||" | "??" | "??=" | "=>" | ":" | "=" | "==" | "!="
                )
                || (tok.kind == CSharpKind::Ident && text == "when")
                || (tok.kind == CSharpKind::Keyword
                    && matches!(
                        text,
                        "return" | "throw" | "if" | "else" | "case" | "default"
                    )))
        {
            break;
        }
        in_pattern[idx] = true;
        idx += 1;
    }
}

fn compute_type_arg_mask(tokens: &[CSharpToken]) -> Vec<bool> {
    let mut mask = vec![false; tokens.len()];
    let mut idx = 0usize;
    while idx < tokens.len() {
        if tokens[idx].text == "<"
            && let Some(after) = match_type_args(tokens, idx)
        {
            mask[(idx + 1)..after].fill(true);
            idx = after;
            continue;
        }
        idx += 1;
    }
    mask
}

pub(crate) fn match_type_args(tokens: &[CSharpToken], open_angle: usize) -> Option<usize> {
    let mut angle_depth = 1usize;
    let mut paren_depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(open_angle + 1) {
        let text = tok.text.as_str();
        if text == "(" {
            paren_depth += 1;
            continue;
        }
        if text == ")" {
            if paren_depth == 0 {
                return None;
            }
            paren_depth -= 1;
            continue;
        }
        if text == "<" {
            angle_depth += 1;
            continue;
        }
        let closes = angle_close_count(text);
        if closes > 0 {
            if closes < angle_depth {
                angle_depth -= closes;
                continue;
            }
            if paren_depth == 0 && is_valid_after_type_args(tokens.get(idx + 1)) {
                return Some(idx + 1);
            }
            return None;
        }
        if !is_type_arg_token(tok) {
            return None;
        }
    }
    None
}

fn is_type_arg_token(tok: &CSharpToken) -> bool {
    match tok.kind {
        CSharpKind::Ident => true,
        CSharpKind::Keyword => {
            is_primitive_type_kw(tok)
                || matches!(
                    tok.text.as_str(),
                    "in" | "out" | "ref" | "readonly" | "params"
                )
        }
        CSharpKind::Punct => {
            matches!(
                tok.text.as_str(),
                "." | "," | "?" | "[" | "?[" | "]" | "::" | "*"
            )
        }
        CSharpKind::NumberLit | CSharpKind::CharLit | CSharpKind::StringLit => false,
    }
}

fn is_valid_after_type_args(next: Option<&CSharpToken>) -> bool {
    let Some(tok) = next else {
        return true;
    };
    !matches!(
        tok.kind,
        CSharpKind::StringLit | CSharpKind::CharLit | CSharpKind::NumberLit
    )
}

fn compute_ternary_mask(
    tokens: &[CSharpToken],
    switch_expr_arrows: &[bool],
    in_pattern: &[bool],
    in_type_args: &[bool],
    matching_delim: &[Option<usize>],
) -> Vec<bool> {
    let mut mask = vec![false; tokens.len()];
    for idx in (0..tokens.len()).rev() {
        if tokens[idx].kind == CSharpKind::Punct && tokens[idx].text == "?" {
            mask[idx] = is_ternary_operator(
                tokens,
                idx,
                &mask,
                switch_expr_arrows,
                in_pattern,
                in_type_args,
                matching_delim,
            );
        }
    }
    mask
}

fn is_ternary_operator(
    tokens: &[CSharpToken],
    q_idx: usize,
    ternary_mask: &[bool],
    switch_expr_arrows: &[bool],
    in_pattern: &[bool],
    in_type_args: &[bool],
    matching_delim: &[Option<usize>],
) -> bool {
    if q_idx == 0 || in_pattern[q_idx] || in_type_args[q_idx] {
        return false;
    }
    let prev = &tokens[q_idx - 1];
    if (is_primitive_type_kw(prev) && !is_preceded_by_is_pattern(tokens, q_idx - 1))
        || matches!(
            prev.text.as_str(),
            "{" | "[" | "?[" | "," | ":" | ";" | "=" | "=>" | "else" | "return" | "case"
        )
    {
        return false;
    }
    if prev.text == ")"
        && let Some(open) = matching_delim[q_idx - 1]
        && open > 0
        && matches!(
            tokens[open - 1].text.as_str(),
            "if" | "for" | "foreach" | "while" | "switch" | "catch" | "lock" | "using"
        )
    {
        return false;
    }
    if is_non_ternary_follower(tokens.get(q_idx + 1)) {
        return false;
    }
    let required_colons = if is_inside_case_when_guard(tokens, q_idx) {
        2
    } else {
        1
    };
    has_required_ternary_colons(
        tokens,
        q_idx,
        required_colons,
        ternary_mask,
        switch_expr_arrows,
    )
}

fn is_preceded_by_is_pattern(tokens: &[CSharpToken], type_idx: usize) -> bool {
    type_idx > 0
        && (tokens[type_idx - 1].is_kw("is")
            || (tokens[type_idx - 1].kind == CSharpKind::Ident
                && matches!(tokens[type_idx - 1].text.as_str(), "not" | "and" | "or")))
}

fn is_non_ternary_follower(next: Option<&CSharpToken>) -> bool {
    let Some(tok) = next else {
        return true;
    };
    matches!(
        tok.text.as_str(),
        "," | ")"
            | "]"
            | "}"
            | "{"
            | ";"
            | ":"
            | "=>"
            | ">"
            | ">>"
            | ">>>"
            | "="
            | "&&"
            | "||"
            | "??"
            | "??="
            | "=="
            | "!="
            | "<="
            | ">="
            | "*"
            | "/"
            | "%"
            | "&"
            | "|"
            | "^"
            | "?"
            | "?."
            | "?["
            | "as"
            | "is"
            | "in"
            | "out"
    )
}

fn is_inside_case_when_guard(tokens: &[CSharpToken], q_idx: usize) -> bool {
    let mut depth = 0usize;
    let mut saw_when = false;
    for idx in (0..q_idx).rev() {
        let tok = &tokens[idx];
        let text = tok.text.as_str();
        if is_close_delim(text) {
            depth += 1;
            continue;
        }
        if is_open_delim(text) {
            if depth == 0 {
                return false;
            }
            depth -= 1;
            continue;
        }
        if depth > 0 {
            continue;
        }
        if matches!(text, ";" | ":") {
            return false;
        }
        if tok.kind == CSharpKind::Ident && text == "when" {
            saw_when = true;
        } else if tok.is_kw("case") {
            return saw_when;
        }
    }
    false
}

fn has_required_ternary_colons(
    tokens: &[CSharpToken],
    q_idx: usize,
    required_colons: usize,
    ternary_mask: &[bool],
    switch_expr_arrows: &[bool],
) -> bool {
    let mut depth = 0usize;
    let mut nested = 0usize;
    let mut colons = 0usize;
    let mut idx = q_idx + 1;
    while idx < tokens.len() {
        let tok = &tokens[idx];
        let text = tok.text.as_str();
        if is_open_delim(text) {
            depth += 1;
            idx += 1;
            continue;
        }
        if is_close_delim(text) {
            if depth == 0 {
                return false;
            }
            depth -= 1;
            idx += 1;
            continue;
        }
        if depth > 0 {
            idx += 1;
            continue;
        }
        if text == "<"
            && let Some(after) = match_type_args(tokens, idx)
        {
            idx = after;
            continue;
        }
        if ternary_mask[idx] {
            nested += 1;
            idx += 1;
            continue;
        }
        if text == ":" {
            if nested > 0 {
                nested -= 1;
                idx += 1;
                continue;
            }
            colons += 1;
            if colons >= required_colons {
                return true;
            }
            idx += 1;
            continue;
        }
        if matches!(text, ";" | ",") || (text == "=>" && switch_expr_arrows[idx]) {
            return false;
        }
        idx += 1;
    }
    false
}
