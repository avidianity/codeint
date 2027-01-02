use super::{ShellToken, is_case_terminator_op, is_redirection_op};
use crate::dialect::ShellDialect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockRole {
    OpenBrace,
    CloseBrace,
    OpenCase,
    OpenCaseBrace,
    CloseCase,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Expect {
    Command,
    NamelessBody,
    Argument,
    Condition,
    RepeatCount,
    CoprocName,
    LoopHeader,
    FunctionName { has_name: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaseMode {
    Subject,
    WaitingIn,
    PatternStart,
    InPattern,
    InBody,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Brace {
        after: Expect,
    },
    Case {
        mode: CaseMode,
        is_braced: bool,
    },
    Paren {
        holds_commands: bool,
        after: Expect,
        after_empty: Expect,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Previous {
    OpenParen,
    CloseBrace,
    EqualsSign,
    PatternOperator,
    Time,
    CoprocName,
    Other,
}

pub(super) struct Grammar {
    dialect: ShellDialect,
    expect: Expect,
    groups: Vec<Group>,
    open_cases: usize,
    previous: Previous,
    after_redirection: Option<Expect>,
}

impl Grammar {
    pub(super) fn new(dialect: ShellDialect) -> Self {
        Self {
            dialect,
            expect: Expect::Command,
            groups: Vec::new(),
            open_cases: 0,
            previous: Previous::Other,
            after_redirection: None,
        }
    }

    pub(super) fn in_case_pattern(&self) -> bool {
        matches!(
            self.case_mode(),
            Some(CaseMode::PatternStart | CaseMode::InPattern)
        )
    }

    pub(super) fn at_pattern_start(&self) -> bool {
        self.case_mode() == Some(CaseMode::PatternStart)
    }

    pub(super) fn pattern_group_can_start(&self) -> bool {
        self.in_case_pattern() || self.previous == Previous::PatternOperator
    }

    pub(super) fn pattern_group_can_continue_word(&self, has_empty_parens: bool) -> bool {
        self.in_case_pattern()
            || (!has_empty_parens
                && (self.pattern_group_can_start()
                    || (self.dialect == ShellDialect::Zsh
                        && matches!(self.expect, Expect::Argument | Expect::Condition))))
    }

    pub(super) fn next_word_starts_command(&self) -> bool {
        self.at_command()
            && self.previous != Previous::CoprocName
            && self.after_redirection.is_none()
            && !self.reads_case_header()
            && !self.in_plain_parens()
    }

    pub(super) fn arithmetic_can_start(&self) -> bool {
        !self.in_case_pattern() && (self.at_command() || self.expect == Expect::LoopHeader)
    }

    pub(super) fn comment_can_start(&self) -> bool {
        self.previous != Previous::OpenParen || self.at_command()
    }

    pub(super) fn opening_brace_is_a_word(&self) -> bool {
        self.dialect == ShellDialect::Zsh
            && self.after_redirection.is_none()
            && match self.case_mode() {
                Some(CaseMode::WaitingIn) => true,
                Some(mode) if mode != CaseMode::InBody => false,
                _ => self.at_command() || self.expect == Expect::LoopHeader,
            }
    }

    pub(super) fn closing_brace_ends_word(&self) -> bool {
        self.dialect == ShellDialect::Zsh
            && !self.reads_case_header()
            && !self.in_plain_parens()
            && self.expect != Expect::Condition
    }

    pub(super) fn record_newline(&mut self) {
        self.previous = Previous::Other;
        self.after_redirection = None;
        if self.expect == Expect::Condition {
            return;
        }
        while matches!(
            self.groups.last(),
            Some(Group::Paren {
                holds_commands: false,
                after: Expect::Argument,
                ..
            })
        ) {
            self.groups.pop();
        }
        self.end_command();
    }

    pub(super) fn record_arithmetic(&mut self) {
        self.previous = Previous::Other;
        self.expect = Expect::Command;
    }

    pub(super) fn record_process_substitution(&mut self) {
        self.previous = Previous::Other;
        if self.finish_redirection() || self.pass_case_subject() || self.in_plain_parens() {
            return;
        }
        if self.expect != Expect::Condition {
            self.expect = Expect::Argument;
        }
    }

    pub(super) fn record_word(&mut self, token: &ShellToken) -> Option<BlockRole> {
        let previous = std::mem::replace(&mut self.previous, Previous::Other);
        if self.finish_redirection() {
            return None;
        }
        let word = if token.has_quotes { "" } else { &token.text };
        if word == "=" {
            self.previous = Previous::EqualsSign;
        }
        if self.reads_case_header() {
            return self.record_case_header_word(word);
        }
        if self.in_plain_parens() {
            return None;
        }
        self.record_expected_word(word, previous)
    }

    fn record_expected_word(&mut self, word: &str, previous: Previous) -> Option<BlockRole> {
        match self.expect {
            Expect::Argument => return self.record_argument(word),
            Expect::LoopHeader => return self.record_loop_header_word(word),
            Expect::FunctionName { .. } => return self.record_function_name(word),
            Expect::Command | Expect::NamelessBody | Expect::CoprocName => {
                return self.record_command_word(word, previous);
            }
            Expect::Condition => self.record_condition_word(word),
            Expect::RepeatCount => self.expect = Expect::Command,
        }
        None
    }

    fn record_condition_word(&mut self, word: &str) {
        match word {
            "]]" => self.expect = Expect::Command,
            "=" | "==" | "!=" if self.dialect == ShellDialect::Zsh => {
                self.previous = Previous::PatternOperator;
            }
            _ => {}
        }
    }

    pub(super) fn record_operator(&mut self, op: &str) {
        let previous = std::mem::replace(&mut self.previous, Previous::Other);
        if is_case_terminator_op(op) {
            self.end_case_branch();
        } else if self.in_case_pattern() {
            self.record_pattern_operator(op);
        } else if self.expect == Expect::Condition {
            if op == "(" {
                self.previous = Previous::OpenParen;
            }
        } else {
            self.record_command_operator(op, previous);
        }
    }

    fn record_command_operator(&mut self, op: &str, previous: Previous) {
        match op {
            "(" => self.open_paren(previous),
            ")" => self.close_paren(previous),
            _ if self.in_plain_parens() => {}
            _ if is_redirection_op(op) => {
                self.after_redirection = Some(match self.dialect {
                    ShellDialect::Zsh => self.expect,
                    ShellDialect::Bash | ShellDialect::PosixSh => Expect::Argument,
                });
            }
            _ => self.end_command(),
        }
    }

    fn at_command(&self) -> bool {
        matches!(
            self.expect,
            Expect::Command | Expect::NamelessBody | Expect::CoprocName
        )
    }

    fn case_mode(&self) -> Option<CaseMode> {
        match self.groups.last() {
            Some(&Group::Case { mode, .. }) => Some(mode),
            _ => None,
        }
    }

    fn set_case_mode(&mut self, next: CaseMode) {
        if let Some(Group::Case { mode, .. }) = self.groups.last_mut() {
            *mode = next;
        }
    }

    fn reads_case_header(&self) -> bool {
        self.case_mode()
            .is_some_and(|mode| mode != CaseMode::InBody)
    }

    fn in_plain_parens(&self) -> bool {
        matches!(
            self.groups.last(),
            Some(Group::Paren {
                holds_commands: false,
                ..
            })
        )
    }

    fn finish_redirection(&mut self) -> bool {
        let Some(expect) = self.after_redirection.take() else {
            return false;
        };
        self.expect = expect;
        true
    }

    fn pass_case_subject(&mut self) -> bool {
        let is_subject = self.case_mode() == Some(CaseMode::Subject);
        if is_subject {
            self.set_case_mode(CaseMode::WaitingIn);
        }
        is_subject
    }

    fn end_command(&mut self) {
        self.expect = match self.expect {
            Expect::NamelessBody | Expect::FunctionName { has_name: false } => Expect::NamelessBody,
            _ if self.in_plain_parens() => Expect::Argument,
            _ => Expect::Command,
        };
    }

    fn record_case_header_word(&mut self, word: &str) -> Option<BlockRole> {
        if self.pass_case_subject() {
            return None;
        }
        match self.case_mode() {
            Some(CaseMode::WaitingIn) => self.record_case_opener(word),
            Some(CaseMode::PatternStart) => self.record_first_pattern_word(word),
            _ => None,
        }
    }

    fn record_case_opener(&mut self, word: &str) -> Option<BlockRole> {
        if word == "in" {
            self.set_case_mode(CaseMode::PatternStart);
            return None;
        }
        if word != "{" || self.dialect != ShellDialect::Zsh {
            return None;
        }
        self.groups.pop();
        self.groups.push(Group::Case {
            mode: CaseMode::PatternStart,
            is_braced: true,
        });
        Some(BlockRole::OpenCaseBrace)
    }

    fn record_first_pattern_word(&mut self, word: &str) -> Option<BlockRole> {
        if word == "esac" || (word == "}" && self.in_braced_case()) {
            return self.close_case();
        }
        self.set_case_mode(CaseMode::InPattern);
        None
    }

    fn in_braced_case(&self) -> bool {
        matches!(
            self.groups.last(),
            Some(Group::Case {
                is_braced: true,
                ..
            })
        )
    }

    fn record_argument(&mut self, word: &str) -> Option<BlockRole> {
        if word == "}" && self.dialect == ShellDialect::Zsh {
            return self.close_brace();
        }
        None
    }

    fn record_loop_header_word(&mut self, word: &str) -> Option<BlockRole> {
        match word {
            "do" => self.expect = Expect::Command,
            "in" => self.expect = Expect::Argument,
            "{" => return self.open_brace(),
            _ => return self.record_argument(word),
        }
        None
    }

    fn record_function_name(&mut self, word: &str) -> Option<BlockRole> {
        if word == "{" {
            if self.expect == (Expect::FunctionName { has_name: false }) {
                self.expect = Expect::NamelessBody;
            }
            return self.open_brace();
        }
        if word == "}" {
            return self.record_argument(word);
        }
        self.expect = match self.dialect {
            ShellDialect::Zsh => Expect::FunctionName { has_name: true },
            ShellDialect::Bash | ShellDialect::PosixSh => Expect::Command,
        };
        None
    }

    fn record_command_word(&mut self, word: &str, previous: Previous) -> Option<BlockRole> {
        match word {
            "{" => self.open_brace(),
            "}" => self.close_brace(),
            "case" => Some(self.open_case()),
            "esac" => self.close_case(),
            _ => {
                if word == "time" {
                    self.previous = Previous::Time;
                }
                self.expect = self.expect_after_command_word(word, previous);
                None
            }
        }
    }

    fn expect_after_command_word(&mut self, word: &str, previous: Previous) -> Expect {
        let after_dialect_word = match self.dialect {
            ShellDialect::Zsh => expect_after_zsh_word(word, previous),
            ShellDialect::Bash => expect_after_bash_word(word, previous),
            ShellDialect::PosixSh => expect_after_posix_word(word, previous),
        };
        if let Some(expect) = after_dialect_word.or_else(|| expect_after_reserved_word(word)) {
            return expect;
        }
        if self.expect == Expect::CoprocName {
            self.previous = Previous::CoprocName;
            return Expect::Command;
        }
        Expect::Argument
    }

    fn open_brace(&mut self) -> Option<BlockRole> {
        self.groups.push(Group::Brace {
            after: self.after_body(),
        });
        self.expect = Expect::Command;
        Some(BlockRole::OpenBrace)
    }

    fn after_body(&self) -> Expect {
        if self.expect == Expect::NamelessBody {
            Expect::Argument
        } else {
            Expect::Command
        }
    }

    fn close_brace(&mut self) -> Option<BlockRole> {
        self.drop_open_parens();
        match self.groups.last().copied() {
            Some(Group::Brace { after }) => {
                self.groups.pop();
                self.expect = after;
                self.previous = Previous::CloseBrace;
                Some(BlockRole::CloseBrace)
            }
            Some(Group::Case {
                is_braced: true, ..
            }) => self.close_case(),
            _ => {
                self.expect = Expect::Argument;
                None
            }
        }
    }

    fn drop_open_parens(&mut self) {
        while matches!(self.groups.last(), Some(Group::Paren { .. })) {
            self.groups.pop();
        }
    }

    fn open_case(&mut self) -> BlockRole {
        self.groups.push(Group::Case {
            mode: CaseMode::Subject,
            is_braced: false,
        });
        self.open_cases += 1;
        self.expect = Expect::Argument;
        BlockRole::OpenCase
    }

    fn close_case(&mut self) -> Option<BlockRole> {
        self.expect = Expect::Command;
        if !self.return_to_open_case() {
            return None;
        }
        self.groups.pop();
        self.open_cases -= 1;
        Some(BlockRole::CloseCase)
    }

    fn return_to_open_case(&mut self) -> bool {
        if self.open_cases == 0 {
            return false;
        }
        while !matches!(self.groups.last(), None | Some(Group::Case { .. })) {
            self.groups.pop();
        }
        true
    }

    fn end_case_branch(&mut self) {
        self.expect = Expect::Command;
        if self.return_to_open_case() {
            self.set_case_mode(CaseMode::PatternStart);
        }
    }

    fn record_pattern_operator(&mut self, op: &str) {
        if matches!(op, ")" | "&") {
            self.set_case_mode(CaseMode::InBody);
            self.expect = Expect::Command;
        } else {
            self.set_case_mode(CaseMode::InPattern);
        }
    }

    fn open_paren(&mut self, previous: Previous) {
        self.previous = Previous::OpenParen;
        let is_process_substitution = previous == Previous::EqualsSign;
        let (holds_commands, after, after_empty) = match self.expect {
            _ if self.in_plain_parens() => (false, Expect::Argument, Expect::Argument),
            Expect::Command | Expect::NamelessBody | Expect::CoprocName => {
                let after_empty = match self.dialect {
                    ShellDialect::Zsh => Expect::NamelessBody,
                    ShellDialect::Bash | ShellDialect::PosixSh => Expect::Command,
                };
                (true, self.after_body(), after_empty)
            }
            Expect::FunctionName { has_name: false } => {
                (true, Expect::Argument, Expect::NamelessBody)
            }
            Expect::FunctionName { has_name: true } => (true, Expect::Command, Expect::Command),
            Expect::LoopHeader => (false, Expect::Command, Expect::Command),
            Expect::Argument | Expect::RepeatCount | Expect::Condition => {
                (is_process_substitution, Expect::Argument, Expect::Command)
            }
        };
        self.groups.push(Group::Paren {
            holds_commands,
            after,
            after_empty,
        });
        self.expect = if holds_commands {
            Expect::Command
        } else {
            Expect::Argument
        };
    }

    fn close_paren(&mut self, previous: Previous) {
        let Some(&Group::Paren {
            after, after_empty, ..
        }) = self.groups.last()
        else {
            self.expect = Expect::Command;
            return;
        };
        self.groups.pop();
        self.expect = if previous == Previous::OpenParen {
            after_empty
        } else {
            after
        };
    }
}

fn expect_after_zsh_word(word: &str, previous: Previous) -> Option<Expect> {
    match word {
        "foreach" => Some(Expect::LoopHeader),
        "repeat" => Some(Expect::RepeatCount),
        "coproc" => Some(Expect::Command),
        "always" if previous == Previous::CloseBrace => Some(Expect::Command),
        _ => None,
    }
}

fn expect_after_bash_word(word: &str, previous: Previous) -> Option<Expect> {
    match word {
        "coproc" => Some(Expect::CoprocName),
        _ => expect_after_posix_word(word, previous),
    }
}

fn expect_after_posix_word(word: &str, previous: Previous) -> Option<Expect> {
    (word == "-p" && previous == Previous::Time).then_some(Expect::Command)
}

fn expect_after_reserved_word(word: &str) -> Option<Expect> {
    match word {
        "[[" => Some(Expect::Condition),
        "for" | "select" => Some(Expect::LoopHeader),
        "function" => Some(Expect::FunctionName { has_name: false }),
        "if" | "then" | "elif" | "else" | "fi" | "while" | "until" | "do" | "done" | "!"
        | "time" => Some(Expect::Command),
        _ => None,
    }
}
