use std::ops::Range;

use index_vec::{Idx, IndexVec};
use trsh_diag::Diagnostics;
use trsh_lexer::{LexErrorId, Lexed, MAX_NESTING, TokenIdx, TokenKind, World};

use crate::token_set::TokenSet;
use crate::{
    ErrorCause, Event, EventIdx, Expected, Found, Node, NodeKind, Parse, ParseError, ParseErrorId,
    ParseErrorIdx, ParseErrorKind, event,
};

index_vec::define_index_type! {
    /// A token's place among the non-trivia tokens, which the parser consumes.
    pub(crate) struct SignificantIdx = u32;
    MAX_INDEX = u32::MAX as usize;
}

#[derive(Debug, Clone, Copy)]
struct Significant {
    kind: TokenKind,
    /// The token in the full token list.
    raw: TokenIdx,
    /// The lexer error the token stands for, if it is an `Error`, `Cut` or `CutBlock`.
    reported: Option<LexErrorId>,
}

#[derive(Debug, Clone, Copy)]
enum RawEvent {
    /// A started marker not yet completed.
    Pending,
    Open {
        node: Node,
        forward_parent: Option<EventIdx>,
    },
    Close,
    Token,
}

index_vec::define_index_type! {
    /// A node's entry in [`Parser::open`] while it is open.
    struct OpenIdx = u32;
    MAX_INDEX = u32::MAX as usize;
}

/// Whether the lines being parsed are ones their block doesn't allow, in an `Error` node that
/// stands for that, so a block under one of them is part of the error and reports nothing more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    Allowed,
    /// In the `Error` node of a run of lines, which stands for this error.
    Misplaced(ErrorCause),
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
    significant: IndexVec<SignificantIdx, Significant>,
    /// Byte offset of each raw token, then the end of the source.
    offsets: IndexVec<TokenIdx, u32>,
    /// The kind of each raw token, trivia included.
    raw_kinds: IndexVec<TokenIdx, TokenKind>,
    pos: SignificantIdx,
    events: IndexVec<EventIdx, RawEvent>,
    errors: Diagnostics<ParseErrorIdx, ParseError>,
    /// What reported something at the parser's spot, if anything did.
    mark: Option<Mark>,
    /// The last recovery node, `Error` or `Missing`, completed, where it ended.
    last_error_node: Option<ErrorNodeEnd>,
    /// Open blocks and brackets, innermost last.
    nesting: Vec<Nest>,
    /// Whether the lines being parsed are ones their block doesn't allow.
    placement: Placement,
    /// The world of the block being parsed, which decides what a line no statement keyword
    /// leads is: the one its opening token says, as the lexer decided.
    world: World,
    /// The nodes started and not yet completed, outermost first: the reach of each so far.
    open: IndexVec<OpenIdx, Reach>,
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
    Exhausted(ParseErrorId),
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

/// Something reported at a spot: the end of the last consumed token. A zero-width `WordEnd`
/// or `Cut` doesn't move the spot, and a `Newline` does, so a mark lasts until the parser
/// consumes something past it and never leaks into the next line. Only the first thing
/// missing at a spot is reported. A `Cut` the lexer reported is known from the tokens
/// instead, by [`Parser::cut_before`], so it never takes the place of a mark.
///
/// What reported it is the parser, as an error that tokens skipped here extend, or the lexer,
/// at an invalid token skipped here: tokens skipped here are part of its error.
#[derive(Debug, Clone, Copy)]
struct Mark {
    spot: u32,
    by: ErrorCause,
}

/// Where a recovery node, `Error` or `Missing`, ended, at the spot then, and the error it
/// stands for. A line whose last node is one ended in an error, whether or not its spot is
/// marked; a `VarRef`, which also stands for an error, doesn't count.
#[derive(Debug, Clone, Copy)]
struct ErrorNodeEnd {
    spot: u32,
    cause: ErrorCause,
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
    pub(crate) fn new(lexed: &Lexed) -> Parser {
        let tokens = &lexed.tokens;
        let mut offsets = IndexVec::with_capacity(tokens.len() + 1);
        let mut offset: u32 = 0;
        for token in tokens {
            offsets.push(offset);
            offset = offset
                .checked_add(token.len)
                .expect("the lexer keeps the source within u32 offsets");
        }
        offsets.push(offset);
        let significant = tokens
            .iter_enumerated()
            .filter(|(_, token)| !token.kind.is_trivia())
            .map(|(raw, token)| Significant {
                kind: token.kind,
                raw,
                reported: lexed.reported_error(raw),
            })
            .collect();
        Parser {
            significant,
            offsets,
            raw_kinds: tokens.iter().map(|token| token.kind).collect(),
            pos: SignificantIdx::from_raw(0),
            events: IndexVec::new(),
            errors: Diagnostics::new(),
            mark: None,
            last_error_node: None,
            nesting: Vec::new(),
            placement: Placement::Allowed,
            world: World::Command,
            open: IndexVec::new(),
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
            self.significant.len_idx(),
            "the parser consumes every token"
        );
        assert!(self.nesting.is_empty(), "every block and bracket is left");
        assert!(self.open.is_empty(), "every node is completed");
        assert_eq!(self.level.depth, 1, "every level is left");
        let events: IndexVec<EventIdx, Event> = self.events.into_iter().map(finish_event).collect();
        event::check_tree(&events, self.significant.len());
        Parse {
            events,
            errors: self.errors.finish(),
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

    /// Whether the rest of the logical line holds `kind` outside every bracket, as the `=` of
    /// an assignment `xs[i] = x`, which a named argument's `f(a = 1)` is not. Looks ahead to
    /// the line's `Newline`, no further.
    pub(crate) fn line_holds_outside_brackets(&self, kind: TokenKind) -> bool {
        let mut depth = 0usize;
        for token in &self.significant.as_raw_slice()[self.pos.index()..] {
            if token.kind == TokenKind::Newline {
                return false;
            } else if OPENERS.contains(token.kind) {
                depth += 1;
            } else if CLOSERS.contains(token.kind) || token.kind == TokenKind::Cut {
                depth = depth.saturating_sub(1);
            } else if token.kind == kind && depth == 0 {
                return true;
            }
        }
        false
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

    /// The lexer error the current token stands for, if it is an `Error`, `Cut` or `CutBlock`.
    pub(crate) fn current_reported(&self) -> Option<LexErrorId> {
        self.significant
            .get(self.pos)
            .and_then(|token| token.reported)
    }

    /// The lexer error the current token stands for. The caller checks it is an `Error`,
    /// `Cut` or `CutBlock`.
    pub(crate) fn current_lex_error(&self) -> ErrorCause {
        ErrorCause::Lex(
            self.current_reported()
                .expect("an Error, Cut or CutBlock stands for a lexer error"),
        )
    }

    fn innermost_closer(&self) -> Option<TokenKind> {
        match self.nesting.last() {
            Some(Nest::Bracket(closer)) => Some(*closer),
            Some(Nest::Block) | None => None,
        }
    }

    pub(crate) fn position(&self) -> SignificantIdx {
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
        let index = self.events.push(RawEvent::Pending);
        let slot = self.open.push(Reach::Level(self.level.depth));
        #[cfg(test)]
        {
            self.widest_level = self
                .widest_level
                .max(self.open.len() - self.level.open_before);
        }
        Marker { index, slot }
    }

    // Nesting

    /// Whether the parser is at a block's opening token, an `Indent` or an `ExprIndent`.
    pub(crate) fn at_block(&self) -> bool {
        self.current().and_then(TokenKind::opens_block).is_some()
    }

    /// Parses a block, from its opening token, one level deeper, in the world that token says.
    /// Its lines are placed as its own header allows, whatever the lines around it.
    pub(crate) fn in_block<T>(&mut self, parse: impl FnOnce(&mut Parser) -> T) -> T {
        let world = self
            .current()
            .and_then(TokenKind::opens_block)
            .expect("a block starts at an Indent or an ExprIndent");
        assert!(
            self.level.depth <= MAX_NESTING,
            "blocks nest only in blocks, which the lexer keeps within MAX_NESTING"
        );
        self.in_world(world, |p| {
            p.placed(Placement::Allowed, |p| {
                p.nested(Nest::Block, |p| p.next_level(parse))
            })
        })
    }

    /// Parses lines their block doesn't allow, in an `Error` node that stands for `cause`.
    pub(crate) fn misplaced<T>(
        &mut self,
        cause: ErrorCause,
        parse: impl FnOnce(&mut Parser) -> T,
    ) -> T {
        self.placed(Placement::Misplaced(cause), parse)
    }

    /// Whether the lines being parsed are ones their block doesn't allow.
    pub(crate) fn placement(&self) -> Placement {
        self.placement
    }

    /// The world of the block being parsed.
    pub(crate) fn world(&self) -> World {
        self.world
    }

    /// Parses a block in `world`.
    fn in_world<T>(&mut self, world: World, parse: impl FnOnce(&mut Parser) -> T) -> T {
        let outer = std::mem::replace(&mut self.world, world);
        let parsed = parse(self);
        assert_eq!(self.world, world, "worlds are left innermost first");
        self.world = outer;
        parsed
    }

    fn placed<T>(&mut self, placement: Placement, parse: impl FnOnce(&mut Parser) -> T) -> T {
        let outer = std::mem::replace(&mut self.placement, placement);
        let parsed = parse(self);
        assert_eq!(
            self.placement, placement,
            "placements are left innermost first"
        );
        self.placement = outer;
        parsed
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
    /// the skipped tokens extend a parser error here, and are part of an invalid token's. A
    /// `Missing` node then stands for the construct.
    pub(crate) fn skip_too_deep(&mut self) {
        let cause = self.skip_too_deep_after(None);
        self.missing(cause);
    }

    /// Skips the rest of a construct whose operand, `node`, is too deep to wrap, like
    /// [`skip_too_deep`](Parser::skip_too_deep). If the budget ran out inside `node`, as in
    /// `(- - … a) + b`, the skipped tokens extend that error: the mistake is reported once.
    pub(crate) fn skip_too_deep_to_wrap(&mut self, node: CompletedMarker) {
        debug_assert!(
            !self.at_set(CLOSERS) && !self.at_cut(),
            "an operator or postfix follows what is too deep to wrap"
        );
        let earlier = match node.reach {
            Reach::Exhausted(error) => Some(error),
            Reach::Level(_) => None,
        };
        self.skip_too_deep_after(earlier);
    }

    /// Records, in the innermost open node, that the budget ran out in it, as `error`.
    fn exhausted(&mut self, error: ParseErrorId) {
        let reach = self.open.last_mut().expect("the root is open");
        *reach = reach.merge(Reach::Exhausted(error));
    }

    /// Skips the rest of a construct past the budget, if anything is left of it, and returns
    /// the error that explains it.
    fn skip_too_deep_after(&mut self, earlier: Option<ParseErrorId>) -> ErrorCause {
        let marked = self.marked().or(earlier.map(ErrorCause::Parse));
        if self.at_set(CLOSERS) || self.at_cut() {
            let range = self.current_range();
            self.report_too_deep(marked, range)
        } else {
            self.skip_in_error(Parser::bump_to_cut, |p, range| {
                p.report_too_deep(marked, range)
            })
            .cause
        }
    }

    /// Reports code past the budget over `range`, unless `marked` was reported here, which it
    /// then extends.
    fn report_too_deep(&mut self, marked: Option<ErrorCause>, range: Range<u32>) -> ErrorCause {
        let cause = self.continue_or_report(marked, |p| {
            ErrorCause::Parse(p.error(range, ParseErrorKind::TooDeeplyNested))
        });
        if let ErrorCause::Parse(error) = cause {
            self.exhausted(error);
        }
        cause
    }

    // Errors

    /// Reports an error, and marks the spot: anything missing here is part of it.
    pub(crate) fn error(&mut self, range: Range<u32>, kind: ParseErrorKind) -> ParseErrorId {
        let error = self.emit(range, kind);
        self.mark_spot(ErrorCause::Parse(error));
        error
    }

    /// Reports an error over code the parser understood, as a misplaced argument, without
    /// marking the spot: what follows is a separate mistake.
    pub(crate) fn error_unmarked(
        &mut self,
        range: Range<u32>,
        kind: ParseErrorKind,
    ) -> ParseErrorId {
        self.emit(range, kind)
    }

    /// Adds an error to the diagnostics, leaving the mark to the caller.
    fn emit(&mut self, range: Range<u32>, kind: ParseErrorKind) -> ParseErrorId {
        debug_assert!(range.start <= range.end, "error ranges are ordered");
        self.errors.emit(ParseError { range, kind })
    }

    /// The end of the last consumed token.
    fn spot(&self) -> u32 {
        self.prev_range().end
    }

    /// Records that a recovery node standing for `cause` ends at the spot.
    fn error_node_ends(&mut self, cause: ErrorCause) {
        let spot = self.spot();
        self.last_error_node = Some(ErrorNodeEnd { spot, cause });
    }

    fn mark_spot(&mut self, by: ErrorCause) {
        let spot = self.spot();
        self.mark = Some(Mark { spot, by });
    }

    /// What reported something at the parser's spot, if anything did.
    pub(crate) fn marked(&self) -> Option<ErrorCause> {
        let spot = self.spot();
        self.mark
            .filter(|mark| mark.spot == spot)
            .map(|mark| mark.by)
    }

    /// The error of a recovery node ending at the parser's spot, if one does: the code up to
    /// here ended in an error.
    pub(crate) fn error_node_here(&self) -> Option<ErrorCause> {
        let spot = self.spot();
        self.last_error_node
            .filter(|end| end.spot == spot)
            .map(|end| end.cause)
    }

    /// The cut's error, if the last consumed token, past any `WordEnd`, is a `Cut`: the lexer
    /// cut a bracket or string here, which may have taken what follows into it. Anything
    /// missing here is part of that error; tokens skipped here are still reported.
    pub(crate) fn cut_before(&self) -> Option<LexErrorId> {
        self.significant[..self.pos]
            .iter()
            .rev()
            .find(|token| token.kind != TokenKind::WordEnd)
            .filter(|token| token.kind == TokenKind::Cut)
            .map(|token| token.reported.expect("a Cut stands for a lexer error"))
    }

    /// Reports `expected` as missing, just after the last consumed token, unless something was
    /// reported there or the lexer cut a bracket or string here. Returns the error that
    /// explains it: the new one, or the one already there.
    pub(crate) fn error_missing(&mut self, expected: Expected) -> ErrorCause {
        if let Some(marked) = self.marked() {
            return marked;
        }
        if self.at(TokenKind::Cut) {
            return self.current_lex_error();
        }
        if let Some(cut) = self.cut_before() {
            return ErrorCause::Lex(cut);
        }
        let range = self.gap_range();
        let here = self.here();
        self.report_expected(range, expected, here, MarkSpot::Move)
    }

    /// Reports a header's block missing, after its line. The caller has decided that it is:
    /// an error on the header line doesn't stand for it.
    pub(crate) fn error_missing_block(&mut self) -> ParseErrorId {
        let range = self.gap_range();
        let found = self.found();
        let kind = ParseErrorKind::Expected {
            expected: Expected::Block,
            found,
        };
        self.error(range, kind)
    }

    /// Extends `error` over everything consumed since, which was skipped because of it.
    pub(crate) fn extend_error(&mut self, error: ParseErrorId) {
        let end = self.prev_range().end;
        let error = self.errors.get_mut(error);
        error.range.end = error.range.end.max(end);
    }

    /// Continues what was reported at the spot the parser skipped from, `marked`, over the
    /// tokens skipped since: a parser error extends over them, and they are part of an invalid
    /// token's error. The new spot is marked too, so what is missing there is part of it.
    fn continue_marked(&mut self, marked: ErrorCause) -> ErrorCause {
        if let ErrorCause::Parse(error) = marked {
            self.extend_error(error);
        }
        self.mark_spot(marked);
        marked
    }

    /// Continues `marked`, what was reported at the spot the parser skipped from, as
    /// [`continue_marked`](Parser::continue_marked) does; or if nothing was, reports a new
    /// error with `report`.
    pub(crate) fn continue_or_report(
        &mut self,
        marked: Option<ErrorCause>,
        report: impl FnOnce(&mut Parser) -> ErrorCause,
    ) -> ErrorCause {
        match marked {
            None => report(self),
            Some(marked) => self.continue_marked(marked),
        }
    }

    /// Reports `expected` as missing. Unless the current token is in `stop`, a closer or
    /// [`at_cut`], also skips up to one of those in an `Error` node. Like [`error_missing`],
    /// reports nothing new if something was reported here: the skipped tokens extend a parser
    /// error here, and are part of an invalid token's.
    ///
    /// [`at_cut`]: Parser::at_cut
    /// [`error_missing`]: Parser::error_missing
    pub(crate) fn recover(&mut self, expected: Expected, stop: TokenSet) -> Recovered {
        if self.at_set(stop) || self.at_set(CLOSERS) || self.at_cut() {
            return Recovered::Missing(self.error_missing(expected));
        }
        let marked = self.marked();
        let here = self.here();
        let skipped = self.skip_until(stop, |p, range| {
            p.report_skipped(marked, range, expected, here)
        });
        Recovered::Skipped(skipped)
    }

    /// A required piece that isn't here, like [`recover`](Parser::recover): any tokens skipped
    /// are in an `Error` node, and a `Missing` node after them stands for the piece.
    pub(crate) fn recover_piece(&mut self, expected: Expected, stop: TokenSet) -> CompletedMarker {
        let cause = match self.recover(expected, stop) {
            Recovered::Skipped(skipped) => skipped.cause,
            Recovered::Missing(cause) => cause,
        };
        self.missing(cause)
    }

    /// A required piece that the current token stands in place of but can't be, as a number
    /// where a field name belongs: the token is reported and skipped in an `Error` node, and a
    /// `Missing` node after it stands for the piece. The piece comes right after a token the
    /// caller consumed, so nothing was reported at its spot. The spot after it isn't marked:
    /// the parser knows what the token was, so what follows is a separate mistake, as the
    /// missing `=` in `set a.1 2`.
    pub(crate) fn wrong_piece(&mut self, expected: Expected) -> CompletedMarker {
        debug_assert!(
            !self.at_line_end()
                && !self.at_cut()
                && !self.at_set(OPENERS)
                && !self.at(TokenKind::Error),
            "a wrong piece is one valid token"
        );
        debug_assert!(
            self.marked().is_none(),
            "a wrong piece follows a token just consumed, where nothing was reported"
        );
        let here = self.here();
        let skipped = self.skip_in_error(Parser::bump, |p, range| {
            p.report_expected(range, expected, here, MarkSpot::Keep)
        });
        self.missing(skipped.cause)
    }

    /// Consumes `kind`, a required piece, or reports it missing and puts a `Missing` node in
    /// its place.
    pub(crate) fn expect_piece(&mut self, kind: TokenKind, expected: Expected) {
        if !self.eat(kind) {
            self.missing_piece(expected);
        }
    }

    /// Reports `expected`, a required piece, as missing here, like
    /// [`error_missing`](Parser::error_missing), and puts a `Missing` node in its place.
    pub(crate) fn missing_piece(&mut self, expected: Expected) -> CompletedMarker {
        let cause = self.error_missing(expected);
        self.missing(cause)
    }

    /// A `Missing` node, standing for a required piece that isn't there, as `cause` explains:
    /// every required piece is there, or a `Missing` node is in its place.
    pub(crate) fn missing(&mut self, cause: ErrorCause) -> CompletedMarker {
        let m = self.start();
        m.complete_node(self, Node::missing(cause))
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
    pub(crate) fn skip_line(&mut self, expected: Expected) -> Skipped {
        let here = self.here();
        let start = self.pos;
        let m = self.start();
        self.bump();
        self.skip_rest_of_line();
        let range = self.range_since(start);
        self.eat(TokenKind::Newline);
        let cause = self.report_expected(range, expected, here, MarkSpot::Move);
        Skipped {
            marker: m.complete_error(self, cause),
            cause,
        }
    }

    /// Skips the rest of the line in an `Error` node, reporting `expected` unless the lexer
    /// reported what's there. At the end of the line, reports `expected` as missing. Like
    /// [`recover`](Parser::recover), reports nothing new if something was reported here: the
    /// skipped tokens extend a parser error here, and are part of an invalid token's. Returns
    /// the error that explains it.
    pub(crate) fn skip_to_line_end(&mut self, expected: Expected) -> ErrorCause {
        if self.at_line_end() {
            return self.error_missing(expected);
        }
        let marked = self.marked();
        let here = self.here();
        self.skip_rest_of_line_in_error(|p, range| p.report_skipped(marked, range, expected, here))
            .cause
    }

    /// Skips the rest of the line in an `Error` node, whose error `report` gives from the range
    /// skipped. The caller checks there is something to skip.
    pub(crate) fn skip_rest_of_line_in_error(
        &mut self,
        report: impl FnOnce(&mut Parser, Range<u32>) -> ErrorCause,
    ) -> Skipped {
        self.skip_in_error(Parser::skip_rest_of_line, report)
    }

    /// Skips tokens with `skip` in an `Error` node, whose error `report` gives from the range
    /// skipped. `skip` must consume something.
    pub(crate) fn skip_in_error(
        &mut self,
        skip: impl FnOnce(&mut Parser),
        report: impl FnOnce(&mut Parser, Range<u32>) -> ErrorCause,
    ) -> Skipped {
        let start = self.pos;
        let m = self.start();
        self.skip_into_error(m, start, skip, report)
    }

    /// Skips tokens with `skip`, then completes `m`, started at token `start`, as an `Error`
    /// node, whose error `report` gives from the range since `start`. `m` must hold something.
    pub(crate) fn skip_into_error(
        &mut self,
        m: Marker,
        start: SignificantIdx,
        skip: impl FnOnce(&mut Parser),
        report: impl FnOnce(&mut Parser, Range<u32>) -> ErrorCause,
    ) -> Skipped {
        skip(self);
        assert!(self.pos > start, "an Error node holds something");
        let range = self.range_since(start);
        let cause = report(self, range);
        Skipped {
            marker: m.complete_error(self, cause),
            cause,
        }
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
        assert!(
            self.at_block(),
            "a block starts at an Indent or an ExprIndent"
        );
        let mut open: usize = 0;
        let mut progress = Progress::default();
        loop {
            progress.advanced(self);
            if self.at_block() {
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
    /// brackets and strings, its error given by `report` from the range skipped. The caller
    /// checks there is something to skip.
    ///
    /// [`at_cut`]: Parser::at_cut
    pub(crate) fn skip_until(
        &mut self,
        stop: TokenSet,
        report: impl FnOnce(&mut Parser, Range<u32>) -> ErrorCause,
    ) -> Skipped {
        self.skip_in_error(|p| p.bump_until(stop), report)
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

    /// Reports `expected` over `range`, skipped from `here`, unless `marked` was reported where
    /// the skip started, which the skipped tokens then extend.
    fn report_skipped(
        &mut self,
        marked: Option<ErrorCause>,
        range: Range<u32>,
        expected: Expected,
        here: Here,
    ) -> ErrorCause {
        self.continue_or_report(marked, |p| {
            p.report_expected(range, expected, here, MarkSpot::Move)
        })
    }

    /// Reports `expected` over `range`, found `here`. An invalid token already has a lexer
    /// error, so it gets no other: that error explains it. `spot` says whether the spot is
    /// marked, so that anything missing here is part of the error.
    fn report_expected(
        &mut self,
        range: Range<u32>,
        expected: Expected,
        here: Here,
        spot: MarkSpot,
    ) -> ErrorCause {
        let error = if here.found == Found::Token(TokenKind::Error) {
            ErrorCause::Lex(here.reported.expect("an Error token is reported"))
        } else {
            let found = here.found;
            ErrorCause::Parse(self.emit(range, ParseErrorKind::Expected { expected, found }))
        };
        match spot {
            MarkSpot::Move => self.mark_spot(error),
            MarkSpot::Keep => {}
        }
        error
    }

    pub(crate) fn found(&self) -> Found {
        self.current().map_or(Found::EndOfFile, Found::Token)
    }

    /// What the parser is at, kept to report once what follows is skipped.
    fn here(&self) -> Here {
        Here {
            found: self.found(),
            reported: self.current_reported(),
        }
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
        match before(token.raw) {
            Some(before) if self.raw_kinds[before] == TokenKind::Whitespace => {
                self.raw_range(before)
            }
            Some(_) | None => self.raw_range(token.raw),
        }
    }

    fn prev_range(&self) -> Range<u32> {
        match before(self.pos) {
            Some(prev) => self.raw_range(self.significant[prev].raw),
            None => 0..0,
        }
    }

    /// From the token at `start` to the last consumed token, or `None` if nothing was consumed
    /// since.
    pub(crate) fn consumed_since(&self, start: SignificantIdx) -> Option<Range<u32>> {
        if self.pos <= start {
            return None;
        }
        let first = self.raw_range(self.significant[start].raw);
        Some(first.start..self.prev_range().end)
    }

    /// From the token at `start` to the last consumed token; zero-width if nothing was
    /// consumed since.
    pub(crate) fn range_since(&self, start: SignificantIdx) -> Range<u32> {
        self.consumed_since(start)
            .unwrap_or_else(|| self.gap_range())
    }

    fn gap_range(&self) -> Range<u32> {
        let end = self.prev_range().end;
        end..end
    }

    fn raw_range(&self, raw: TokenIdx) -> Range<u32> {
        self.offsets[raw]..self.offsets[raw + 1]
    }

    fn source_end(&self) -> u32 {
        *self.offsets.last().expect("offsets always hold the end")
    }
}

/// The token the parser was at: what it found, and the lexer error it stands for, if any.
#[derive(Debug, Clone, Copy)]
struct Here {
    found: Found,
    reported: Option<LexErrorId>,
}

/// What [`Parser::recover`] did.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Recovered {
    /// Skipped tokens, in this `Error` node.
    Skipped(Skipped),
    /// Skipped nothing: what was expected is missing, as this error explains.
    Missing(ErrorCause),
}

/// Tokens skipped in an `Error` node, and the error it stands for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Skipped {
    pub(crate) marker: CompletedMarker,
    pub(crate) cause: ErrorCause,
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
    last: Option<SignificantIdx>,
}

impl Progress {
    /// Call at the start of each iteration.
    pub(crate) fn advanced(&mut self, p: &Parser) {
        debug_assert!(
            self.last.is_none_or(|last| p.pos > last),
            "the parser is stuck at token {:?}",
            p.pos
        );
        self.last = Some(p.pos);
    }
}

fn finish_event(event: RawEvent) -> Event {
    match event {
        RawEvent::Pending => panic!("a marker was never completed"),
        RawEvent::Open {
            node,
            forward_parent,
        } => Event::Open {
            node,
            forward_parent,
        },
        RawEvent::Close => Event::Close,
        RawEvent::Token => Event::Token,
    }
}

/// The index before `index`, if there is one.
fn before<I: Idx>(index: I) -> Option<I> {
    index.index().checked_sub(1).map(I::from_usize)
}

/// Whether reporting `expected` marks the spot after what it covers, so that what is missing
/// there is part of it. A missing piece's or skipped tokens' error does; a wrong piece's
/// doesn't, since what follows it is a separate mistake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkSpot {
    Move,
    Keep,
}

#[must_use = "a marker must be completed"]
pub(crate) struct Marker {
    index: EventIdx,
    slot: OpenIdx,
}

impl Marker {
    /// Completes the node, which is the innermost open one, as a `kind`, which isn't `Error`.
    pub(crate) fn complete(self, p: &mut Parser, kind: NodeKind) -> CompletedMarker {
        self.complete_node(p, Node::new(kind))
    }

    /// Completes the node, which is the innermost open one, as an `Error` node standing for
    /// `cause`.
    pub(crate) fn complete_error(self, p: &mut Parser, cause: ErrorCause) -> CompletedMarker {
        self.complete_node(p, Node::error(cause))
    }

    pub(crate) fn complete_node(self, p: &mut Parser, node: Node) -> CompletedMarker {
        assert_eq!(
            p.open.len_idx(),
            self.slot + 1,
            "nodes complete innermost first"
        );
        let reach = p.open.pop().expect("an open node");
        if let Some(parent) = p.open.last_mut() {
            *parent = parent.merge(reach);
        }
        match p.events[self.index] {
            RawEvent::Pending => {
                p.events[self.index] = RawEvent::Open {
                    node,
                    forward_parent: None,
                }
            }
            RawEvent::Open { .. } | RawEvent::Close | RawEvent::Token => {
                panic!("a marker must point at a pending event")
            }
        }
        p.events.push(RawEvent::Close);
        if node.kind().is_recovery() {
            let cause = node.cause().expect("a recovery node stands for its error");
            p.error_node_ends(cause);
        }
        CompletedMarker {
            index: self.index,
            kind: node.kind(),
            reach,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CompletedMarker {
    index: EventIdx,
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
        match &mut p.events[self.index] {
            RawEvent::Open { forward_parent, .. } => {
                assert!(forward_parent.is_none(), "a node is wrapped once");
                *forward_parent = Some(parent.index);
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
        let mut p = Parser::new(&lexed);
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
