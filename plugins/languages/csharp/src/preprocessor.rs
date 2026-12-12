use std::collections::{BTreeMap, BTreeSet};

const MAX_ENUMERATED_BUILD_SYMBOLS: usize = 12;
const MAX_CONDITION_TOKENS: usize = 1024;

#[derive(Debug, Default)]
pub(crate) struct LocalSymbols {
    defined: BTreeMap<String, bool>,
    conditionally_set: BTreeSet<String>,
}

impl LocalSymbols {
    pub(crate) fn define(&mut self, directive_argument: &str) {
        self.set(directive_argument, true);
    }

    pub(crate) fn undefine(&mut self, directive_argument: &str) {
        self.set(directive_argument, false);
    }

    pub(crate) fn set_inside_condition(&mut self, directive_argument: &str) {
        if let Some(symbol) = symbol_argument(directive_argument) {
            self.defined.remove(symbol);
            self.conditionally_set.insert(symbol.to_owned());
        }
    }

    fn set(&mut self, directive_argument: &str, value: bool) {
        if let Some(symbol) = symbol_argument(directive_argument)
            && !self.conditionally_set.contains(symbol)
        {
            self.defined.insert(symbol.to_owned(), value);
        }
    }

    pub(crate) fn condition_can_be_true(&self, condition: &str) -> bool {
        if condition
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .eq("0".chars())
        {
            return false;
        }
        let Some(expression) = parse_condition(condition) else {
            return true;
        };
        let mut build_symbols = BTreeSet::new();
        expression.collect_symbols(&mut build_symbols);
        build_symbols.retain(|symbol| !self.defined.contains_key(*symbol));
        if build_symbols.len() > MAX_ENUMERATED_BUILD_SYMBOLS {
            return true;
        }
        let build_symbols: Vec<&str> = build_symbols.into_iter().collect();
        (0u32..1 << build_symbols.len()).any(|assignment| {
            expression.evaluate(&|symbol| {
                self.defined.get(symbol).copied().unwrap_or_else(|| {
                    build_symbols
                        .iter()
                        .position(|candidate| *candidate == symbol)
                        .is_some_and(|bit| assignment & (1 << bit) != 0)
                })
            })
        })
    }
}

fn symbol_argument(argument: &str) -> Option<&str> {
    let symbol = argument.trim();
    (is_symbol_start(symbol.chars().next()?)
        && symbol.chars().all(is_symbol_part)
        && !matches!(symbol, "true" | "false"))
    .then_some(symbol)
}

enum Expression<'a> {
    Literal(bool),
    Symbol(&'a str),
    Not(Box<Expression<'a>>),
    And(Box<Expression<'a>>, Box<Expression<'a>>),
    Or(Box<Expression<'a>>, Box<Expression<'a>>),
    Equal(Box<Expression<'a>>, Box<Expression<'a>>),
    NotEqual(Box<Expression<'a>>, Box<Expression<'a>>),
}

impl<'a> Expression<'a> {
    fn collect_symbols(&self, out: &mut BTreeSet<&'a str>) {
        match self {
            Self::Literal(_) => {}
            Self::Symbol(symbol) => {
                out.insert(symbol);
            }
            Self::Not(inner) => inner.collect_symbols(out),
            Self::And(left, right)
            | Self::Or(left, right)
            | Self::Equal(left, right)
            | Self::NotEqual(left, right) => {
                left.collect_symbols(out);
                right.collect_symbols(out);
            }
        }
    }

    fn evaluate(&self, is_defined: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Self::Literal(value) => *value,
            Self::Symbol(symbol) => is_defined(symbol),
            Self::Not(inner) => !inner.evaluate(is_defined),
            Self::And(left, right) => left.evaluate(is_defined) && right.evaluate(is_defined),
            Self::Or(left, right) => left.evaluate(is_defined) || right.evaluate(is_defined),
            Self::Equal(left, right) => left.evaluate(is_defined) == right.evaluate(is_defined),
            Self::NotEqual(left, right) => left.evaluate(is_defined) != right.evaluate(is_defined),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConditionToken<'a> {
    Word(&'a str),
    Not,
    And,
    Or,
    Equal,
    NotEqual,
    Open,
    Close,
}

fn tokenize_condition(condition: &str) -> Option<Vec<ConditionToken<'_>>> {
    let mut tokens = Vec::new();
    let mut rest = condition;
    while let Some(ch) = rest.chars().next() {
        if ch.is_whitespace() {
            rest = &rest[ch.len_utf8()..];
            continue;
        }
        let (token, len) = match rest.as_bytes() {
            [b'&', b'&', ..] => (ConditionToken::And, 2),
            [b'|', b'|', ..] => (ConditionToken::Or, 2),
            [b'=', b'=', ..] => (ConditionToken::Equal, 2),
            [b'!', b'=', ..] => (ConditionToken::NotEqual, 2),
            [b'!', ..] => (ConditionToken::Not, 1),
            [b'(', ..] => (ConditionToken::Open, 1),
            [b')', ..] => (ConditionToken::Close, 1),
            _ if is_symbol_start(ch) => {
                let len = rest
                    .char_indices()
                    .find(|&(_, c)| !is_symbol_part(c))
                    .map_or(rest.len(), |(index, _)| index);
                (ConditionToken::Word(&rest[..len]), len)
            }
            _ => return None,
        };
        if tokens.len() == MAX_CONDITION_TOKENS {
            return None;
        }
        tokens.push(token);
        rest = &rest[len..];
    }
    Some(tokens)
}

fn is_symbol_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

fn is_symbol_part(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric() || (!ch.is_ascii() && !ch.is_whitespace())
}

fn parse_condition(condition: &str) -> Option<Expression<'_>> {
    let tokens = tokenize_condition(condition)?;
    let mut parser = ConditionParser {
        tokens: &tokens,
        pos: 0,
    };
    let expression = parser.parse_or()?;
    (parser.pos == tokens.len()).then_some(expression)
}

struct ConditionParser<'t, 'a> {
    tokens: &'t [ConditionToken<'a>],
    pos: usize,
}

impl<'a> ConditionParser<'_, 'a> {
    fn eat(&mut self, expected: ConditionToken<'_>) -> bool {
        let matched = self.tokens.get(self.pos) == Some(&expected);
        if matched {
            self.pos += 1;
        }
        matched
    }

    fn parse_or(&mut self) -> Option<Expression<'a>> {
        let mut left = self.parse_and()?;
        while self.eat(ConditionToken::Or) {
            left = Expression::Or(Box::new(left), Box::new(self.parse_and()?));
        }
        Some(left)
    }

    fn parse_and(&mut self) -> Option<Expression<'a>> {
        let mut left = self.parse_equality()?;
        while self.eat(ConditionToken::And) {
            left = Expression::And(Box::new(left), Box::new(self.parse_equality()?));
        }
        Some(left)
    }

    fn parse_equality(&mut self) -> Option<Expression<'a>> {
        let mut left = self.parse_unary()?;
        loop {
            if self.eat(ConditionToken::Equal) {
                left = Expression::Equal(Box::new(left), Box::new(self.parse_unary()?));
            } else if self.eat(ConditionToken::NotEqual) {
                left = Expression::NotEqual(Box::new(left), Box::new(self.parse_unary()?));
            } else {
                return Some(left);
            }
        }
    }

    fn parse_unary(&mut self) -> Option<Expression<'a>> {
        if self.eat(ConditionToken::Not) {
            return Some(Expression::Not(Box::new(self.parse_unary()?)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Option<Expression<'a>> {
        if self.eat(ConditionToken::Open) {
            let inner = self.parse_or()?;
            return self.eat(ConditionToken::Close).then_some(inner);
        }
        let ConditionToken::Word(word) = *self.tokens.get(self.pos)? else {
            return None;
        };
        self.pos += 1;
        Some(match word {
            "true" => Expression::Literal(true),
            "false" => Expression::Literal(false),
            symbol => Expression::Symbol(symbol),
        })
    }
}
