use std::ops::Range;

use trsh_lexer::{MAX_NESTING, Token, TokenKind};

use crate::token_set::TokenSet;
use crate::{Event, Expected, Found, NodeKind, Parse, ParseError, ParseErrorKind, event};

#[derive(Debug, Clone, Copy)]
struct Significant {
    kind: TokenKind,
    /// Index into the full token list.
    raw: usize,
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

/// A construct the parser is inside of, that the lexer counts toward its nesting budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nest {
    Block,
    /// A bracket, `$(` or `${`, closed by this token.
    Bracket(TokenKind),
}

const OPENERS: TokenSet = TokenSet::new(&[
    TokenKind::LParen,
    TokenKind::LBracket,
    TokenKind::LBrace,
    TokenKind::DollarParen,
    TokenKind::DollarBrace,
]);

/// Closers of brackets. A closer token only appears where it closes the innermost open
/// bracket: one that closes nothing is an `Error` token, and the lexer cuts any bracket an
/// outer closer closes through.
pub(crate) const CLOSERS: TokenSet =
    TokenSet::new(&[TokenKind::RParen, TokenKind::RBracket, TokenKind::RBrace]);

pub(crate) struct Parser {
    significant: Vec<Significant>,
    /// Byte offset of each raw token, then the end of the source.
    offsets: Vec<u32>,
    pos: usize,
    events: Vec<RawEvent>,
    errors: Vec<ParseError>,
    gap: Gap,
    /// Open blocks and brackets, innermost last.
    nesting: Vec<Nest>,
    /// Open `if` expressions, which nest without brackets: see [`Parser::in_if_expr`].
    if_exprs: usize,
    /// The last header reported without a block: see [`Parser::split_header_block`].
    split_header: Option<SplitHeader>,
}

/// A header reported without a block, whose block may come one line late.
#[derive(Debug, Clone, Copy)]
struct SplitHeader {
    /// The position of the first statement after the header.
    next_stmt: usize,
    /// The missing block's error, in `errors`.
    error: ErrorId,
}

/// An error the parser reported, by its index in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ErrorId(usize);

/// Whether an error has been reported since the last consumed token, not counting the
/// `Newline` that ends a line or a zero-width `WordEnd`. Only the first thing missing at a spot is reported, and a
/// block under a line that ended in an error is taken as part of that error, so one mistake
/// gives one error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gap {
    Clean,
    /// The last error in the list was reported here.
    Reported,
    /// The lexer reported the invalid token here.
    Lexer,
    /// Right after a `Cut`: the lexer reported the bracket or string it cut, so anything
    /// missing here is part of that error. Tokens skipped here are still reported.
    Cut,
}

/// Whether an `if` expression fit in the nesting budget.
pub(crate) enum IfNesting<T> {
    Parsed(T),
    TooDeep,
}

impl Parser {
    pub(crate) fn new(tokens: &[Token]) -> Parser {
        let mut offsets = Vec::with_capacity(tokens.len() + 1);
        let mut offset: u32 = 0;
        for token in tokens {
            offsets.push(offset);
            offset = offset
                .checked_add(token.len)
                .expect("the lexer keeps the source within u32 offsets");
        }
        offsets.push(offset);
        let significant = tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| !token.kind.is_trivia())
            .map(|(raw, token)| Significant {
                kind: token.kind,
                raw,
            })
            .collect();
        Parser {
            significant,
            offsets,
            pos: 0,
            events: Vec::new(),
            errors: Vec::new(),
            gap: Gap::Clean,
            nesting: Vec::new(),
            if_exprs: 0,
            split_header: None,
        }
    }

    pub(crate) fn finish(self) -> Parse {
        assert_eq!(
            self.pos,
            self.significant.len(),
            "the parser consumes every token"
        );
        assert!(self.nesting.is_empty(), "every block and bracket is left");
        assert_eq!(self.if_exprs, 0, "every if expression is left");
        let events: Vec<Event> = self.events.into_iter().map(finish_event).collect();
        event::check_tree(&events, self.significant.len());
        Parse {
            events,
            errors: self.errors,
        }
    }

    // Lookahead

    pub(crate) fn nth(&self, n: usize) -> Option<TokenKind> {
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

    pub(crate) fn at_eof(&self) -> bool {
        self.current().is_none()
    }

    /// At the `Newline` that ends the logical line. The lexer ends every line with one; the
    /// end of input counts too, so no loop can run past it.
    pub(crate) fn at_line_end(&self) -> bool {
        self.current().is_none_or(|kind| kind == TokenKind::Newline)
    }

    /// At the end of the line, or at a `Cut`, where the lexer closed the innermost open
    /// bracket without its closer and reported it. Inside a bracket the `Cut` always comes
    /// first.
    pub(crate) fn at_cut(&self) -> bool {
        debug_assert!(
            self.innermost_closer().is_none() || !self.at_line_end(),
            "the lexer cuts every bracket before the end of its line"
        );
        self.at(TokenKind::Cut) || self.at_line_end()
    }

    fn innermost_closer(&self) -> Option<TokenKind> {
        match self.nesting.last() {
            Some(Nest::Bracket(closer)) => Some(*closer),
            Some(Nest::Block) | None => None,
        }
    }

    pub(crate) fn position(&self) -> usize {
        self.pos
    }

    // Consuming

    pub(crate) fn bump(&mut self) {
        let kind = self.current().expect("bump at the end of the input");
        self.events.push(RawEvent::Token);
        self.pos += 1;
        if kind == TokenKind::Cut {
            self.gap = Gap::Cut;
        } else if kind != TokenKind::Newline && kind != TokenKind::WordEnd {
            self.gap = Gap::Clean;
        }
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

    pub(crate) fn start(&mut self) -> Marker {
        let index = self.events.len();
        self.events.push(RawEvent::Pending);
        Marker { index }
    }

    // Nesting

    /// Parses a block, from its `Indent`, one level deeper.
    pub(crate) fn in_block<T>(&mut self, parse: impl FnOnce(&mut Parser) -> T) -> T {
        debug_assert!(self.at(TokenKind::Indent), "a block starts at an Indent");
        self.nested(Nest::Block, parse)
    }

    /// Parses a bracketed construct closed by `closer`, from its opener, one level deeper.
    pub(crate) fn in_bracket<T>(
        &mut self,
        closer: TokenKind,
        parse: impl FnOnce(&mut Parser) -> T,
    ) -> T {
        debug_assert!(CLOSERS.contains(closer), "{closer:?} closes a bracket");
        self.nested(Nest::Bracket(closer), parse)
    }

    /// The lexer keeps blocks and brackets within [`MAX_NESTING`], and the grammar recurses a
    /// bounded number of times per level, so these need no limit of their own.
    fn nested<T>(&mut self, nest: Nest, parse: impl FnOnce(&mut Parser) -> T) -> T {
        self.nesting.push(nest);
        debug_assert!(
            self.nesting.len() <= MAX_NESTING,
            "the lexer keeps blocks and brackets within the nesting budget"
        );
        let parsed = parse(self);
        assert_eq!(self.nesting.pop(), Some(nest), "nesting is balanced");
        parsed
    }

    /// Parses an `if` expression one level deeper. `if` expressions nest without brackets, so
    /// the lexer's budget doesn't bound them: past [`MAX_NESTING`] of them, nothing is parsed.
    pub(crate) fn in_if_expr<T>(&mut self, parse: impl FnOnce(&mut Parser) -> T) -> IfNesting<T> {
        if self.if_exprs >= MAX_NESTING {
            return IfNesting::TooDeep;
        }
        self.if_exprs += 1;
        let parsed = parse(self);
        self.if_exprs -= 1;
        IfNesting::Parsed(parsed)
    }

    // Errors

    pub(crate) fn error(&mut self, range: Range<u32>, kind: ParseErrorKind) -> ErrorId {
        debug_assert!(range.start <= range.end, "error ranges are ordered");
        self.errors.push(ParseError { range, kind });
        self.gap = Gap::Reported;
        ErrorId(self.errors.len() - 1)
    }

    /// Whether an error was reported since the last consumed token, not counting a line's
    /// `Newline` or a `WordEnd`.
    pub(crate) fn after_error(&self) -> bool {
        match self.gap {
            Gap::Clean => false,
            Gap::Reported | Gap::Lexer | Gap::Cut => true,
        }
    }

    /// Reports `expected` as missing, just after the last consumed token, unless an error was
    /// reported there or the lexer cut a bracket or string here.
    pub(crate) fn error_missing(&mut self, expected: Expected) -> Option<ErrorId> {
        if self.after_error() || self.at(TokenKind::Cut) {
            return None;
        }
        let range = self.gap_range();
        let found = self.found();
        self.report_expected(range, expected, found)
    }

    /// Reports a header's block missing, after its line. A header split from its block by a
    /// line break, as when `cmd prod --dry` becomes `cmd prod`, a line break and `--dry`, has
    /// its block under the next line: [`Parser::split_header_block`] takes that block as part
    /// of this error.
    pub(crate) fn error_missing_block(&mut self) {
        self.split_header = self.error_missing(Expected::Block).map(|error| {
            let mut next_stmt = self.pos;
            while self.significant.get(next_stmt).map(|token| token.kind) == Some(TokenKind::Dedent)
            {
                next_stmt += 1;
            }
            SplitHeader { next_stmt, error }
        });
    }

    /// If the statement that started at `start` is the line right after a header reported
    /// without a block, and an indented block follows it, the block is the header's, split
    /// from it: returns the header's error, to take the block as part of.
    pub(crate) fn split_header_block(&self, start: usize) -> Option<ErrorId> {
        let split = self.split_header?;
        (split.next_stmt == start && self.at(TokenKind::Indent)).then_some(split.error)
    }

    /// Extends `error` over everything consumed since, which was skipped because of it.
    pub(crate) fn extend_error(&mut self, error: ErrorId) {
        let end = self.prev_range().end;
        let ErrorId(index) = error;
        let error = &mut self.errors[index];
        error.range.end = error.range.end.max(end);
    }

    /// Reports `expected` as missing. Unless the current token is in `stop`, a closer or
    /// [`at_cut`], also skips up to one of those in an `Error` node. Like [`error_missing`], reports
    /// nothing if an error was already reported here.
    ///
    /// [`at_cut`]: Parser::at_cut
    pub(crate) fn recover(&mut self, expected: Expected, stop: TokenSet) {
        if self.at_set(stop) || self.at_set(CLOSERS) || self.at_cut() {
            self.error_missing(expected);
            return;
        }
        let gap = self.gap;
        let found = self.found();
        let range = self.skip_until(stop);
        match gap {
            Gap::Clean | Gap::Cut => {
                self.report_expected(range, expected, found);
            }
            Gap::Reported => self.extend_last_error(range),
            Gap::Lexer => self.gap = Gap::Lexer,
        }
    }

    /// Extends the error reported at this spot over `skipped`, the tokens skipped because of
    /// it.
    fn extend_last_error(&mut self, skipped: Range<u32>) {
        let error = self.errors.last_mut().expect("an error was reported here");
        error.range.end = error.range.end.max(skipped.end);
        self.gap = Gap::Reported;
    }

    /// Consumes `closer`, the innermost bracket's, or the `Cut` where the lexer cut the
    /// bracket and reported it. Anything else before it is reported and skipped.
    pub(crate) fn close(&mut self, closer: TokenKind, expected: Expected) {
        debug_assert_eq!(
            self.innermost_closer(),
            Some(closer),
            "a bracket closes with its own closer"
        );
        if !self.at(closer) && !self.at_cut() {
            self.recover(expected, TokenSet::new(&[closer]));
        }
        assert!(
            self.eat(closer) || self.eat(TokenKind::Cut),
            "the lexer closes or cuts every bracket"
        );
    }

    /// Skips the current token and the rest of the line, with its `Newline`, in an `Error`
    /// node, reporting `expected` unless the lexer reported the token.
    pub(crate) fn skip_line(&mut self, expected: Expected) -> CompletedMarker {
        let found = self.found();
        let start = self.pos;
        let m = self.start();
        self.bump();
        self.skip_rest_of_line();
        let range = self.range_since(start);
        self.eat(TokenKind::Newline);
        let error = m.complete(self, NodeKind::Error);
        self.report_expected(range, expected, found);
        error
    }

    /// Skips the rest of the line in an `Error` node, reporting `expected` unless the lexer
    /// reported what's there. At the end of the line, reports `expected` as missing.
    pub(crate) fn skip_to_line_end(&mut self, expected: Expected) {
        if self.at_line_end() {
            self.error_missing(expected);
            return;
        }
        let found = self.found();
        let range = self.skip_rest_of_line_in_error();
        self.report_expected(range, expected, found);
    }

    /// Skips the rest of the line in an `Error` node, returning its range. The caller checks
    /// there is something to skip.
    pub(crate) fn skip_rest_of_line_in_error(&mut self) -> Range<u32> {
        let start = self.pos;
        let m = self.start();
        self.skip_rest_of_line();
        m.complete(self, NodeKind::Error);
        assert!(
            self.pos > start,
            "skip_rest_of_line_in_error skips something"
        );
        self.range_since(start)
    }

    /// Consumes tokens up to the end of the line. Only the end of the line stops this, so it
    /// needn't track brackets.
    pub(crate) fn skip_rest_of_line(&mut self) {
        let mut progress = Progress::default();
        while !self.at_line_end() {
            progress.advanced(self);
            self.bump();
        }
    }

    /// Consumes an indented block, from its `Indent` to the matching `Dedent`, without parsing
    /// it. Doesn't recurse.
    pub(crate) fn bump_block(&mut self) {
        assert!(self.at(TokenKind::Indent), "a block starts at an Indent");
        let mut open: usize = 0;
        let mut progress = Progress::default();
        loop {
            progress.advanced(self);
            if self.at(TokenKind::Indent) {
                open += 1;
            } else if self.at(TokenKind::Dedent) {
                open = open.checked_sub(1).expect("a Dedent closes an Indent");
            }
            self.bump();
            if open == 0 {
                break;
            }
        }
    }

    /// Skips tokens in an `Error` node until one in `stop` or [`at_cut`], stepping over whole
    /// brackets and strings. Returns the range skipped. The caller checks there is something
    /// to skip.
    ///
    /// [`at_cut`]: Parser::at_cut
    pub(crate) fn skip_until(&mut self, stop: TokenSet) -> Range<u32> {
        let start = self.pos;
        let m = self.start();
        self.bump_until(stop);
        assert!(self.pos > start, "skip_until skips something");
        m.complete(self, NodeKind::Error);
        self.range_since(start)
    }

    /// Consumes the rest of a construct: tokens up to [`at_cut`], stepping over whole brackets
    /// and strings.
    ///
    /// [`at_cut`]: Parser::at_cut
    pub(crate) fn bump_to_cut(&mut self) {
        self.bump_until(TokenSet::EMPTY);
    }

    /// Consumes tokens until one in `stop` or [`at_cut`], stepping over whole brackets and
    /// strings. A closer that closes nothing skipped closes an enclosing bracket, so it stops
    /// the run too.
    ///
    /// [`at_cut`]: Parser::at_cut
    pub(crate) fn bump_until(&mut self, stop: TokenSet) {
        let mut open = Vec::new();
        let mut progress = Progress::default();
        while !self.at_line_end() {
            progress.advanced(self);
            if open.is_empty() && (self.at_set(stop) || self.at_cut()) {
                break;
            }
            let kind = self.current().expect("not at the end of the input");
            match skip_balanced(&mut open, kind) {
                Run::Continues => self.bump(),
                Run::Ends => break,
            }
        }
    }

    /// An invalid token already has a lexer error, so it gets no other.
    fn report_expected(
        &mut self,
        range: Range<u32>,
        expected: Expected,
        found: Found,
    ) -> Option<ErrorId> {
        if found == Found::Token(TokenKind::Error) {
            self.gap = Gap::Lexer;
            None
        } else {
            Some(self.error(range, ParseErrorKind::Expected { expected, found }))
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

    fn prev_range(&self) -> Range<u32> {
        match self.pos.checked_sub(1) {
            Some(prev) => self.raw_range(self.significant[prev].raw),
            None => 0..0,
        }
    }

    /// From the token at `start` to the last consumed token, or `None` if nothing was consumed
    /// since.
    pub(crate) fn consumed_since(&self, start: usize) -> Option<Range<u32>> {
        if self.pos <= start {
            return None;
        }
        let first = self.raw_range(self.significant[start].raw);
        Some(first.start..self.prev_range().end)
    }

    /// From the token at `start` to the last consumed token; zero-width if nothing was
    /// consumed since.
    pub(crate) fn range_since(&self, start: usize) -> Range<u32> {
        self.consumed_since(start)
            .unwrap_or_else(|| self.gap_range())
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

/// Whether a skipped run goes on through a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    Continues,
    /// At a closer that closes nothing in the run, so it closes an enclosing bracket.
    Ends,
}

/// Tracks the brackets and strings open in a skipped run. A closer or `Cut` closes the
/// innermost one; a closer with none open in the run closes an enclosing bracket.
fn skip_balanced(open: &mut Vec<TokenKind>, kind: TokenKind) -> Run {
    if OPENERS.contains(kind) {
        open.push(kind);
    } else if matches!(kind, TokenKind::DoubleQuote | TokenKind::SingleQuote) {
        if open.last() == Some(&kind) {
            open.pop();
        } else {
            open.push(kind);
        }
    } else if kind == TokenKind::Cut {
        open.pop()
            .expect("a Cut in a run closes what the run opened");
    } else if CLOSERS.contains(kind) {
        let Some(opener) = open.pop() else {
            return Run::Ends;
        };
        assert!(
            closes(kind, opener),
            "the lexer closes only the innermost frame"
        );
    }
    Run::Continues
}

/// Whether `closer` closes `opener`.
fn closes(closer: TokenKind, opener: TokenKind) -> bool {
    (closer == TokenKind::RParen && matches!(opener, TokenKind::LParen | TokenKind::DollarParen))
        || (closer == TokenKind::RBracket && opener == TokenKind::LBracket)
        || (closer == TokenKind::RBrace
            && matches!(opener, TokenKind::LBrace | TokenKind::DollarBrace))
}

/// Checks that a grammar loop makes progress: every iteration consumes a token.
#[derive(Default)]
pub(crate) struct Progress {
    last: Option<usize>,
}

impl Progress {
    /// Call at the start of each iteration.
    pub(crate) fn advanced(&mut self, p: &Parser) {
        debug_assert!(
            self.last.is_none_or(|last| p.pos > last),
            "the parser is stuck at token {}",
            p.pos
        );
        self.last = Some(p.pos);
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
        CompletedMarker { index: self.index }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CompletedMarker {
    index: usize,
}

impl CompletedMarker {
    /// Starts a node that will wrap this one.
    pub(crate) fn precede(self, p: &mut Parser) -> Marker {
        let parent = p.start();
        let distance = (parent.index - self.index) as u32;
        match &mut p.events[self.index] {
            RawEvent::Open { forward_parent, .. } => {
                assert!(forward_parent.is_none(), "a node is wrapped once");
                *forward_parent = Some(distance);
            }
            RawEvent::Pending | RawEvent::Close | RawEvent::Token => {
                panic!("a completed marker must point at an Open event")
            }
        }
        parent
    }
}
