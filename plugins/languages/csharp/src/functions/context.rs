use crate::lexer::{CSharpKind, CSharpToken};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DelimStep {
    Nested,
    TopLevel,
    Exited,
}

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

        let in_type_args = mark_generic_type_arg_tokens(tokens);
        let ternary_mask = build_ternary_operator_mask(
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

fn step_delim(
    depth: &mut usize,
    text: &str,
    enters: fn(&str) -> bool,
    exits: fn(&str) -> bool,
) -> DelimStep {
    if enters(text) {
        *depth += 1;
        DelimStep::Nested
    } else if exits(text) {
        match depth.checked_sub(1) {
            Some(next) => {
                *depth = next;
                DelimStep::Nested
            }
            None => DelimStep::Exited,
        }
    } else if *depth > 0 {
        DelimStep::Nested
    } else {
        DelimStep::TopLevel
    }
}

pub(crate) fn step_delim_forward(depth: &mut usize, text: &str) -> DelimStep {
    step_delim(depth, text, is_open_delim, is_close_delim)
}

fn step_delim_backward(depth: &mut usize, text: &str) -> DelimStep {
    step_delim(depth, text, is_close_delim, is_open_delim)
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
    for (idx, tok) in tokens.iter().enumerate().skip(start) {
        match step_delim_forward(&mut depth, tok.text.as_str()) {
            DelimStep::Exited => return None,
            DelimStep::TopLevel => match tok.text.as_str() {
                ":" => return Some(idx),
                ";" => return None,
                "when" if tok.kind == CSharpKind::Ident => saw_when = true,
                _ => {}
            },
            DelimStep::Nested => {}
        }
        if !saw_when {
            in_pattern[idx] = true;
        }
    }
    None
}

struct SwitchArmState {
    arm_start: usize,
    arm_when: Option<usize>,
    seen_arrow: bool,
}

impl SwitchArmState {
    fn new(arm_start: usize) -> Self {
        Self {
            arm_start,
            arm_when: None,
            seen_arrow: false,
        }
    }

    fn record_arrow(
        &mut self,
        tokens: &[CSharpToken],
        idx: usize,
        switch_expr_arrows: &mut [bool],
        switch_expr_arm_weight: &mut [u32],
        in_pattern: &mut [bool],
    ) {
        switch_expr_arrows[idx] = true;
        let pattern_end = self.arm_when.unwrap_or(idx);
        in_pattern[self.arm_start..pattern_end].fill(true);
        let is_discard = self.arm_when.is_none()
            && pattern_end == self.arm_start + 1
            && tokens[self.arm_start].kind == CSharpKind::Ident
            && tokens[self.arm_start].text == "_";
        switch_expr_arm_weight[idx] = u32::from(!is_discard);
        self.seen_arrow = true;
    }

    fn reset(&mut self, next_start: usize) {
        self.seen_arrow = false;
        self.arm_start = next_start;
        self.arm_when = None;
    }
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
    let mut arm = SwitchArmState::new(open_brace + 1);
    for (idx, tok) in tokens
        .iter()
        .enumerate()
        .take(close_brace)
        .skip(open_brace + 1)
    {
        if step_delim_forward(&mut depth, tok.text.as_str()) != DelimStep::TopLevel {
            continue;
        }
        match tok.text.as_str() {
            "when"
                if tok.kind == CSharpKind::Ident && !arm.seen_arrow && arm.arm_when.is_none() =>
            {
                arm.arm_when = Some(idx);
            }
            "=>" if !arm.seen_arrow => {
                arm.record_arrow(
                    tokens,
                    idx,
                    switch_expr_arrows,
                    switch_expr_arm_weight,
                    in_pattern,
                );
            }
            "," => arm.reset(idx + 1),
            _ => {}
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
    for (idx, tok) in tokens.iter().enumerate().skip(start) {
        match step_delim_forward(&mut depth, tok.text.as_str()) {
            DelimStep::Exited => break,
            DelimStep::TopLevel if ends_is_pattern(tok, ternary_mask[idx]) => break,
            _ => in_pattern[idx] = true,
        }
    }
}

fn ends_is_pattern(tok: &CSharpToken, is_ternary_q: bool) -> bool {
    if is_ternary_q {
        return true;
    }
    let text = tok.text.as_str();
    matches!(
        text,
        ";" | "," | "&&" | "||" | "??" | "??=" | "=>" | ":" | "=" | "==" | "!="
    ) || (tok.kind == CSharpKind::Ident && text == "when")
        || (tok.kind == CSharpKind::Keyword
            && matches!(
                text,
                "return" | "throw" | "if" | "else" | "case" | "default"
            ))
}

fn mark_generic_type_arg_tokens(tokens: &[CSharpToken]) -> Vec<bool> {
    let mut flagged = vec![false; tokens.len()];
    let mut cursor = 0usize;
    while let Some(tok) = tokens.get(cursor) {
        let next = if tok.text == "<"
            && let Some(end_idx) = match_type_args(tokens, cursor)
        {
            flagged[(cursor + 1)..end_idx].fill(true);
            end_idx
        } else {
            cursor + 1
        };
        cursor = next;
    }
    flagged
}

#[derive(Clone, Copy)]
enum TypeArgStep {
    Continue,
    Matched,
    Reject,
}

struct TypeArgScanner {
    angle_depth: usize,
    paren_depth: usize,
}

impl TypeArgScanner {
    fn step(&mut self, tok: &CSharpToken, next: Option<&CSharpToken>) -> TypeArgStep {
        match tok.text.as_str() {
            "(" => {
                self.paren_depth += 1;
                TypeArgStep::Continue
            }
            ")" => match self.paren_depth.checked_sub(1) {
                Some(next_depth) => {
                    self.paren_depth = next_depth;
                    TypeArgStep::Continue
                }
                None => TypeArgStep::Reject,
            },
            "<" => {
                self.angle_depth += 1;
                TypeArgStep::Continue
            }
            text => self.step_non_open(tok, text, next),
        }
    }

    fn step_non_open(
        &mut self,
        tok: &CSharpToken,
        text: &str,
        next: Option<&CSharpToken>,
    ) -> TypeArgStep {
        let closes = angle_close_count(text);
        if closes > 0 {
            if closes < self.angle_depth {
                self.angle_depth -= closes;
                return TypeArgStep::Continue;
            }
            let valid_follower = next.is_none_or(|follower| {
                !matches!(
                    follower.kind,
                    CSharpKind::StringLit | CSharpKind::CharLit | CSharpKind::NumberLit
                )
            });
            return if self.paren_depth == 0 && valid_follower {
                TypeArgStep::Matched
            } else {
                TypeArgStep::Reject
            };
        }
        if is_type_arg_token(tok) {
            TypeArgStep::Continue
        } else {
            TypeArgStep::Reject
        }
    }
}

pub(crate) fn match_type_args(tokens: &[CSharpToken], open_angle: usize) -> Option<usize> {
    let mut scanner = TypeArgScanner {
        angle_depth: 1,
        paren_depth: 0,
    };
    for (idx, tok) in tokens.iter().enumerate().skip(open_angle + 1) {
        match scanner.step(tok, tokens.get(idx + 1)) {
            TypeArgStep::Continue => {}
            TypeArgStep::Matched => return Some(idx + 1),
            TypeArgStep::Reject => return None,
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

fn build_ternary_operator_mask(
    tokens: &[CSharpToken],
    switch_expr_arrows: &[bool],
    in_pattern: &[bool],
    in_type_args: &[bool],
    matching_delim: &[Option<usize>],
) -> Vec<bool> {
    let mut mask = vec![false; tokens.len()];
    let question_positions: Vec<usize> = tokens
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(idx, tok)| (tok.kind == CSharpKind::Punct && tok.text == "?").then_some(idx))
        .collect();
    for idx in question_positions {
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
    if is_blocked_before_ternary(tokens, q_idx, matching_delim)
        || is_non_ternary_follower(tokens.get(q_idx + 1))
    {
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

fn is_blocked_before_ternary(
    tokens: &[CSharpToken],
    q_idx: usize,
    matching_delim: &[Option<usize>],
) -> bool {
    let prev = &tokens[q_idx - 1];
    if (is_primitive_type_kw(prev) && !is_preceded_by_is_pattern(tokens, q_idx - 1))
        || matches!(
            prev.text.as_str(),
            "{" | "[" | "?[" | "," | ":" | ";" | "=" | "=>" | "else" | "return" | "case"
        )
    {
        return true;
    }
    prev.text == ")"
        && matching_delim[q_idx - 1].is_some_and(|open| {
            open > 0
                && matches!(
                    tokens[open - 1].text.as_str(),
                    "if" | "for" | "foreach" | "while" | "switch" | "catch" | "lock" | "using"
                )
        })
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
    for tok in tokens[..q_idx].iter().rev() {
        let text = tok.text.as_str();
        match step_delim_backward(&mut depth, text) {
            DelimStep::Exited => return false,
            DelimStep::Nested => {}
            DelimStep::TopLevel => {
                if matches!(text, ";" | ":") {
                    return false;
                }
                if tok.kind == CSharpKind::Ident && text == "when" {
                    saw_when = true;
                } else if tok.is_kw("case") {
                    return saw_when;
                }
            }
        }
    }
    false
}

enum ColonScanStep {
    Advance(usize),
    Found,
    Abort,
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
        let text = tokens[idx].text.as_str();
        match step_delim_forward(&mut depth, text) {
            DelimStep::Exited => return false,
            DelimStep::Nested => idx += 1,
            DelimStep::TopLevel => match step_ternary_colon_top_level(
                tokens,
                idx,
                required_colons,
                ternary_mask,
                switch_expr_arrows,
                &mut nested,
                &mut colons,
            ) {
                ColonScanStep::Advance(next) => idx = next,
                ColonScanStep::Found => return true,
                ColonScanStep::Abort => return false,
            },
        }
    }
    false
}

fn step_ternary_colon_top_level(
    tokens: &[CSharpToken],
    idx: usize,
    required_colons: usize,
    ternary_mask: &[bool],
    switch_expr_arrows: &[bool],
    nested: &mut usize,
    colons: &mut usize,
) -> ColonScanStep {
    let text = tokens[idx].text.as_str();
    if text == "<"
        && let Some(after) = match_type_args(tokens, idx)
    {
        return ColonScanStep::Advance(after);
    }
    if ternary_mask[idx] {
        *nested += 1;
        return ColonScanStep::Advance(idx + 1);
    }
    if text == ":" {
        return step_colon_counter(idx, required_colons, nested, colons);
    }
    if matches!(text, ";" | ",") || (text == "=>" && switch_expr_arrows[idx]) {
        return ColonScanStep::Abort;
    }
    ColonScanStep::Advance(idx + 1)
}

fn step_colon_counter(
    idx: usize,
    required_colons: usize,
    nested: &mut usize,
    colons: &mut usize,
) -> ColonScanStep {
    if *nested > 0 {
        *nested -= 1;
        return ColonScanStep::Advance(idx + 1);
    }
    *colons += 1;
    if *colons >= required_colons {
        ColonScanStep::Found
    } else {
        ColonScanStep::Advance(idx + 1)
    }
}
