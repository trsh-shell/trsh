use std::cell::Cell;
use std::ops::Range;

use trsh_lexer::{Token, TokenKind};

use crate::token_set::TokenSet;
use crate::{Event, Expected, Found, NodeKind, Parse, ParseError, ParseErrorKind};

/// Whether trivia separates a token from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spacing {
    Joined,
    Separated,
}

#[derive(Debug, Clone, Copy)]
struct Significant {
    kind: TokenKind,
    /// Index into the full token list.
    raw: usize,
    spacing: Spacing,
}

#[derive(Debug, Clone, Copy)]
enum RawEvent {
    /// A started marker not yet completed.
    Pending,
    Open {
        kind: NodeKind,
        forward_parent: Option<u32>,
    },
    Close,
    Token,
}

/// How deeply statements, expressions, patterns and `$(…)` may nest, so
/// that no input can overflow the stack.
pub(crate) const MAX_DEPTH: u32 = 256;

/// Lookahead without progress more often than this means a grammar bug.
/// Each level unwound from the deepest nesting looks ahead a few times.
const STUCK_LIMIT: u32 = 64 * MAX_DEPTH;

/// The result of parsing inside [`Parser::nested`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Nested<T> {
    Parsed(T),
    /// Nothing was parsed; the error is reported.
    TooDeep,
}

pub(crate) struct Parser {
    significant: Vec<Significant>,
    /// Byte offset of each raw token, then the end of the source.
    offsets: Vec<u32>,
    pos: usize,
    events: Vec<RawEvent>,
    errors: Vec<ParseError>,
    steps: Cell<u32>,
    gap: Gap,
    depth: u32,
    depth_error: DepthError,
}

/// Whether the current top-level statement has had a depth error, so that
/// one deep construct gives one error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DepthError {
    None,
    Reported,
}

/// Whether an error has been reported since the last consumed token. Only
/// the first thing missing at a spot is reported, so one mistake gives one
/// error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gap {
    Clean,
    Reported,
}

impl Parser {
    pub(crate) fn new(tokens: &[Token]) -> Parser {
        let mut offsets = Vec::with_capacity(tokens.len() + 1);
        let mut offset = 0;
        for token in tokens {
            offsets.push(offset);
            offset += token.len;
        }
        offsets.push(offset);
        let significant = tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| !token.kind.is_trivia())
            .map(|(raw, token)| Significant {
                kind: token.kind,
                raw,
                spacing: spacing_before(tokens, raw),
            })
            .collect();
        Parser {
            significant,
            offsets,
            pos: 0,
            events: Vec::new(),
            errors: Vec::new(),
            steps: Cell::new(0),
            gap: Gap::Clean,
            depth: 0,
            depth_error: DepthError::None,
        }
    }

    pub(crate) fn finish(self) -> Parse {
        let events = self.events.into_iter().map(finish_event).collect();
        Parse {
            events,
            errors: self.errors,
        }
    }

    // Lookahead

    pub(crate) fn nth(&self, n: usize) -> Option<TokenKind> {
        let steps = self.steps.get();
        assert!(
            steps < STUCK_LIMIT,
            "the parser is stuck at token {}",
            self.pos
        );
        self.steps.set(steps + 1);
        self.significant.get(self.pos + n).map(|token| token.kind)
    }

    pub(crate) fn current(&self) -> Option<TokenKind> {
        self.nth(0)
    }

    pub(crate) fn at(&self, kind: TokenKind) -> bool {
        self.current() == Some(kind)
    }

    pub(crate) fn nth_at(&self, n: usize, kind: TokenKind) -> bool {
        self.nth(n) == Some(kind)
    }

    pub(crate) fn at_set(&self, set: TokenSet) -> bool {
        self.current().is_some_and(|kind| set.contains(kind))
    }

    /// At a token of `set` with no trivia before it.
    pub(crate) fn at_joined(&self, set: TokenSet) -> bool {
        self.at_set(set)
            && self
                .significant
                .get(self.pos)
                .is_some_and(|token| token.spacing == Spacing::Joined)
    }

    pub(crate) fn at_eof(&self) -> bool {
        self.current().is_none()
    }

    /// At a `Newline`, a `Dedent` or the end of the file.
    pub(crate) fn at_line_end(&self) -> bool {
        self.current()
            .is_none_or(|kind| kind == TokenKind::Newline || kind == TokenKind::Dedent)
    }

    /// The last consumed token was `kind`.
    pub(crate) fn prev_was(&self, kind: TokenKind) -> bool {
        self.pos
            .checked_sub(1)
            .is_some_and(|prev| self.significant[prev].kind == kind)
    }

    pub(crate) fn position(&self) -> usize {
        self.pos
    }

    // Consuming

    pub(crate) fn bump(&mut self) {
        assert!(!self.at_eof(), "bump at the end of the file");
        self.events.push(RawEvent::Token);
        self.pos += 1;
        self.steps.set(0);
        self.gap = Gap::Clean;
    }

    pub(crate) fn eat(&mut self, kind: TokenKind) -> bool {
        if !self.at(kind) {
            return false;
        }
        self.bump();
        true
    }

    /// Consumes `kind`, or reports it missing without consuming anything.
    pub(crate) fn expect(&mut self, kind: TokenKind, expected: Expected) -> bool {
        if self.eat(kind) {
            return true;
        }
        self.error_missing(expected);
        false
    }

    /// Runs `parse` one level deeper, unless that is past [`MAX_DEPTH`]:
    /// then parses nothing, and reports the error unless the current
    /// top-level statement already has one.
    pub(crate) fn nested<T>(&mut self, parse: impl FnOnce(&mut Parser) -> T) -> Nested<T> {
        if self.depth >= MAX_DEPTH {
            self.report_too_deep();
            return Nested::TooDeep;
        }
        self.depth += 1;
        let parsed = parse(self);
        self.depth -= 1;
        if self.depth == 0 {
            self.depth_error = DepthError::None;
        }
        Nested::Parsed(parsed)
    }

    fn report_too_deep(&mut self) {
        match self.depth_error {
            DepthError::None => {
                let range = self.current_range();
                self.error(range, ParseErrorKind::TooDeeplyNested);
                self.depth_error = DepthError::Reported;
            }
            DepthError::Reported => {}
        }
    }

    pub(crate) fn start(&mut self) -> Marker {
        let index = self.events.len();
        self.events.push(RawEvent::Pending);
        Marker { index }
    }

    // Errors

    pub(crate) fn error(&mut self, range: Range<u32>, kind: ParseErrorKind) {
        self.errors.push(ParseError { range, kind });
        self.gap = Gap::Reported;
    }

    /// Reports `expected` as missing, just after the last consumed token,
    /// unless an error was already reported there.
    pub(crate) fn error_missing(&mut self, expected: Expected) {
        match self.gap {
            Gap::Clean => {
                let range = self.gap_range();
                let found = self.found();
                self.report_expected(range, expected, found);
            }
            Gap::Reported => {}
        }
    }

    /// Consumes a closing `kind`. At the end of a line it is missing because
    /// its opener is unclosed, which the lexer reports, so nothing is
    /// reported here.
    pub(crate) fn expect_closer(&mut self, kind: TokenKind, expected: Expected) {
        if !self.eat(kind) && !self.at_line_end() {
            self.error_missing(expected);
        }
    }

    /// Reports `expected` as missing. Unless the current token ends the line
    /// or is in `stop`, skips to the end of the line in an `Error` node.
    pub(crate) fn recover(&mut self, expected: Expected, stop: TokenSet) {
        if self.at_line_end() || self.at_set(stop) {
            self.error_missing(expected);
            return;
        }
        let found = self.found();
        let range = self.skip_to_line_end();
        self.report_expected(range, expected, found);
    }

    /// Skips the current token and the rest of the line, with its `Newline`,
    /// in an `Error` node. Always consumes a token.
    pub(crate) fn skip_line(&mut self, expected: Expected) {
        let found = self.found();
        let range = self.skip_whole_line();
        self.report_expected(range, expected, found);
    }

    /// Skips the current token, the rest of the line and its `Newline` in an
    /// `Error` node, returning the range skipped before the `Newline`.
    pub(crate) fn skip_whole_line(&mut self) -> Range<u32> {
        let start = self.pos;
        let m = self.start();
        self.bump();
        while !self.at_line_end() {
            self.bump();
        }
        let range = self.range_since(start);
        self.eat(TokenKind::Newline);
        m.complete(self, NodeKind::Error);
        range
    }

    /// Skips an indented block, from its `Indent` to the matching `Dedent`
    /// or the end of the file, in an `Error` node. The caller checks it is at
    /// an `Indent`. Doesn't recurse, so it works past [`MAX_DEPTH`].
    pub(crate) fn skip_block(&mut self) {
        let m = self.start();
        let mut open: u32 = 0;
        while !self.at_eof() {
            if self.at(TokenKind::Indent) {
                open += 1;
            } else if self.at(TokenKind::Dedent) {
                open -= 1;
            }
            self.bump();
            if open == 0 {
                break;
            }
        }
        m.complete(self, NodeKind::Error);
    }

    /// Skips to the end of the line in an `Error` node, returning the range
    /// skipped. The caller checks there is something to skip.
    pub(crate) fn skip_to_line_end(&mut self) -> Range<u32> {
        let start = self.pos;
        let m = self.start();
        while !self.at_line_end() {
            self.bump();
        }
        m.complete(self, NodeKind::Error);
        self.range_since(start)
    }

    /// An invalid token already has a lexer error, so it gets no other.
    fn report_expected(&mut self, range: Range<u32>, expected: Expected, found: Found) {
        if found == Found::Token(TokenKind::Error) {
            self.gap = Gap::Reported;
        } else {
            self.error(range, ParseErrorKind::Expected { expected, found });
        }
    }

    pub(crate) fn found(&self) -> Found {
        self.current().map_or(Found::EndOfFile, Found::Token)
    }

    // Ranges

    pub(crate) fn current_range(&self) -> Range<u32> {
        match self.significant.get(self.pos) {
            Some(token) => self.raw_range(token.raw),
            None => {
                let end = self.source_end();
                end..end
            }
        }
    }

    pub(crate) fn prev_range(&self) -> Range<u32> {
        match self.pos.checked_sub(1) {
            Some(prev) => self.raw_range(self.significant[prev].raw),
            None => 0..0,
        }
    }

    /// From the token at `start` to the last consumed token; zero-width if
    /// nothing was consumed since.
    pub(crate) fn range_since(&self, start: usize) -> Range<u32> {
        if self.pos <= start {
            return self.gap_range();
        }
        let first = self.raw_range(self.significant[start].raw);
        first.start..self.prev_range().end
    }

    fn gap_range(&self) -> Range<u32> {
        let end = self.prev_range().end;
        end..end
    }

    fn raw_range(&self, raw: usize) -> Range<u32> {
        self.offsets[raw]..self.offsets[raw + 1]
    }

    fn source_end(&self) -> u32 {
        *self.offsets.last().expect("offsets always hold the end")
    }
}

fn spacing_before(tokens: &[Token], raw: usize) -> Spacing {
    match raw.checked_sub(1).map(|prev| tokens[prev].kind.is_trivia()) {
        Some(true) => Spacing::Separated,
        Some(false) | None => Spacing::Joined,
    }
}

fn finish_event(event: RawEvent) -> Event {
    match event {
        RawEvent::Pending => panic!("a marker was never completed"),
        RawEvent::Open {
            kind,
            forward_parent,
        } => Event::Open {
            kind,
            forward_parent,
        },
        RawEvent::Close => Event::Close,
        RawEvent::Token => Event::Token,
    }
}

#[must_use = "a marker must be completed"]
pub(crate) struct Marker {
    index: usize,
}

impl Marker {
    pub(crate) fn complete(self, p: &mut Parser, kind: NodeKind) -> CompletedMarker {
        match p.events[self.index] {
            RawEvent::Pending => {
                p.events[self.index] = RawEvent::Open {
                    kind,
                    forward_parent: None,
                }
            }
            RawEvent::Open { .. } | RawEvent::Close | RawEvent::Token => {
                panic!("a marker must point at a pending event")
            }
        }
        p.events.push(RawEvent::Close);
        CompletedMarker {
            index: self.index,
            kind,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CompletedMarker {
    index: usize,
    kind: NodeKind,
}

impl CompletedMarker {
    pub(crate) fn kind(self) -> NodeKind {
        self.kind
    }

    /// Starts a node that will wrap this one.
    pub(crate) fn precede(self, p: &mut Parser) -> Marker {
        let parent = p.start();
        let distance = (parent.index - self.index) as u32;
        match &mut p.events[self.index] {
            RawEvent::Open { forward_parent, .. } => *forward_parent = Some(distance),
            RawEvent::Pending | RawEvent::Close | RawEvent::Token => {
                panic!("a completed marker must point at an Open event")
            }
        }
        parent
    }
}
