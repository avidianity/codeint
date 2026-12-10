use crate::lexer::{CSharpKind, CSharpToken};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DelimStep {
    Nested,
    TopLevel,
    Exited,
}

pub(crate) struct TokenContext {
    pub(crate) matching_delim: Vec<Option<usize>>,
    pub(crate) type_arg_ends: Vec<Option<usize>>,
    pub(crate) close_to_open_angle: Vec<Option<usize>>,
    pub(crate) switch_expr_arrows: Vec<bool>,
    pub(crate) switch_expr_arm_weight: Vec<u32>,
    pub(crate) case_is_non_fallthrough: Vec<bool>,
    pub(crate) in_pattern: Vec<bool>,
    pub(crate) ternary_mask: Vec<bool>,
}

impl TokenContext {
    pub(crate) fn analyze(tokens: &[CSharpToken]) -> Self {
        let len = tokens.len();
        let (matching_delim, rank_spec_close) = compute_matching_delims(tokens);
        let type_suffix_start =
            compute_type_suffix_starts(tokens, &matching_delim, &rank_spec_close);
        let mut switch_expr_arrows = vec![false; len];
        let mut switch_expr_arm_weight = vec![0u32; len];
        let mut in_pattern = vec![false; len];

        let mut maps = SwitchPatternMaps {
            switch_expr_arrows: &mut switch_expr_arrows,
            switch_expr_arm_weight: &mut switch_expr_arm_weight,
            in_pattern: &mut in_pattern,
        };
        collect_switch_and_case_patterns(tokens, &matching_delim, None, &mut maps);

        let (type_arg_ends, close_to_open_angle) = compute_type_arg_ends(
            tokens,
            &matching_delim,
            &rank_spec_close,
            &type_suffix_start,
            maps.switch_expr_arrows,
            maps.in_pattern,
        );
        maps.switch_expr_arrows.fill(false);
        maps.switch_expr_arm_weight.fill(0);
        maps.in_pattern.fill(false);
        collect_switch_and_case_patterns(tokens, &matching_delim, Some(&type_arg_ends), &mut maps);

        let in_type_args = mark_generic_type_arg_tokens(&type_arg_ends);
        let ternary_mask = build_ternary_operator_mask(
            tokens,
            &TernaryLookup {
                switch_expr_arrows: &switch_expr_arrows,
                in_pattern: &in_pattern,
                in_type_args: &in_type_args,
                type_arg_ends: &type_arg_ends,
                close_to_open_angle: &close_to_open_angle,
                matching_delim: &matching_delim,
                rank_spec_close: &rank_spec_close,
                type_suffix_start: &type_suffix_start,
            },
        );
        let case_is_non_fallthrough =
            finalize_case_and_is_patterns(tokens, &type_arg_ends, &ternary_mask, &mut in_pattern);

        Self {
            matching_delim,
            type_arg_ends,
            close_to_open_angle,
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
        if !tok.is_any_contextual_kw(&["and", "or"]) {
            return false;
        }
        let prev_ok = idx > 0 && !is_pattern_combinator_blocker_before(&tokens[idx - 1]);
        let next_ok = tokens.get(idx + 1).is_some_and(|next| {
            !next.is_contextual_kw("when")
                && !matches!(
                    next.text.as_str(),
                    ")" | "]" | "}" | "," | ";" | ":" | "=>" | "&&" | "||"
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

fn is_pattern_combinator_blocker_before(tok: &CSharpToken) -> bool {
    matches!(
        tok.text.as_str(),
        "." | "?." | "::" | ":" | "(" | "[" | "?[" | "{" | ","
    ) || tok.is_any_kw(&["is", "case"])
        || tok.is_any_contextual_kw(&["var", "not"])
}

struct SwitchPatternMaps<'a> {
    switch_expr_arrows: &'a mut [bool],
    switch_expr_arm_weight: &'a mut [u32],
    in_pattern: &'a mut [bool],
}

fn collect_switch_and_case_patterns(
    tokens: &[CSharpToken],
    matching_delim: &[Option<usize>],
    type_arg_ends: Option<&[Option<usize>]>,
    maps: &mut SwitchPatternMaps<'_>,
) {
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.is_kw("switch")
            && tokens.get(idx + 1).is_some_and(|next| next.text == "{")
            && let Some(close) = matching_delim[idx + 1]
        {
            scan_switch_expression(tokens, matching_delim, type_arg_ends, idx + 1, close, maps);
        } else if tok.is_kw("case") && !is_goto_case(tokens, idx) {
            mark_case_pattern(tokens, idx + 1, maps.in_pattern);
        }
    }
}

fn finalize_case_and_is_patterns(
    tokens: &[CSharpToken],
    type_arg_ends: &[Option<usize>],
    ternary_mask: &[bool],
    in_pattern: &mut [bool],
) -> Vec<bool> {
    let mut case_is_non_fallthrough = vec![false; tokens.len()];
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.is_kw("case")
            && !is_goto_case(tokens, idx)
            && let Some(colon_idx) = find_case_colon(tokens, idx + 1, ternary_mask)
        {
            case_is_non_fallthrough[idx] = is_non_fallthrough_case(tokens, colon_idx);
        } else if tok.is_kw("is") {
            mark_is_pattern(tokens, idx + 1, type_arg_ends, ternary_mask, in_pattern);
        }
    }
    case_is_non_fallthrough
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

struct DelimFrame {
    kind: u8,
    open_idx: usize,
    all_commas: bool,
}

fn compute_matching_delims(tokens: &[CSharpToken]) -> (Vec<Option<usize>>, Vec<bool>) {
    let mut pairs = vec![None; tokens.len()];
    let mut rank_spec_close = vec![false; tokens.len()];
    let mut stack: Vec<DelimFrame> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind != CSharpKind::Punct {
            mark_non_comma(&mut stack);
            continue;
        }
        match tok.text.as_str() {
            "(" => push_delim_frame(&mut stack, b'(', idx),
            "{" => push_delim_frame(&mut stack, b'{', idx),
            "[" | "?[" => push_delim_frame(&mut stack, b'[', idx),
            ")" => pop_matching_delim(&mut stack, &mut pairs, &mut rank_spec_close, b'(', idx),
            "}" => pop_matching_delim(&mut stack, &mut pairs, &mut rank_spec_close, b'{', idx),
            "]" => pop_matching_delim(&mut stack, &mut pairs, &mut rank_spec_close, b'[', idx),
            "," => {}
            _ => mark_non_comma(&mut stack),
        }
    }
    (pairs, rank_spec_close)
}

fn mark_non_comma(stack: &mut [DelimFrame]) {
    if let Some(frame) = stack.last_mut() {
        frame.all_commas = false;
    }
}

fn push_delim_frame(stack: &mut Vec<DelimFrame>, kind: u8, open_idx: usize) {
    mark_non_comma(stack);
    stack.push(DelimFrame {
        kind,
        open_idx,
        all_commas: kind == b'[',
    });
}

fn pop_matching_delim(
    stack: &mut Vec<DelimFrame>,
    pairs: &mut [Option<usize>],
    rank_spec_close: &mut [bool],
    expected: u8,
    close_idx: usize,
) {
    if stack.last().is_some_and(|top| top.kind == expected)
        && let Some(frame) = stack.pop()
    {
        pairs[frame.open_idx] = Some(close_idx);
        pairs[close_idx] = Some(frame.open_idx);
        if expected == b'[' && frame.all_commas {
            rank_spec_close[close_idx] = true;
        }
    } else {
        mark_non_comma(stack);
    }
}

fn compute_type_suffix_starts(
    tokens: &[CSharpToken],
    matching_delim: &[Option<usize>],
    rank_spec_close: &[bool],
) -> Vec<Option<usize>> {
    let mut starts = vec![None; tokens.len() + 1];
    starts[0] = Some(0);
    for pos in 1..=tokens.len() {
        starts[pos] = match tokens[pos - 1].text.as_str() {
            "*" | "?" => starts[pos - 1],
            "]" if rank_spec_close[pos - 1] => {
                matching_delim[pos - 1].and_then(|open| starts[open])
            }
            "]" => None,
            _ => Some(pos),
        };
    }
    starts
}

fn is_goto_case(tokens: &[CSharpToken], case_idx: usize) -> bool {
    case_idx > 0 && tokens[case_idx - 1].is_kw("goto")
}

fn is_non_fallthrough_case(tokens: &[CSharpToken], colon_idx: usize) -> bool {
    tokens
        .get(colon_idx + 1)
        .is_some_and(|next| !next.is_kw("case") && !next.is_kw("default"))
}

fn mark_case_pattern(tokens: &[CSharpToken], start: usize, in_pattern: &mut [bool]) {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(start) {
        match step_delim_forward(&mut depth, tok.text.as_str()) {
            DelimStep::Exited => return,
            DelimStep::TopLevel
                if matches!(tok.text.as_str(), ":" | ";") || tok.is_contextual_kw("when") =>
            {
                return;
            }
            DelimStep::TopLevel | DelimStep::Nested => in_pattern[idx] = true,
        }
    }
}

fn find_case_colon(tokens: &[CSharpToken], start: usize, ternary_mask: &[bool]) -> Option<usize> {
    let mut depth = 0usize;
    let mut nested_ternary = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(start) {
        if depth == 0 && tok.text == "?[" && ternary_mask[idx] {
            nested_ternary += 1;
        }
        match step_delim_forward(&mut depth, tok.text.as_str()) {
            DelimStep::Exited => return None,
            DelimStep::Nested => {}
            DelimStep::TopLevel => match step_case_colon_token(
                tok.text.as_str(),
                ternary_mask[idx],
                &mut nested_ternary,
            ) {
                CaseColonStep::Continue => {}
                CaseColonStep::Found => return Some(idx),
                CaseColonStep::Abort => return None,
            },
        }
    }
    None
}

enum CaseColonStep {
    Continue,
    Found,
    Abort,
}

fn step_case_colon_token(
    text: &str,
    is_ternary_q: bool,
    nested_ternary: &mut usize,
) -> CaseColonStep {
    if is_ternary_q {
        *nested_ternary += 1;
        CaseColonStep::Continue
    } else if text == ":" {
        if *nested_ternary > 0 {
            *nested_ternary -= 1;
            CaseColonStep::Continue
        } else {
            CaseColonStep::Found
        }
    } else if text == ";" {
        CaseColonStep::Abort
    } else {
        CaseColonStep::Continue
    }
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
            && tokens[self.arm_start].is_contextual_kw("_");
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
    matching_delim: &[Option<usize>],
    type_arg_ends: Option<&[Option<usize>]>,
    open_brace: usize,
    close_brace: usize,
    maps: &mut SwitchPatternMaps<'_>,
) {
    let mut arm = SwitchArmState::new(open_brace + 1);
    let mut idx = open_brace + 1;
    while idx < close_brace {
        let tok = &tokens[idx];
        if let Some(next) = skip_switch_nested(tok, idx, close_brace, matching_delim, type_arg_ends)
        {
            idx = next;
            continue;
        }
        match tok.text.as_str() {
            "when" if tok.is_contextual_kw("when") && !arm.seen_arrow && arm.arm_when.is_none() => {
                arm.arm_when = Some(idx);
            }
            "=>" if !arm.seen_arrow => {
                arm.record_arrow(
                    tokens,
                    idx,
                    maps.switch_expr_arrows,
                    maps.switch_expr_arm_weight,
                    maps.in_pattern,
                );
            }
            "," => arm.reset(idx + 1),
            _ => {}
        }
        idx += 1;
    }
}

fn skip_switch_nested(
    tok: &CSharpToken,
    idx: usize,
    close_brace: usize,
    matching_delim: &[Option<usize>],
    type_arg_ends: Option<&[Option<usize>]>,
) -> Option<usize> {
    if tok.text == "<"
        && let Some(after) = type_arg_ends.and_then(|ends| ends[idx])
    {
        return Some(after.min(close_brace));
    }
    if is_open_delim(tok.text.as_str())
        && let Some(close) = matching_delim[idx]
        && close > idx
        && close < close_brace
    {
        return Some(close + 1);
    }
    None
}

fn mark_is_pattern(
    tokens: &[CSharpToken],
    start: usize,
    type_arg_ends: &[Option<usize>],
    ternary_mask: &[bool],
    in_pattern: &mut [bool],
) {
    let mut depth = 0usize;
    let mut idx = start;
    while idx < tokens.len() {
        let tok = &tokens[idx];
        if depth == 0
            && tok.text == "<"
            && let Some(after) = type_arg_ends[idx]
        {
            idx = after.min(tokens.len());
            continue;
        }
        if depth == 0 && ternary_mask[idx] {
            break;
        }
        match step_delim_forward(&mut depth, tok.text.as_str()) {
            DelimStep::Exited => break,
            DelimStep::TopLevel if ends_is_pattern(tok, ternary_mask[idx]) => break,
            _ => {
                in_pattern[idx] = true;
                idx += 1;
            }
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
        ";" | "," | "&&" | "||" | "??" | "??=" | "=>" | ":" | "=" | "==" | "!=" | "&" | "|" | "^"
    ) || tok.is_contextual_kw("when")
        || tok.is_any_kw(&["return", "throw", "if", "else", "case", "default"])
}

struct OpenAngle {
    open_idx: usize,
    qual_start: usize,
    paren_base: usize,
    bracket_base: usize,
}

struct TypeArgDelim {
    kind: u8,
    pending_ternary_q: usize,
}

struct TypeArgScanner<'a> {
    tokens: &'a [CSharpToken],
    matching_delim: &'a [Option<usize>],
    rank_spec_close: &'a [bool],
    type_suffix_start: &'a [Option<usize>],
    switch_expr_arrows: &'a [bool],
    in_pattern: &'a [bool],
    stack: Vec<OpenAngle>,
    delims: Vec<TypeArgDelim>,
    valid_decl_colons: Vec<bool>,
    paren_depth: usize,
    bracket_depth: usize,
    qual_start: Option<usize>,
    last_closed: Option<(usize, usize)>,
    ends: Vec<Option<usize>>,
    close_to_open_angle: Vec<Option<usize>>,
}

impl<'a> TypeArgScanner<'a> {
    fn new(
        tokens: &'a [CSharpToken],
        matching_delim: &'a [Option<usize>],
        rank_spec_close: &'a [bool],
        type_suffix_start: &'a [Option<usize>],
        switch_expr_arrows: &'a [bool],
        in_pattern: &'a [bool],
    ) -> Self {
        Self {
            tokens,
            matching_delim,
            rank_spec_close,
            type_suffix_start,
            switch_expr_arrows,
            in_pattern,
            stack: Vec::new(),
            delims: vec![TypeArgDelim {
                kind: 0,
                pending_ternary_q: 0,
            }],
            valid_decl_colons: vec![false; tokens.len()],
            paren_depth: 0,
            bracket_depth: 0,
            qual_start: None,
            last_closed: None,
            ends: vec![None; tokens.len()],
            close_to_open_angle: vec![None; tokens.len()],
        }
    }

    fn run(mut self) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
        for idx in 0..self.tokens.len() {
            self.step(idx);
        }
        (self.ends, self.close_to_open_angle)
    }

    fn step(&mut self, idx: usize) {
        let tok = &self.tokens[idx];
        if tok.kind == CSharpKind::Ident {
            self.track_ident_start(idx);
        }
        self.track_colon_context(idx, tok);
        match tok.text.as_str() {
            "(" => self.paren_depth += 1,
            ")" => self.close_paren(),
            "[" => self.bracket_depth += 1,
            "?[" => self.open_nullable_bracket(idx),
            "]" => self.close_bracket(),
            "<" => self.open_angle(idx),
            "?" if !self.stack.is_empty() => self.step_question_mark(idx),
            text => self.step_other(idx, tok, text),
        }
    }

    fn track_colon_context(&mut self, idx: usize, tok: &CSharpToken) {
        if tok.kind != CSharpKind::Punct {
            return;
        }
        let text = tok.text.as_str();
        if text == "?[" {
            self.record_possible_q_bracket(idx);
        }
        if let Some(kind) = delim_frame_kind(text) {
            self.delims.push(TypeArgDelim {
                kind,
                pending_ternary_q: 0,
            });
            return;
        }
        match text {
            ")" | "]" | "}" => self.pop_delim_frame(),
            ";" | "," => self.reset_pending_ternary(),
            "=>" if self.switch_expr_arrows[idx] => self.reset_pending_ternary(),
            "?" => self.record_possible_ternary_q(idx),
            ":" => self.record_colon(idx),
            _ => {}
        }
    }

    fn pop_delim_frame(&mut self) {
        if self.delims.len() > 1 {
            self.delims.pop();
        } else if let Some(frame) = self.delims.first_mut() {
            frame.pending_ternary_q = 0;
        }
    }

    fn reset_pending_ternary(&mut self) {
        if let Some(frame) = self.delims.last_mut() {
            frame.pending_ternary_q = 0;
        }
    }

    fn record_possible_ternary_q(&mut self, idx: usize) {
        let type_walk = TypeWalkLookup {
            matching_delim: self.matching_delim,
            type_suffix_start: self.type_suffix_start,
            close_to_open_angle: &self.close_to_open_angle,
            type_arg_ends: None,
        };
        let is_candidate = idx > 0
            && !self.in_pattern[idx]
            && !is_blocked_before_ternary(self.tokens, idx, &type_walk)
            && !is_non_ternary_follower(self.tokens.get(idx + 1));
        if is_candidate && let Some(frame) = self.delims.last_mut() {
            frame.pending_ternary_q += 1;
        }
    }

    fn record_possible_q_bracket(&mut self, idx: usize) {
        let Some(is_unambiguous) = self.classify_q_bracket_candidate(idx) else {
            return;
        };
        if let Some(frame) = self.delims.last_mut()
            && (is_unambiguous || frame.pending_ternary_q == 0)
        {
            frame.pending_ternary_q += 1;
        }
    }

    fn classify_q_bracket_candidate(&self, idx: usize) -> Option<bool> {
        let type_walk = TypeWalkLookup {
            matching_delim: self.matching_delim,
            type_suffix_start: self.type_suffix_start,
            close_to_open_angle: &self.close_to_open_angle,
            type_arg_ends: None,
        };
        let forward = ForwardTypeLookup {
            matching_delim: self.matching_delim,
            rank_spec_close: self.rank_spec_close,
            type_arg_ends: None,
        };
        classify_q_bracket_ternary(self.tokens, idx, self.in_pattern[idx], &forward, &type_walk)
    }

    fn record_colon(&mut self, idx: usize) {
        let Some(frame) = self.delims.last_mut() else {
            return;
        };
        if frame.pending_ternary_q > 0 {
            frame.pending_ternary_q -= 1;
        } else if !matches!(frame.kind, b'(' | b'[') {
            self.valid_decl_colons[idx] = true;
        }
    }

    fn track_ident_start(&mut self, idx: usize) {
        let continues_qual = idx >= 2
            && matches!(self.tokens[idx - 1].text.as_str(), "." | "::")
            && (self.tokens[idx - 2].kind == CSharpKind::Ident
                || self
                    .last_closed
                    .is_some_and(|(close_idx, _)| close_idx == idx - 2));
        if continues_qual {
            if let Some((close_idx, start)) = self.last_closed
                && close_idx == idx - 2
            {
                self.qual_start = Some(start);
            }
        } else {
            self.qual_start = Some(idx);
        }
    }

    fn open_angle(&mut self, idx: usize) {
        if let Some(delegate_idx) = fn_ptr_delegate_start(self.tokens, self.matching_delim, idx) {
            self.push_open_angle(idx, delegate_idx);
        } else if idx > 0 && self.tokens[idx - 1].kind == CSharpKind::Ident {
            let qual_start = self.qual_start.unwrap_or(idx - 1);
            self.push_open_angle(idx, qual_start);
        } else {
            self.stack.clear();
        }
    }

    fn push_open_angle(&mut self, open_idx: usize, qual_start: usize) {
        self.stack.push(OpenAngle {
            open_idx,
            qual_start,
            paren_base: self.paren_depth,
            bracket_base: self.bracket_depth,
        });
    }

    fn open_nullable_bracket(&mut self, idx: usize) {
        if !self.stack.is_empty() && !is_nullable_prefix_valid(self.tokens, idx) {
            self.stack.clear();
        }
        self.bracket_depth += 1;
    }

    fn close_paren(&mut self) {
        match self.paren_depth.checked_sub(1) {
            Some(next) => {
                self.paren_depth = next;
                while self
                    .stack
                    .last()
                    .is_some_and(|frame| frame.paren_base > next)
                {
                    self.stack.pop();
                }
            }
            None => self.stack.clear(),
        }
    }

    fn close_bracket(&mut self) {
        match self.bracket_depth.checked_sub(1) {
            Some(next) => {
                self.bracket_depth = next;
                while self
                    .stack
                    .last()
                    .is_some_and(|frame| frame.bracket_base > next)
                {
                    self.stack.pop();
                }
            }
            None => self.stack.clear(),
        }
    }

    fn step_question_mark(&mut self, idx: usize) {
        if !is_nullable_prefix_valid(self.tokens, idx) {
            self.stack.clear();
            return;
        }
        let next = self.tokens.get(idx + 1);
        if next.is_some_and(is_nullable_type_arg_follower) {
            return;
        }
        if is_tuple_nullable_follower(self.tokens, idx + 1) {
            while self
                .stack
                .last()
                .is_some_and(|frame| frame.paren_base >= self.paren_depth)
            {
                self.stack.pop();
            }
        } else {
            self.stack.clear();
        }
    }

    fn step_other(&mut self, idx: usize, tok: &CSharpToken, text: &str) {
        let closes = angle_close_count(text);
        if closes > 0 {
            self.close_angles(idx, closes);
        } else if !self.stack.is_empty() && !is_type_arg_token(tok) {
            self.stack.clear();
        }
    }

    fn close_angles(&mut self, idx: usize, closes: usize) {
        if self.stack.len() < closes {
            self.stack.clear();
            return;
        }
        let outer = &self.stack[self.stack.len() - closes];
        if self.paren_depth != outer.paren_base
            || self.bracket_depth != outer.bracket_base
            || !is_valid_type_arg_follower(
                self.tokens,
                &self.valid_decl_colons,
                outer.qual_start,
                idx,
            )
        {
            self.stack.clear();
            return;
        }
        for _ in 0..closes {
            let Some(frame) = self.stack.pop() else {
                break;
            };
            if self.paren_depth == frame.paren_base && self.bracket_depth == frame.bracket_base {
                self.ends[frame.open_idx] = Some(idx + 1);
                self.close_to_open_angle[idx] = Some(frame.open_idx);
                self.last_closed = Some((idx, frame.qual_start));
            }
        }
    }
}

fn compute_type_arg_ends(
    tokens: &[CSharpToken],
    matching_delim: &[Option<usize>],
    rank_spec_close: &[bool],
    type_suffix_start: &[Option<usize>],
    switch_expr_arrows: &[bool],
    in_pattern: &[bool],
) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
    TypeArgScanner::new(
        tokens,
        matching_delim,
        rank_spec_close,
        type_suffix_start,
        switch_expr_arrows,
        in_pattern,
    )
    .run()
}

fn delim_frame_kind(text: &str) -> Option<u8> {
    match text {
        "(" => Some(b'('),
        "{" => Some(b'{'),
        "[" | "?[" => Some(b'['),
        _ => None,
    }
}

pub(crate) fn fn_ptr_delegate_start(
    tokens: &[CSharpToken],
    matching_delim: &[Option<usize>],
    lt_idx: usize,
) -> Option<usize> {
    let pos = walk_back_fn_ptr_calling_conv(tokens, matching_delim, lt_idx)?;
    (pos >= 2 && tokens[pos - 1].text == "*" && tokens[pos - 2].is_kw("delegate"))
        .then_some(pos - 2)
}

fn walk_back_fn_ptr_calling_conv(
    tokens: &[CSharpToken],
    matching_delim: &[Option<usize>],
    pos: usize,
) -> Option<usize> {
    if pos == 0 {
        return None;
    }
    let prev = &tokens[pos - 1];
    if prev.text == "]" {
        let open = matching_delim[pos - 1]?;
        return (open > 0 && tokens[open - 1].is_contextual_kw("unmanaged")).then_some(open - 1);
    }
    if prev.is_any_contextual_kw(&["managed", "unmanaged"]) {
        return Some(pos - 1);
    }
    Some(pos)
}

fn is_nullable_prefix_valid(tokens: &[CSharpToken], idx: usize) -> bool {
    idx > 0 && {
        let prev = &tokens[idx - 1];
        prev.kind == CSharpKind::Ident
            || is_primitive_type_kw(prev)
            || matches!(prev.text.as_str(), ">" | ">>" | ">>>" | "]" | ")")
    }
}

fn is_nullable_type_arg_follower(tok: &CSharpToken) -> bool {
    tok.kind == CSharpKind::Punct && matches!(tok.text.as_str(), "," | ">" | ">>" | ">>>" | "[")
}

fn is_tuple_nullable_follower(tokens: &[CSharpToken], next_idx: usize) -> bool {
    let Some(next) = tokens.get(next_idx) else {
        return false;
    };
    if next.text == ")" {
        return true;
    }
    next.kind == CSharpKind::Ident
        && tokens
            .get(next_idx + 1)
            .is_some_and(|after| matches!(after.text.as_str(), "," | ")"))
}

fn is_valid_type_arg_follower(
    tokens: &[CSharpToken],
    valid_decl_colons: &[bool],
    qual_start: usize,
    close_idx: usize,
) -> bool {
    let Some(follower) = tokens.get(close_idx + 1) else {
        return true;
    };
    match follower.kind {
        CSharpKind::NumberLit | CSharpKind::CharLit | CSharpKind::StringLit => false,
        CSharpKind::Punct => is_valid_type_arg_punct_follower(follower.text.as_str()),
        CSharpKind::Keyword => follower.is_any_kw(&["is", "as", "this", "operator"]),
        CSharpKind::Ident => is_valid_type_arg_ident_follower(
            tokens,
            valid_decl_colons,
            qual_start,
            close_idx,
            follower,
        ),
    }
}

fn is_valid_type_arg_punct_follower(text: &str) -> bool {
    matches!(
        text,
        "(" | ")"
            | "["
            | "?["
            | "]"
            | "{"
            | "}"
            | ","
            | ";"
            | ":"
            | "."
            | "?."
            | "?"
            | "*"
            | "=="
            | "!="
            | "&&"
            | "||"
            | "&"
            | "|"
            | "^"
            | "??"
            | ">"
            | ">>"
            | ">>>"
            | "=>"
    )
}

fn is_valid_type_arg_ident_follower(
    tokens: &[CSharpToken],
    valid_decl_colons: &[bool],
    qual_start: usize,
    close_idx: usize,
    follower: &CSharpToken,
) -> bool {
    let before = qual_start.checked_sub(1).map(|i| (i, &tokens[i]));
    if before.is_some_and(|(idx, prev)| !is_valid_type_decl_before(prev, valid_decl_colons[idx])) {
        return false;
    }
    let after = tokens.get(close_idx + 2);
    if follower.is_contextual_kw("where") {
        return after.is_some_and(|tok| tok.kind == CSharpKind::Ident);
    }
    if follower.is_any_contextual_kw(&["and", "or", "when"]) {
        return after.is_some_and(is_pattern_after_combinator);
    }
    if before.is_some_and(|(_, prev)| is_pattern_before_type(prev)) {
        return true;
    }
    if before.is_some_and(|(_, prev)| prev.text == ":") && after.is_some_and(|tok| tok.text == "}")
    {
        return true;
    }
    after.is_none_or(is_valid_type_arg_after_ident)
}

fn is_pattern_after_combinator(tok: &CSharpToken) -> bool {
    !matches!(
        tok.text.as_str(),
        ")" | "]" | "}" | "," | ";" | ":" | "?" | "&&" | "||" | "==" | "!="
    )
}

fn is_valid_type_arg_after_ident(tok: &CSharpToken) -> bool {
    tok.is_kw("in")
        || tok.is_any_contextual_kw(&["when", "and", "or"])
        || matches!(
            tok.text.as_str(),
            "=" | ";" | "," | ")" | "{" | "=>" | "(" | "<" | "."
        )
}

fn is_valid_type_decl_before(tok: &CSharpToken, valid_decl_colon: bool) -> bool {
    if tok.text == ":" {
        return valid_decl_colon;
    }
    matches!(tok.text.as_str(), "{" | "}" | ";" | "]" | "(" | ",")
        || tok.is_any_kw(&[
            "public",
            "private",
            "protected",
            "internal",
            "static",
            "readonly",
            "volatile",
            "const",
            "virtual",
            "override",
            "abstract",
            "sealed",
            "extern",
            "unsafe",
            "new",
            "ref",
            "in",
            "out",
            "params",
            "class",
            "struct",
            "interface",
            "delegate",
            "event",
            "using",
            "fixed",
            "foreach",
            "for",
            "catch",
            "is",
            "case",
        ])
        || tok.is_any_contextual_kw(&[
            "partial",
            "async",
            "required",
            "scoped",
            "file",
            "record",
            "and",
            "or",
            "not",
            "where",
            "extension",
        ])
}

fn is_pattern_before_type(tok: &CSharpToken) -> bool {
    tok.is_any_kw(&["is", "case"]) || tok.is_any_contextual_kw(&["and", "or", "not"])
}

fn mark_generic_type_arg_tokens(type_arg_ends: &[Option<usize>]) -> Vec<bool> {
    let mut flagged = vec![false; type_arg_ends.len()];
    let mut cursor = 0usize;
    while cursor < type_arg_ends.len() {
        if let Some(end_idx) = type_arg_ends[cursor] {
            flagged[(cursor + 1)..end_idx].fill(true);
            cursor = end_idx;
        } else {
            cursor += 1;
        }
    }
    flagged
}

fn is_type_arg_token(tok: &CSharpToken) -> bool {
    match tok.kind {
        CSharpKind::Ident => true,
        CSharpKind::Keyword => {
            is_primitive_type_kw(tok)
                || tok.is_any_kw(&["in", "out", "ref", "readonly", "params", "delegate"])
        }
        CSharpKind::Punct => matches!(tok.text.as_str(), "." | "," | "::" | "*"),
        CSharpKind::NumberLit | CSharpKind::CharLit | CSharpKind::StringLit => false,
    }
}

struct TernaryLookup<'a> {
    switch_expr_arrows: &'a [bool],
    in_pattern: &'a [bool],
    in_type_args: &'a [bool],
    type_arg_ends: &'a [Option<usize>],
    close_to_open_angle: &'a [Option<usize>],
    matching_delim: &'a [Option<usize>],
    rank_spec_close: &'a [bool],
    type_suffix_start: &'a [Option<usize>],
}

struct TypeWalkLookup<'a> {
    matching_delim: &'a [Option<usize>],
    type_suffix_start: &'a [Option<usize>],
    close_to_open_angle: &'a [Option<usize>],
    type_arg_ends: Option<&'a [Option<usize>]>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaseGuardState {
    None,
    InPattern,
    InWhenGuard,
}

struct PendingQuestion {
    q_idx: usize,
    needs_extra_colon: bool,
}

struct TernaryFrame {
    pending_q: Vec<PendingQuestion>,
    awaiting_extra: Vec<usize>,
    ambiguous_q: Vec<usize>,
    case_state: CaseGuardState,
}

impl TernaryFrame {
    fn new() -> Self {
        Self {
            pending_q: Vec::new(),
            awaiting_extra: Vec::new(),
            ambiguous_q: Vec::new(),
            case_state: CaseGuardState::None,
        }
    }

    fn reset(&mut self) {
        self.pending_q.clear();
        self.awaiting_extra.clear();
        self.ambiguous_q.clear();
        self.case_state = CaseGuardState::None;
    }

    fn handle_colon(&mut self, mask: &mut [bool]) {
        self.case_state = CaseGuardState::None;
        let Some(pending) = self.pending_q.pop() else {
            self.confirm_pending_extra_or_ambiguous(mask);
            return;
        };
        while self
            .awaiting_extra
            .last()
            .is_some_and(|&q_idx| q_idx > pending.q_idx)
        {
            if let Some(confirmed) = self.awaiting_extra.pop() {
                mask[confirmed] = true;
            }
        }
        if pending.needs_extra_colon {
            self.awaiting_extra.push(pending.q_idx);
        } else {
            mask[pending.q_idx] = true;
        }
    }

    fn confirm_pending_extra_or_ambiguous(&mut self, mask: &mut [bool]) {
        if !self.awaiting_extra.is_empty() {
            for confirmed in self.awaiting_extra.drain(..) {
                mask[confirmed] = true;
            }
        } else if let Some(q_idx) = self.ambiguous_q.pop() {
            mask[q_idx] = true;
        }
    }
}

fn build_ternary_operator_mask(tokens: &[CSharpToken], lookup: &TernaryLookup<'_>) -> Vec<bool> {
    let mut mask = vec![false; tokens.len()];
    let mut frames = vec![TernaryFrame::new()];
    let mut idx = 0usize;
    while idx < tokens.len() {
        idx = step_ternary_scan(tokens, idx, lookup, &mut frames, &mut mask);
    }
    mask
}

fn step_ternary_scan(
    tokens: &[CSharpToken],
    idx: usize,
    lookup: &TernaryLookup<'_>,
    frames: &mut Vec<TernaryFrame>,
    mask: &mut [bool],
) -> usize {
    if tokens[idx].kind == CSharpKind::Punct
        && let Some(next) = step_ternary_delim(tokens, idx, lookup, frames)
    {
        return next;
    }
    if let Some(frame) = frames.last_mut() {
        step_ternary_frame(tokens, idx, lookup, frame, mask);
    }
    idx + 1
}

fn step_ternary_delim(
    tokens: &[CSharpToken],
    idx: usize,
    lookup: &TernaryLookup<'_>,
    frames: &mut Vec<TernaryFrame>,
) -> Option<usize> {
    let text = tokens[idx].text.as_str();
    if text == "<"
        && let Some(after) = lookup.type_arg_ends[idx]
    {
        return Some(after);
    }
    if text == "?["
        && let Some(frame) = frames.last_mut()
    {
        step_ternary_q_bracket(tokens, idx, lookup, frame);
    }
    if is_open_delim(text) {
        frames.push(TernaryFrame::new());
        return Some(idx + 1);
    }
    if is_close_delim(text) {
        pop_or_reset_ternary_frame(frames);
        return Some(idx + 1);
    }
    None
}

fn pop_or_reset_ternary_frame(frames: &mut Vec<TernaryFrame>) {
    if frames.len() > 1 {
        frames.pop();
    } else {
        frames[0].reset();
    }
}

struct ForwardTypeLookup<'a> {
    matching_delim: &'a [Option<usize>],
    rank_spec_close: &'a [bool],
    type_arg_ends: Option<&'a [Option<usize>]>,
}

fn classify_q_bracket_ternary(
    tokens: &[CSharpToken],
    idx: usize,
    blocked_context: bool,
    forward: &ForwardTypeLookup<'_>,
    type_walk: &TypeWalkLookup<'_>,
) -> Option<bool> {
    if idx == 0 || blocked_context {
        return None;
    }
    let close = forward.matching_delim[idx]?;
    let is_coll = tokens.get(close + 1).is_some_and(|tok| tok.text == ":");
    let is_attr_lambda = !is_coll && is_q_bracket_attr_lambda(tokens, idx, close, forward);
    if (!is_coll && !is_attr_lambda) || is_blocked_before_ternary(tokens, idx, type_walk) {
        return None;
    }
    Some(is_attr_lambda || close == idx + 1)
}

fn step_ternary_q_bracket(
    tokens: &[CSharpToken],
    idx: usize,
    lookup: &TernaryLookup<'_>,
    frame: &mut TernaryFrame,
) {
    let type_walk = TypeWalkLookup {
        matching_delim: lookup.matching_delim,
        type_suffix_start: lookup.type_suffix_start,
        close_to_open_angle: lookup.close_to_open_angle,
        type_arg_ends: Some(lookup.type_arg_ends),
    };
    let forward = ForwardTypeLookup {
        matching_delim: lookup.matching_delim,
        rank_spec_close: lookup.rank_spec_close,
        type_arg_ends: Some(lookup.type_arg_ends),
    };
    let blocked = lookup.in_pattern[idx] || lookup.in_type_args[idx];
    let Some(is_unambiguous) =
        classify_q_bracket_ternary(tokens, idx, blocked, &forward, &type_walk)
    else {
        return;
    };
    if is_unambiguous || (frame.pending_q.is_empty() && frame.awaiting_extra.is_empty()) {
        frame.pending_q.push(PendingQuestion {
            q_idx: idx,
            needs_extra_colon: frame.case_state == CaseGuardState::InWhenGuard,
        });
    } else {
        frame.ambiguous_q.push(idx);
    }
}

fn is_q_bracket_attr_lambda(
    tokens: &[CSharpToken],
    q_idx: usize,
    close: usize,
    lookup: &ForwardTypeLookup<'_>,
) -> bool {
    if !is_plausible_attr_list(tokens, q_idx, close) {
        return false;
    }
    let Some(pos) = skip_following_plausible_attr_lists(tokens, close + 1, lookup.matching_delim)
    else {
        return false;
    };
    let pos = skip_forward_lambda_modifiers(tokens, pos);
    let (pos, had_ref) = skip_forward_ref_readonly(tokens, pos);
    if !had_ref && is_lambda_params_and_arrow(tokens, pos, lookup.matching_delim) {
        return true;
    }
    skip_forward_lambda_return_type(tokens, pos, lookup)
        .is_some_and(|after_type| is_paren_lambda_at(tokens, after_type, lookup.matching_delim))
}

fn is_plausible_attr_list(tokens: &[CSharpToken], open: usize, close: usize) -> bool {
    let Some(first) = tokens.get(open + 1).filter(|_| open + 1 < close) else {
        return false;
    };
    first.kind == CSharpKind::Ident
        || (first.is_any_kw(&["return", "event"])
            && tokens
                .get(open + 2)
                .filter(|_| open + 2 < close)
                .is_some_and(|tok| tok.text == ":"))
}

fn skip_following_plausible_attr_lists(
    tokens: &[CSharpToken],
    mut pos: usize,
    matching_delim: &[Option<usize>],
) -> Option<usize> {
    while tokens.get(pos).is_some_and(|tok| tok.text == "[") {
        let close = matching_delim[pos]?;
        if !is_plausible_attr_list(tokens, pos, close) {
            return None;
        }
        pos = close + 1;
    }
    Some(pos)
}

fn skip_forward_lambda_modifiers(tokens: &[CSharpToken], mut pos: usize) -> usize {
    while tokens
        .get(pos)
        .is_some_and(|tok| tok.is_kw("static") || tok.is_contextual_kw("async"))
    {
        pos += 1;
    }
    pos
}

fn skip_forward_ref_readonly(tokens: &[CSharpToken], mut pos: usize) -> (usize, bool) {
    let start = pos;
    if tokens.get(pos).is_some_and(|tok| tok.is_kw("ref")) {
        pos += 1;
        if tokens.get(pos).is_some_and(|tok| tok.is_kw("readonly")) {
            pos += 1;
        }
    }
    (pos, pos > start)
}

fn is_lambda_params_and_arrow(
    tokens: &[CSharpToken],
    pos: usize,
    matching_delim: &[Option<usize>],
) -> bool {
    if is_paren_lambda_at(tokens, pos, matching_delim) {
        return true;
    }
    tokens
        .get(pos)
        .is_some_and(|tok| tok.kind == CSharpKind::Ident)
        && tokens.get(pos + 1).is_some_and(|tok| tok.text == "=>")
}

fn is_paren_lambda_at(
    tokens: &[CSharpToken],
    pos: usize,
    matching_delim: &[Option<usize>],
) -> bool {
    tokens.get(pos).is_some_and(|tok| tok.text == "(")
        && matching_delim[pos]
            .and_then(|close| tokens.get(close + 1))
            .is_some_and(|after| after.text == "=>")
}

fn skip_forward_lambda_return_type(
    tokens: &[CSharpToken],
    pos: usize,
    lookup: &ForwardTypeLookup<'_>,
) -> Option<usize> {
    let after_head = skip_forward_type_head(tokens, pos, lookup)?;
    skip_forward_type_suffixes(tokens, after_head, lookup)
}

fn skip_forward_type_head(
    tokens: &[CSharpToken],
    pos: usize,
    lookup: &ForwardTypeLookup<'_>,
) -> Option<usize> {
    let first = tokens.get(pos)?;
    if first.text == "(" {
        let close = lookup.matching_delim[pos]?;
        return has_top_level_tuple_comma_raw(
            tokens,
            pos,
            close,
            lookup.matching_delim,
            lookup.type_arg_ends,
        )
        .then_some(close + 1);
    }
    if is_primitive_type_kw(first) {
        return Some(pos + 1);
    }
    if first.is_kw("delegate") {
        return skip_forward_fn_ptr_type(tokens, pos, lookup);
    }
    skip_forward_qualified_type(tokens, pos, lookup)
}

fn skip_forward_qualified_type(
    tokens: &[CSharpToken],
    pos: usize,
    lookup: &ForwardTypeLookup<'_>,
) -> Option<usize> {
    let mut cursor = skip_forward_type_segment(tokens, pos, lookup)?;
    while tokens
        .get(cursor)
        .is_some_and(|tok| matches!(tok.text.as_str(), "." | "::"))
    {
        cursor = skip_forward_type_segment(tokens, cursor + 1, lookup)?;
    }
    Some(cursor)
}

fn skip_forward_type_segment(
    tokens: &[CSharpToken],
    pos: usize,
    lookup: &ForwardTypeLookup<'_>,
) -> Option<usize> {
    let tok = tokens.get(pos)?;
    if tok.kind != CSharpKind::Ident
        || tok.is_any_contextual_kw(&["var", "await", "yield", "async"])
    {
        return None;
    }
    let next = pos + 1;
    if tokens.get(next).is_some_and(|t| t.text == "<") {
        skip_forward_angle_list(tokens, next, lookup)
    } else {
        Some(next)
    }
}

fn skip_forward_fn_ptr_type(
    tokens: &[CSharpToken],
    pos: usize,
    lookup: &ForwardTypeLookup<'_>,
) -> Option<usize> {
    if !tokens.get(pos + 1).is_some_and(|tok| tok.text == "*") {
        return None;
    }
    let cursor = skip_forward_calling_conv(tokens, pos + 2, lookup.matching_delim)?;
    if tokens.get(cursor).is_some_and(|tok| tok.text == "<") {
        skip_forward_angle_list(tokens, cursor, lookup)
    } else {
        None
    }
}

fn skip_forward_calling_conv(
    tokens: &[CSharpToken],
    pos: usize,
    matching_delim: &[Option<usize>],
) -> Option<usize> {
    let Some(tok) = tokens.get(pos) else {
        return Some(pos);
    };
    if tok.is_contextual_kw("managed") {
        return Some(pos + 1);
    }
    if !tok.is_contextual_kw("unmanaged") {
        return Some(pos);
    }
    let after = pos + 1;
    if tokens.get(after).is_some_and(|t| t.text == "[") {
        Some(matching_delim[after]? + 1)
    } else {
        Some(after)
    }
}

enum ForwardAngleStep {
    Advance(usize),
    Done(usize),
    Invalid,
}

fn skip_forward_angle_list(
    tokens: &[CSharpToken],
    open: usize,
    lookup: &ForwardTypeLookup<'_>,
) -> Option<usize> {
    if let Some(ends) = lookup.type_arg_ends {
        return ends[open];
    }
    let mut depth = 0usize;
    let mut idx = open;
    while idx < tokens.len() {
        match step_forward_angle_token(&tokens[idx], idx, lookup, &mut depth) {
            ForwardAngleStep::Advance(next) => idx = next,
            ForwardAngleStep::Done(end) => return Some(end),
            ForwardAngleStep::Invalid => return None,
        }
    }
    None
}

fn step_forward_angle_token(
    tok: &CSharpToken,
    idx: usize,
    lookup: &ForwardTypeLookup<'_>,
    depth: &mut usize,
) -> ForwardAngleStep {
    let text = tok.text.as_str();
    let closes = angle_close_count(text);
    if closes > 0 {
        *depth = depth.saturating_sub(closes);
        return if *depth == 0 {
            ForwardAngleStep::Done(idx + 1)
        } else {
            ForwardAngleStep::Advance(idx + 1)
        };
    }
    match text {
        "<" => {
            *depth += 1;
            ForwardAngleStep::Advance(idx + 1)
        }
        "(" => lookup.matching_delim[idx].map_or(ForwardAngleStep::Invalid, |close| {
            ForwardAngleStep::Advance(close + 1)
        }),
        "[" | "?[" => lookup.matching_delim[idx]
            .filter(|&close| lookup.rank_spec_close[close])
            .map_or(ForwardAngleStep::Invalid, |close| {
                ForwardAngleStep::Advance(close + 1)
            }),
        "?" => ForwardAngleStep::Advance(idx + 1),
        _ if is_type_arg_token(tok) => ForwardAngleStep::Advance(idx + 1),
        _ => ForwardAngleStep::Invalid,
    }
}

fn skip_forward_type_suffixes(
    tokens: &[CSharpToken],
    mut pos: usize,
    lookup: &ForwardTypeLookup<'_>,
) -> Option<usize> {
    while let Some(tok) = tokens.get(pos) {
        match tok.text.as_str() {
            "?" | "*" => pos += 1,
            "[" | "?[" => {
                let close = lookup.matching_delim[pos]?;
                if !lookup.rank_spec_close[close] {
                    return None;
                }
                pos = close + 1;
            }
            _ => break,
        }
    }
    Some(pos)
}

fn step_ternary_frame(
    tokens: &[CSharpToken],
    idx: usize,
    lookup: &TernaryLookup<'_>,
    frame: &mut TernaryFrame,
    mask: &mut [bool],
) {
    let tok = &tokens[idx];
    if tok.is_kw("case") && !is_goto_case(tokens, idx) {
        frame.reset();
        frame.case_state = CaseGuardState::InPattern;
        return;
    }
    if tok.is_contextual_kw("when") && frame.case_state == CaseGuardState::InPattern {
        frame.case_state = CaseGuardState::InWhenGuard;
        return;
    }
    if tok.kind == CSharpKind::Punct {
        step_ternary_punct(tokens, idx, tok.text.as_str(), lookup, frame, mask);
    }
}

fn step_ternary_punct(
    tokens: &[CSharpToken],
    idx: usize,
    text: &str,
    lookup: &TernaryLookup<'_>,
    frame: &mut TernaryFrame,
    mask: &mut [bool],
) {
    match text {
        "?" if is_ternary_candidate(tokens, idx, lookup) => {
            frame.pending_q.push(PendingQuestion {
                q_idx: idx,
                needs_extra_colon: frame.case_state == CaseGuardState::InWhenGuard,
            });
        }
        ":" => frame.handle_colon(mask),
        ";" | "," => frame.reset(),
        "=>" if lookup.switch_expr_arrows[idx] => frame.reset(),
        _ => {}
    }
}

fn is_ternary_candidate(tokens: &[CSharpToken], q_idx: usize, lookup: &TernaryLookup<'_>) -> bool {
    let type_walk = TypeWalkLookup {
        matching_delim: lookup.matching_delim,
        type_suffix_start: lookup.type_suffix_start,
        close_to_open_angle: lookup.close_to_open_angle,
        type_arg_ends: Some(lookup.type_arg_ends),
    };
    q_idx > 0
        && !lookup.in_pattern[q_idx]
        && !lookup.in_type_args[q_idx]
        && !is_blocked_before_ternary(tokens, q_idx, &type_walk)
        && !is_non_ternary_follower(tokens.get(q_idx + 1))
}

fn is_blocked_before_ternary(
    tokens: &[CSharpToken],
    q_idx: usize,
    lookup: &TypeWalkLookup<'_>,
) -> bool {
    let prev = &tokens[q_idx - 1];
    if (is_primitive_type_kw(prev) && !is_preceded_by_is_pattern(tokens, q_idx - 1))
        || matches!(
            prev.text.as_str(),
            "{" | "[" | "?[" | "," | ":" | ";" | "=" | "=>"
        )
        || prev.is_any_kw(&["else", "return", "case", "class"])
        || is_nullable_array_creation_q(tokens, q_idx, lookup)
        || is_nullable_lambda_return_type_q(tokens, q_idx, lookup)
    {
        return true;
    }
    prev.text == ")"
        && lookup.matching_delim[q_idx - 1].is_some_and(|open| {
            open > 0
                && tokens[open - 1].is_any_kw(&[
                    "if", "for", "foreach", "while", "switch", "catch", "lock", "using",
                ])
        })
}

fn is_nullable_array_creation_q(
    tokens: &[CSharpToken],
    q_idx: usize,
    lookup: &TypeWalkLookup<'_>,
) -> bool {
    let starts_array =
        tokens[q_idx].text == "?[" || tokens.get(q_idx + 1).is_some_and(|tok| tok.text == "[");
    if !starts_array {
        return false;
    }
    let Some(after_suffix) = lookup.type_suffix_start[q_idx] else {
        return false;
    };
    walk_back_type_core(tokens, lookup, after_suffix, 0)
        .is_some_and(|type_start| type_start > 0 && tokens[type_start - 1].is_kw("new"))
}

fn is_nullable_lambda_return_type_q(
    tokens: &[CSharpToken],
    q_idx: usize,
    lookup: &TypeWalkLookup<'_>,
) -> bool {
    if !is_followed_by_paren_lambda(tokens, q_idx, lookup.matching_delim) {
        return false;
    }
    let Some(after_suffix) = lookup.type_suffix_start[q_idx] else {
        return false;
    };
    let had_suffix = after_suffix < q_idx;
    let Some(type_start) = walk_back_type_core(tokens, lookup, after_suffix, 0) else {
        return false;
    };
    let is_non_expr_type = had_suffix
        || is_primitive_type_kw(&tokens[after_suffix - 1])
        || tokens[after_suffix - 1].text == ")";
    has_lambda_return_type_prefix(tokens, lookup.matching_delim, type_start, is_non_expr_type)
}

fn is_followed_by_paren_lambda(
    tokens: &[CSharpToken],
    q_idx: usize,
    matching_delim: &[Option<usize>],
) -> bool {
    is_paren_lambda_at(tokens, q_idx + 1, matching_delim)
}

fn has_lambda_return_type_prefix(
    tokens: &[CSharpToken],
    matching_delim: &[Option<usize>],
    type_start: usize,
    is_non_expr_type: bool,
) -> bool {
    let allow_async = tokens[type_start].text != "(";
    let after_ref = walk_back_ref_readonly(tokens, type_start, 0);
    let after_mods = walk_back_lambda_modifiers_with_async(tokens, after_ref, 0, allow_async);
    if after_mods < type_start {
        return true;
    }
    let after_attrs = walk_back_attr_lists_raw(tokens, matching_delim, type_start, 0);
    if after_attrs < type_start {
        return is_lambda_start_boundary(tokens, after_attrs, 0)
            || is_ternary_q_bracket_attr(tokens, matching_delim, after_attrs);
    }
    is_non_expr_type && is_lambda_start_boundary(tokens, type_start, 0)
}

fn is_ternary_q_bracket_attr(
    tokens: &[CSharpToken],
    matching_delim: &[Option<usize>],
    idx: usize,
) -> bool {
    tokens[idx].text == "?["
        && matching_delim[idx].is_some_and(|close| is_plausible_attr_list(tokens, idx, close))
}

pub(crate) fn walk_back_return_type_core(
    tokens: &[CSharpToken],
    ctx: &TokenContext,
    pos: usize,
    min_idx: usize,
) -> Option<usize> {
    let lookup = TypeWalkLookup {
        matching_delim: &ctx.matching_delim,
        type_suffix_start: &[],
        close_to_open_angle: &ctx.close_to_open_angle,
        type_arg_ends: Some(&ctx.type_arg_ends),
    };
    walk_back_type_core(tokens, &lookup, pos, min_idx)
}

fn walk_back_type_core(
    tokens: &[CSharpToken],
    lookup: &TypeWalkLookup<'_>,
    pos: usize,
    min_idx: usize,
) -> Option<usize> {
    if pos <= min_idx {
        return None;
    }
    let last = &tokens[pos - 1];
    if last.text == ")" {
        return lookup.matching_delim[pos - 1].filter(|&open| {
            open >= min_idx
                && has_top_level_tuple_comma_raw(
                    tokens,
                    open,
                    pos - 1,
                    lookup.matching_delim,
                    lookup.type_arg_ends,
                )
        });
    }
    if is_primitive_type_kw(last) {
        return Some(pos - 1);
    }
    if angle_close_count(last.text.as_str()) > 0
        && let Some(open_angle) = lookup.close_to_open_angle[pos - 1].filter(|&o| o >= min_idx)
        && let Some(delegate_idx) = fn_ptr_delegate_start(tokens, lookup.matching_delim, open_angle)
        && delegate_idx >= min_idx
    {
        return Some(delegate_idx);
    }
    walk_back_qualified_type(tokens, lookup.close_to_open_angle, pos, min_idx)
}

pub(crate) fn has_top_level_tuple_comma(
    tokens: &[CSharpToken],
    open: usize,
    close: usize,
    ctx: &TokenContext,
) -> bool {
    has_top_level_tuple_comma_raw(
        tokens,
        open,
        close,
        &ctx.matching_delim,
        Some(&ctx.type_arg_ends),
    )
}

fn has_top_level_tuple_comma_raw(
    tokens: &[CSharpToken],
    open: usize,
    close: usize,
    matching_delim: &[Option<usize>],
    type_arg_ends: Option<&[Option<usize>]>,
) -> bool {
    let mut angle_depth = 0usize;
    let mut idx = open + 1;
    while idx < close {
        let text = tokens[idx].text.as_str();
        if text == "," && angle_depth == 0 {
            return true;
        }
        idx = step_tuple_comma_idx(
            text,
            idx,
            close,
            matching_delim,
            type_arg_ends,
            &mut angle_depth,
        );
    }
    false
}

fn step_tuple_comma_idx(
    text: &str,
    idx: usize,
    close: usize,
    matching_delim: &[Option<usize>],
    type_arg_ends: Option<&[Option<usize>]>,
    angle_depth: &mut usize,
) -> usize {
    if text == "<"
        && let Some(after) = type_arg_ends.and_then(|ends| ends[idx])
    {
        return after.min(close);
    }
    if is_open_delim(text)
        && let Some(inner_close) = matching_delim[idx]
        && inner_close > idx
        && inner_close < close
    {
        return inner_close + 1;
    }
    if type_arg_ends.is_none() {
        let closes = angle_close_count(text);
        if text == "<" {
            *angle_depth += 1;
        } else if closes > 0 {
            *angle_depth = angle_depth.saturating_sub(closes);
        }
    }
    idx + 1
}

fn walk_back_qualified_type(
    tokens: &[CSharpToken],
    close_to_open_angle: &[Option<usize>],
    mut pos: usize,
    min_idx: usize,
) -> Option<usize> {
    pos = walk_back_type_segment(tokens, close_to_open_angle, pos, min_idx)?;
    while pos >= min_idx + 2 && matches!(tokens[pos - 1].text.as_str(), "." | "::") {
        pos = walk_back_type_segment(tokens, close_to_open_angle, pos - 1, min_idx)?;
    }
    Some(pos)
}

fn walk_back_type_segment(
    tokens: &[CSharpToken],
    close_to_open_angle: &[Option<usize>],
    mut pos: usize,
    min_idx: usize,
) -> Option<usize> {
    if pos <= min_idx {
        return None;
    }
    if angle_close_count(tokens[pos - 1].text.as_str()) > 0 {
        pos = close_to_open_angle[pos - 1].filter(|&open| open >= min_idx)?;
    }
    if pos <= min_idx {
        return None;
    }
    let name = &tokens[pos - 1];
    let valid_ident = name.kind == CSharpKind::Ident
        && !name.is_any_contextual_kw(&["var", "await", "yield", "async"]);
    valid_ident.then_some(pos - 1)
}

pub(crate) fn walk_back_ref_readonly(
    tokens: &[CSharpToken],
    mut pos: usize,
    min_idx: usize,
) -> usize {
    if pos > min_idx && tokens[pos - 1].is_kw("readonly") {
        pos -= 1;
    }
    if pos > min_idx && tokens[pos - 1].is_kw("ref") {
        pos -= 1;
    }
    pos
}

pub(crate) fn walk_back_lambda_modifiers(
    tokens: &[CSharpToken],
    pos: usize,
    min_idx: usize,
) -> usize {
    walk_back_lambda_modifiers_with_async(tokens, pos, min_idx, true)
}

fn walk_back_lambda_modifiers_with_async(
    tokens: &[CSharpToken],
    mut pos: usize,
    min_idx: usize,
    allow_async: bool,
) -> usize {
    while pos > min_idx {
        let prev = &tokens[pos - 1];
        let is_mod = prev.is_kw("static") || (allow_async && prev.is_contextual_kw("async"));
        let preceded_by_dot =
            pos >= 2 && matches!(tokens[pos - 2].text.as_str(), "." | "?." | "::");
        if is_mod && !preceded_by_dot {
            pos -= 1;
        } else {
            break;
        }
    }
    pos
}

fn walk_back_attr_lists_raw(
    tokens: &[CSharpToken],
    matching_delim: &[Option<usize>],
    mut pos: usize,
    min_idx: usize,
) -> usize {
    while pos > min_idx && tokens[pos - 1].text == "]" {
        let Some(open) = matching_delim[pos - 1] else {
            break;
        };
        if open < min_idx {
            break;
        }
        pos = open;
    }
    pos
}

pub(crate) fn is_lambda_start_boundary(tokens: &[CSharpToken], pos: usize, min_idx: usize) -> bool {
    if pos <= min_idx {
        return true;
    }
    let prev = &tokens[pos - 1];
    matches!(
        prev.text.as_str(),
        "=" | "+=" | "-=" | "??=" | "=>" | "(" | "[" | "?[" | "{" | "," | ":" | "?" | "??" | ";"
    ) || prev.is_any_kw(&["return", "throw", "in", "out", "ref"])
        || prev.is_any_contextual_kw(&["await", "yield"])
}

pub(crate) fn find_matching_open_angle(
    tokens: &[CSharpToken],
    min_idx: usize,
    close_angle: usize,
) -> Option<usize> {
    let mut depth = 0usize;
    for idx in (min_idx..=close_angle).rev() {
        let tok = &tokens[idx];
        let text = tok.text.as_str();
        let closes = angle_close_count(text);
        if closes > 0 {
            depth += closes;
        } else if text == "<" {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx);
            }
        } else if !is_allowed_inside_angle_list(tok) {
            return None;
        }
    }
    None
}

fn is_allowed_inside_angle_list(tok: &CSharpToken) -> bool {
    is_type_arg_token(tok)
        || (tok.kind == CSharpKind::Punct
            && matches!(tok.text.as_str(), "?" | "(" | ")" | "[" | "?[" | "]"))
}

fn is_preceded_by_is_pattern(tokens: &[CSharpToken], type_idx: usize) -> bool {
    type_idx > 0
        && (tokens[type_idx - 1].is_kw("is")
            || tokens[type_idx - 1].is_any_contextual_kw(&["not", "and", "or"]))
}

fn is_non_ternary_follower(next: Option<&CSharpToken>) -> bool {
    let Some(tok) = next else {
        return true;
    };
    if tok.is_any_kw(&["as", "is", "in", "out"]) {
        return true;
    }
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
            | "/"
            | "%"
            | "|"
            | "?"
            | "?."
            | "?["
    )
}
