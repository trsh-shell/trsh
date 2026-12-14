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
    /// The kind of each raw token, trivia included.
    raw_kinds: Vec<TokenKind>,
    pos: usize,
    events: Vec<RawEvent>,
    errors: Vec<ParseError>,
    /// What reported something at the parser's spot, if anything did.
    mark: Option<Mark>,
    /// Open blocks and brackets, innermost last.
    nesting: Vec<Nest>,
    /// The nodes started and not yet completed, outermost first: the reach of each so far.
    open: Vec<Reach>,
    /// The recursion level the parser is at.
    level: Level,
    /// The most nodes open at once in one level so far.
    #[cfg(test)]
    widest_level: usize,
}

/// How deep the levels in a node go.
#[derive(Debug, Clone, Copy)]
enum Reach {
    /// No node in it is deeper than this level.
    Level(usize),
    /// The budget ran out in it, and the rest of its construct was skipped as part of this
    /// error.
    Exhausted(ErrorId),
}

impl Reach {
    /// The reach of a node holding both: running out of budget outweighs any level, and the
    /// later error, `other`, is kept.
    fn merge(self, other: Reach) -> Reach {
        match (self, other) {
            (Reach::Level(a), Reach::Level(b)) => Reach::Level(a.max(b)),
            (Reach::Exhausted(error), Reach::Level(_))
            | (Reach::Level(_) | Reach::Exhausted(_), Reach::Exhausted(error)) => {
                Reach::Exhausted(error)
            }
        }
    }
}

/// A recursion level: how deep it is, the top level being 1, and how many nodes were open
/// when it was entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Level {
    depth: usize,
    open_before: usize,
}

/// An error the parser reported, by its index in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ErrorId(usize);

/// Something reported at a spot: the end of the last consumed token. A zero-width `WordEnd`
/// or `Cut` doesn't move the spot, and a `Newline` does, so a mark lasts until the parser
/// consumes something past it and never leaks into the next line. Only the first thing
/// missing at a spot is reported. A `Cut` the lexer reported is known from the tokens
/// instead, by [`Parser::after_cut`], so it never takes the place of a mark.
#[derive(Debug, Clone, Copy)]
struct Mark {
    spot: u32,
    by: Marked,
}

/// What reported something at the parser's spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Marked {
    /// The parser, as this error, which tokens skipped here extend.
    Parser(ErrorId),
    /// The lexer, at an invalid token skipped here; tokens skipped here are part of it.
    LexerToken,
}

/// The recursion budget: the most levels the grammar nests, the top level included. A level
/// is entered where the grammar recurses: at each block, command line and expression, so at
/// each operand of an operator, prefix operators and `else if` included. Wrapping a node
/// already parsed, as `a` in `a + b`, takes the wrapper one level past the deepest one in the
/// node, so a left-nested chain counts one level per operator, as a right-nested one does.
/// Deeper code is skipped, with one error.
///
/// Blocks nest only in blocks, which the lexer keeps within [`MAX_NESTING`], so a block never
/// runs out of levels.
pub const MAX_RECURSION: usize = 256;

const _: () = assert!(
    MAX_NESTING < MAX_RECURSION,
    "a block, at most MAX_NESTING deep under the top level, always has a level"
);

/// The most nodes the grammar starts one inside another in one level, as from a command line
/// through its pipeline, command, head, spread, parts, string and `${`, to the next level or
/// to an `Error` skipped before the `}`. The parser asserts it at every node it starts,
/// whatever the depth.
pub const MAX_NODES_PER_LEVEL: usize = 9;

/// The most nodes nested in a tree the parser emits, the root included: at most
/// [`MAX_NODES_PER_LEVEL`] in each of [`MAX_RECURSION`] levels. So every pass over the tree can
/// recurse once per node. The parser checks every tree it emits against it.
///
/// Why it holds, along any path from the root down. A node started in a level is counted
/// there while it is open, so each level holds at most `MAX_NODES_PER_LEVEL` of the path's
/// nodes; that includes a wrapper whose later child, as `b` in `a + b`, is on the path, since
/// it is open while that child is parsed. What the count misses is a run of wrappers whose
/// first child, the node they wrap, is on the path: they sit above that node's nodes without
/// having been open while it was parsed. Each wrapper in the run takes the level past the
/// deepest one in what it wraps, so the run takes levels above every level in the wrapped
/// node. Nothing else on the path uses them: the nodes outside the run were started at levels
/// no deeper than the one the run was made at, which the wrapped node's reach includes, and a
/// run further out takes levels above this one's. So no level on the path holds more than
/// `MAX_NODES_PER_LEVEL` nodes, and none is past the budget.
///
/// The bound is loose. A level holds that many nodes only through a bracket, and the lexer
/// keeps brackets within [`MAX_NESTING`]; the deepest tree fuzzing has found is about 1,000
/// nodes deep.
pub const MAX_TREE_DEPTH: usize = MAX_RECURSION * MAX_NODES_PER_LEVEL;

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
            raw_kinds: tokens.iter().map(|token| token.kind).collect(),
            pos: 0,
            events: Vec::new(),
            errors: Vec::new(),
            mark: None,
            nesting: Vec::new(),
            open: Vec::new(),
            level: Level {
                depth: 1,
                open_before: 0,
            },
            #[cfg(test)]
            widest_level: 0,
        }
    }

    pub(crate) fn finish(self) -> Parse {
        assert_eq!(
            self.pos,
            self.significant.len(),
            "the parser consumes every token"
        );
        assert!(self.nesting.is_empty(), "every block and bracket is left");
        assert!(self.open.is_empty(), "every node is completed");
        assert_eq!(self.level.depth, 1, "every level is left");
        let events: Vec<Event> = self.events.into_iter().map(finish_event).collect();
        event::check_tree(&events, self.significant.len());
        let mut errors = self.errors;
        errors.sort_by_key(|error| error.range.start);
        Parse { events, errors }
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
        assert!(!self.at_eof(), "bump at the end of the input");
        self.events.push(RawEvent::Token);
        self.pos += 1;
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
        assert!(
            self.open.len() - self.level.open_before < MAX_NODES_PER_LEVEL,
            "the grammar nests at most MAX_NODES_PER_LEVEL nodes in one level"
        );
        let index = self.events.len();
        self.events.push(RawEvent::Pending);
        self.open.push(Reach::Level(self.level.depth));
        #[cfg(test)]
        {
            self.widest_level = self
                .widest_level
                .max(self.open.len() - self.level.open_before);
        }
        Marker {
            index,
            slot: self.open.len(),
        }
    }

    // Nesting

    /// Parses a block, from its `Indent`, one level deeper.
    pub(crate) fn in_block<T>(&mut self, parse: impl FnOnce(&mut Parser) -> T) -> T {
        debug_assert!(self.at(TokenKind::Indent), "a block starts at an Indent");
        assert!(
            self.level.depth <= MAX_NESTING,
            "blocks nest only in blocks, which the lexer keeps within MAX_NESTING"
        );
        self.nested(Nest::Block, |p| p.next_level(parse))
    }

    /// Parses a bracketed construct closed by `closer`, from its opener, one bracket deeper.
    pub(crate) fn in_bracket<T>(
        &mut self,
        closer: TokenKind,
        parse: impl FnOnce(&mut Parser) -> T,
    ) -> T {
        debug_assert!(CLOSERS.contains(closer), "{closer:?} closes a bracket");
        self.nested(Nest::Bracket(closer), parse)
    }

    /// The lexer keeps blocks and brackets within [`MAX_NESTING`]. The recursion budget,
    /// [`MAX_RECURSION`], bounds everything else that nests.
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

    /// Parses a construct the grammar recurses into, one level deeper: a command line or an
    /// expression. Past [`MAX_RECURSION`], skips the rest of it instead, with one error.
    pub(crate) fn recurse(&mut self, parse: impl FnOnce(&mut Parser)) {
        if self.level.depth < MAX_RECURSION {
            self.next_level(parse);
        } else {
            self.skip_too_deep();
        }
    }

    fn next_level<T>(&mut self, parse: impl FnOnce(&mut Parser) -> T) -> T {
        assert!(self.level.depth < MAX_RECURSION, "a level is in the budget");
        let next = Level {
            depth: self.level.depth + 1,
            open_before: self.open.len(),
        };
        let outer = std::mem::replace(&mut self.level, next);
        let parsed = parse(self);
        assert_eq!(self.level, next, "levels are left innermost first");
        assert_eq!(
            self.open.len(),
            next.open_before,
            "a level completes its nodes"
        );
        self.level = outer;
        parsed
    }

    /// Skips the rest of a construct past the recursion budget, up to the end of the line or
    /// of the enclosing bracket, in an `Error` node with one error. Everything around it then
    /// ends at the same spot, where nothing more is reported, so a run too deep gives one
    /// error.
    ///
    /// Like [`recover`](Parser::recover), reports nothing new if something was reported here:
    /// the skipped tokens extend a parser error here, and are part of an invalid token's.
    pub(crate) fn skip_too_deep(&mut self) {
        self.skip_too_deep_after(None);
    }

    /// Skips the rest of a construct whose operand, `node`, is too deep to wrap, like
    /// [`skip_too_deep`](Parser::skip_too_deep). If the budget ran out inside `node`, as in
    /// `(- - … a) + b`, the skipped tokens extend that error: the mistake is reported once.
    pub(crate) fn skip_too_deep_to_wrap(&mut self, node: CompletedMarker) {
        let earlier = match node.reach {
            Reach::Exhausted(error) => Some(error),
            Reach::Level(_) => None,
        };
        self.skip_too_deep_after(earlier);
    }

    /// Records, in the innermost open node, that the budget ran out in it, as `error`.
    fn exhausted(&mut self, error: ErrorId) {
        let reach = self.open.last_mut().expect("the root is open");
        *reach = reach.merge(Reach::Exhausted(error));
    }

    fn skip_too_deep_after(&mut self, earlier: Option<ErrorId>) {
        let marked = self.marked().or(earlier.map(Marked::Parser));
        let range = if self.at_set(CLOSERS) || self.at_cut() {
            self.current_range()
        } else {
            let start = self.pos;
            let m = self.start();
            self.bump_to_cut();
            m.complete(self, NodeKind::Error);
            self.range_since(start)
        };
        match marked {
            None => {
                let error = self.error(range, ParseErrorKind::TooDeeplyNested);
                self.exhausted(error);
            }
            Some(Marked::Parser(error)) => {
                self.extend_error(error);
                self.mark_spot(Marked::Parser(error));
                self.exhausted(error);
            }
            Some(Marked::LexerToken) => self.mark_spot(Marked::LexerToken),
        }
    }

    // Errors

    pub(crate) fn error(&mut self, range: Range<u32>, kind: ParseErrorKind) -> ErrorId {
        debug_assert!(range.start <= range.end, "error ranges are ordered");
        self.errors.push(ParseError { range, kind });
        let error = ErrorId(self.errors.len() - 1);
        self.mark_spot(Marked::Parser(error));
        error
    }

    /// The end of the last consumed token.
    fn spot(&self) -> u32 {
        self.prev_range().end
    }

    fn mark_spot(&mut self, by: Marked) {
        let spot = self.spot();
        self.mark = Some(Mark { spot, by });
    }

    /// What reported something at the parser's spot, if anything did.
    pub(crate) fn marked(&self) -> Option<Marked> {
        let spot = self.spot();
        self.mark
            .filter(|mark| mark.spot == spot)
            .map(|mark| mark.by)
    }

    /// Whether the last consumed token, past any `WordEnd`, is a `Cut`: the lexer cut a
    /// bracket or string here, which may have taken what follows into it. Anything missing
    /// here is part of that error; tokens skipped here are still reported.
    pub(crate) fn after_cut(&self) -> bool {
        self.significant[..self.pos]
            .iter()
            .rev()
            .find(|token| token.kind != TokenKind::WordEnd)
            .is_some_and(|token| token.kind == TokenKind::Cut)
    }

    /// Reports `expected` as missing, just after the last consumed token, unless something was
    /// reported there or the lexer cut a bracket or string here.
    pub(crate) fn error_missing(&mut self, expected: Expected) -> Option<ErrorId> {
        if self.marked().is_some() || self.at(TokenKind::Cut) || self.after_cut() {
            return None;
        }
        let range = self.gap_range();
        let found = self.found();
        self.report_expected(range, expected, found)
    }

    /// Reports a header's block missing, after its line. The caller has decided that it is:
    /// an error on the header line doesn't stand for it.
    pub(crate) fn error_missing_block(&mut self) -> ErrorId {
        let range = self.gap_range();
        let found = self.found();
        let kind = ParseErrorKind::Expected {
            expected: Expected::Block,
            found,
        };
        self.error(range, kind)
    }

    /// Replaces `error`, once more is known about it. The new range covers the old one's start;
    /// [`Parser::finish`] puts the errors in source order.
    pub(crate) fn revise_error(&mut self, error: ErrorId, range: Range<u32>, kind: ParseErrorKind) {
        let ErrorId(index) = error;
        assert!(
            range.start <= self.errors[index].range.start,
            "a revised error still covers where it started"
        );
        self.errors[index] = ParseError { range, kind };
    }

    /// Extends `error` over everything consumed since, which was skipped because of it.
    pub(crate) fn extend_error(&mut self, error: ErrorId) {
        let end = self.prev_range().end;
        let ErrorId(index) = error;
        let error = &mut self.errors[index];
        error.range.end = error.range.end.max(end);
    }

    /// Reports `expected` as missing. Unless the current token is in `stop`, a closer or
    /// [`at_cut`], also skips up to one of those in an `Error` node. Like [`error_missing`],
    /// reports nothing new if something was reported here: the skipped tokens extend a parser
    /// error here, and are part of an invalid token's.
    ///
    /// [`at_cut`]: Parser::at_cut
    /// [`error_missing`]: Parser::error_missing
    pub(crate) fn recover(&mut self, expected: Expected, stop: TokenSet) {
        if self.at_set(stop) || self.at_set(CLOSERS) || self.at_cut() {
            self.error_missing(expected);
            return;
        }
        let marked = self.marked();
        let found = self.found();
        let range = self.skip_until(stop);
        match marked {
            None => {
                self.report_expected(range, expected, found);
            }
            Some(Marked::Parser(error)) => {
                self.extend_error(error);
                self.mark_spot(Marked::Parser(error));
            }
            Some(Marked::LexerToken) => self.mark_spot(Marked::LexerToken),
        }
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
            self.mark_spot(Marked::LexerToken);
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

    /// The indentation before the `n`th token ahead, which starts a line, or that token's
    /// range if the line isn't indented.
    pub(crate) fn indentation_before(&self, n: usize) -> Range<u32> {
        let token = self.significant[self.pos + n];
        match token.raw.checked_sub(1) {
            Some(before) if self.raw_kinds[before] == TokenKind::Whitespace => {
                self.raw_range(before)
            }
            Some(_) | None => self.raw_range(token.raw),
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
    /// The node's place in [`Parser::open`] while it is open.
    slot: usize,
}

impl Marker {
    /// Completes the node, which is the innermost open one.
    pub(crate) fn complete(self, p: &mut Parser, kind: NodeKind) -> CompletedMarker {
        assert_eq!(p.open.len(), self.slot, "nodes complete innermost first");
        let reach = p.open.pop().expect("an open node");
        if let Some(parent) = p.open.last_mut() {
            *parent = parent.merge(reach);
        }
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
            reach,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CompletedMarker {
    index: usize,
    kind: NodeKind,
    /// The deepest level of any node in it: the level it was started at, or the level past
    /// the deepest one in the node it wraps, or the deepest level in a node inside it; or that
    /// the budget ran out in it.
    reach: Reach,
}

impl CompletedMarker {
    pub(crate) fn kind(self) -> NodeKind {
        self.kind
    }

    /// Whether this node may be wrapped in one more node: the wrapper takes the level past
    /// the deepest one in it, which must be within [`MAX_RECURSION`].
    pub(crate) fn room_to_wrap(self) -> bool {
        match self.reach {
            Reach::Level(level) => level < MAX_RECURSION,
            Reach::Exhausted(_) => false,
        }
    }

    /// Starts a node that will wrap this one, one level past the deepest one in it. The caller
    /// checks [`room_to_wrap`](CompletedMarker::room_to_wrap).
    pub(crate) fn precede(self, p: &mut Parser) -> Marker {
        assert!(
            self.room_to_wrap(),
            "the grammar keeps wrappers within MAX_RECURSION"
        );
        let Reach::Level(level) = self.reach else {
            unreachable!("a node the budget ran out in has no room to wrap")
        };
        let parent = p.start();
        *p.open.last_mut().expect("the wrapper is open") = Reach::Level(level + 1);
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

/// The per-level count isn't in the tree, so this checks it from inside the parser.
#[cfg(test)]
mod tests {
    use trsh_lexer::{Source, lex};

    use super::{MAX_NODES_PER_LEVEL, Parser};
    use crate::grammar;

    fn widest_level(src: &str) -> usize {
        let lexed = lex(Source::new(src).expect("a valid source"));
        let mut p = Parser::new(&lexed.tokens);
        grammar::source_file(&mut p);
        let widest = p.widest_level;
        p.finish();
        widest
    }

    /// Each input takes a path with the most nodes in one level, so the constant is neither
    /// too small nor larger than the grammar needs.
    #[test]
    fn the_widest_levels_reach_max_nodes_per_level() {
        for src in [
            // A command line, a leading redirect, a spread head, its parts, a string, a `${`
            // and the `Error` its close skips.
            "<...\"==b${x=1+",
            // A command line, an `(expr)` head, the parts left after it, a string, a `${` and
            // the `Error` its close skips. As an argument, without the head's node, it is one
            // fewer.
            "(a)\"${x=1+",
        ] {
            assert_eq!(widest_level(src), MAX_NODES_PER_LEVEL, "{src:?}");
        }
    }
}
