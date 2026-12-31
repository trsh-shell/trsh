//! The grammar, as functions over the [`Parser`]. Each function parses one construct and is
//! named after it.
//!
//! ```text
//! source_file    = CutBlock? (source | command)*  (a first line indented with a tab)
//! source         = 'source' word Newline           (a word written out, with no expansion)
//! block          = Indent command* Dedent | CutBlock (a block the lexer didn't open, and reported)
//!                                                   (in command world)
//! command        = let | set | if | for | while | return | break | continue | cmd | fn
//!                | default | extern | run_command
//! let            = 'let' name '=' expr Newline
//! name           = Ident                            (a binding, in a `Name`)
//! set            = 'set' expr '=' expr Newline      (lowering checks the target is a place)
//! return         = 'return' expr? Newline
//! break          = 'break' Newline
//! continue       = 'continue' Newline
//! run_command    = fallback_chain Newline
//! fallback_chain = pipeline ('||' pipeline)*        (always in a `FallbackChain`)
//! pipeline       = invocation (('|' | '&|') invocation)*      (always in a `Pipeline`)
//! if             = 'if' expr Newline block elif* else?
//! elif           = 'elif' expr Newline block
//! else           = 'else' Newline block
//! for            = 'for' name 'in' expr Newline block
//! while          = 'while' expr Newline block
//! cmd            = 'cmd' cmd_name signature Newline block
//! cmd_name       = SigName WordEnd
//! fn             = 'fn' name param_list ('=' expr Newline | Newline block_expr)
//! block_expr     = ExprIndent stmt* Dedent | CutBlock   (in expression world)
//! stmt           = let | assign | for_stmt | while_stmt | break | continue | expr_line
//! assign         = expr '=' expr Newline            (an expr_line whose expression `=` follows)
//! for_stmt       = 'for' name 'in' expr Newline block_expr
//! while_stmt     = 'while' expr Newline block_expr
//! expr_line      = expr Newline | if_block_expr
//! if_block_expr  = 'if' expr Newline block_expr elif_block* else_block?
//! elif_block     = 'elif' expr Newline block_expr
//! else_block     = 'else' Newline block_expr
//! default        = 'default' Newline block
//! extern         = 'extern' abi? (extern_cmd | extern_fn | extern_let) Newline   (no block)
//! abi            = DqString | SqString
//! signature      = (positional | rest | switch | option)*
//! positional     = SigName '?'? param_type? WordEnd                 (lowering reports the `?`)
//! rest           = '...' SigName '?'? param_type? WordEnd           (lowering reports the `?`)
//! switch         = flag_names WordEnd
//! option         = flag_names '?'? (param_type | param_type? '=' word_parts?) WordEnd
//! flag_names     = LongFlag | ShortFlag '/' LongFlag
//! param_type     = ':' Ident | ':' '[' Ident ']'
//! extern_cmd     = 'cmd' cmd_name signature
//! extern_fn      = 'fn' name param_list
//! extern_let     = 'let' name
//! ```
//!
//! ```text
//! if_expr      = 'if' expr then_branch else_branch     (a missing `else` is reported)
//!                                                  (an `else if` chain is parsed in a loop)
//! then_branch  = 'then' expr
//! else_branch  = 'else' expr
//! return_expr  = 'return' expr?                   (the value if an expression starts there)
//! map_entry    = map_key ':' expr
//! subscript    = expr | expr? ':' slice_end?           (an `IndexExpr` or a `SliceExpr`)
//! slice_end    = expr                               (in a `SliceEnd`)
//! ```
//!
//! **Children.** A node's pieces come in a fixed order, and each required one is there or has a
//! `Missing` node in its place (see Missing pieces below); `Error` nodes, holding skipped
//! tokens, may come between them. So each piece is found by its position among the node's
//! children that aren't `Error`: a `LetCommand`'s are a `Name` or `Missing`, then an expression or
//! `Missing`. A node made by wrapping an operand already parsed (`BinaryExpr`, `IndexExpr`,
//! `SliceExpr`, `FieldExpr`, `CallExpr`) always has that operand first. Many pieces have a kind of their own as well,
//! a node wrapping them if need be: an `if` expression's branches are a `ThenBranch` and an
//! `ElseBranch`, a map key is a `MapKey`, a bound name a `Name`, a
//! `cmd` name a `CmdName`, a named argument's name a `ParamRef`, a slice's end a `SliceEnd`.
//!
//! An optional piece never comes before a required one, so a `Missing` node can't be taken for
//! an absent optional piece, with five exceptions told apart by kind: an `Invocation`'s head
//! comes after any number of `EnvAssign` and `Redirect` children, so it is the first child
//! that is neither; an `IfCommand`'s `ElifClause`s and `ElseClause` follow its block; a flag
//! parameter's long flag follows its optional short one, a `ShortFlag` token; a list type's
//! name follows its `[`; and an `extern`
//! declaration's name follows its optional ABI, a `DqString` or `SqString`. A slice's start and
//! end are both optional, and are told apart by kind too: the start is an expression, never
//! `Missing`, and the end is in a `SliceEnd`. Three required
//! pieces are tokens: a `FieldExpr`'s name, an `Ident`, a `RestParam`'s
//! name, a `SigName`, and a flag parameter's long flag, a `LongFlag`; a `Missing` node there
//! stands for the token.
//!
//! **Where a command ends.** A simple command ends with its `Newline`. A compound
//! command's header line ends with its `Newline`, and the command ends with its last
//! block's `Dedent`, which the lexer emits right after the `Newline` of the block's last
//! line. So every command ends at a token it owns, and nothing looks back.
//!
//! **Words.** In invocations and signatures, the lexer ends every blank-separated word with a
//! `WordEnd`. The node of a whole word ends with it (`Word`, `ExprArg`, `Spread`, `FlagSpread`, `EnvAssign`,
//! `CmdName`, a signature parameter); parts nested inside one of those are in a `WordParts`,
//! and an `(expr)` in a `ParenExpr`.
//!
//! **One error per spot.** Only the first thing missing at a spot (the end of the last
//! consumed token) is reported, and tokens skipped there extend that error. A spot is passed
//! by consuming a token past it, so nothing carries over to the next line.
//!
//! **Error nodes.** A recovery node, `Error` or `Missing`, is made only from the error that
//! explains it ([`Marker::complete_error`], [`Parser::missing`]): a parser error, or the lexer
//! error of an invalid token or cut it is there because of. Where nothing new is reported
//! because something was at the spot, the node stands for that. A `VarRef` stands for the error
//! that reports it too, but is no recovery node: a line ending in one doesn't end in an error.
//!
//! **Missing pieces.** Every piece the grammar requires is there, or a `Missing` node is in its
//! place, after any tokens skipped where it should be, standing for the error that says it is
//! missing, as in `let x =`. The required pieces are the name and value of `let`, the target and
//! value of `set`; the path of `source`; the condition and block of `if`, `elif` and `while`, the block of
//! `else` and `default`; the name, iterable and block of `for`; the name, parameter list and
//! body of `fn`, a block expression or an expression after `=`; the name and block of `cmd`; the name of what an `extern` declares, and its
//! `fn`'s parameter list; an invocation's head and a redirect's target; every expression the
//! grammar asks for, as an operand, an index, a condition, a value or a list element; a field
//! name, a parameter's and a comprehension's name, a map entry's key and value, an `if`
//! expression's `else` branch, the name of a rest parameter, and the long flag of a flag
//! parameter, as after `-v/` or for a lone `-v`.
//! A `CutBlock` in a block's place is a missing block: a `Missing` node after it stands for
//! the lexer's error. A missing piece at or right after a `Cut`, or a block missing after a
//! line the lexer cut, stands for the cut's error.
//!
//! **Cuts.** A bracket or string ends at its closer, or at the lexer's `Cut`, which sits in
//! the bracket's node where the closer would be. Nothing missing at a `Cut` or right after it
//! is reported, since the lexer reported the cut; tokens skipped after it still are.
//!
//! **A block under an error.** Each command returns how it ended, and the command loop of
//! each block keeps the previous one's. An indented block that no header opens is an unexpected
//! indent, unless the line above it ended in an error, in a recovery node, or is the line right
//! after a header reported without a block in the same block (a header split from its block by
//! a line break): then the block is part of that error, and the command and the block, parsed
//! as a block, are wrapped in one `Error` node. A header's missing block is reported even after
//! an error on its line, unless the lexer cut a bracket or string at the line's end, which may
//! have taken the block into it. A `CutBlock`, a block the lexer didn't open and reported, is
//! never reported here: after a header it is in the header's node, and after any other line in
//! the enclosing block's. An `extern` declaration or a one-line `fn`, which has no block, takes a
//! block under it into its own node, in an `Error` node: part of the error its line ended in, or else reported
//! as a body it must not have.
//!
//! **Depth.** The grammar recurses through [`Parser::recurse`] at each fallback chain and
//! expression, so at each operand of an operator, prefix operators and `else if` included,
//! and through [`Parser::in_block`] at each block. Each is one level, and there are at most
//! [`MAX_RECURSION`](crate::MAX_RECURSION). An operator that wraps an operand already parsed,
//! as `+` wraps `a` in `a + b`, makes a node one level past the deepest one in the operand,
//! so a chain of them counts one level per operator. An expression or fallback chain past the
//! budget, and an operator whose node would be, skips the rest of its line or bracket in an
//! `Error` node with one error; nothing around it reports anything more at that spot. An
//! operand too deep to wrap because the budget ran out inside it extends that error rather
//! than reporting another.
//!
//! The parser asserts that no level nests more than
//! [`MAX_NODES_PER_LEVEL`](crate::MAX_NODES_PER_LEVEL) nodes. A wrapper whose later operand is
//! on a path down the tree is open while it is parsed, so its level counts it; a run of
//! wrappers whose first operand is on the path takes levels above every one in that operand,
//! which nothing else on the path uses. So no tree is deeper than
//! [`MAX_TREE_DEPTH`](crate::MAX_TREE_DEPTH), `MAX_RECURSION * MAX_NODES_PER_LEVEL`, and every
//! pass over a tree can recurse once per node; the parser checks every tree against it. The
//! bound is loose: a level is that wide only through a bracket, which the lexer keeps within
//! 128, and the deepest tree fuzzing has found is about 1,000 nodes deep.
//!
//! **Worlds.** The lexer decides each block's world, and opens a block in command world with an
//! `Indent`, one in expression world with an `ExprIndent` (see the token contract). The parser
//! parses each block in the world its opening token says ([`Parser::in_block`]), so it makes no
//! decision of its own about worlds. In command world, a line a name followed by `(`
//! starts is a call on a line of its own, parsed and reported: a call must be part of an
//! expression. In expression world, a line no line keyword leads is an expression, and
//! `if` starts one; if `=` follows the expression, the line is an assignment to it. A block in expression world is a block expression, the statements a
//! `fn` allows and expression lines; its value is its last line's. That the last line is an
//! expression, and that an `if` there has an `else`, depends on where the block is, so
//! lowering checks it.
//!
//! **Where definitions go.** Definitions are `cmd`, `fn` and `extern`. The file holds
//! `source` lines, definitions and any other command but `default`; whether it may hold
//! commands beside its definitions depends on what they are, so lowering checks it. A `cmd`'s block holds definitions and commands, a block
//! expression the statements a `fn` allows (not `set` or `default`) and expressions, and
//! any other block commands. A line a place doesn't allow, told by its first token, is parsed anyway, so its
//! code is still there for the tools. A run of such lines is one `Error` node, standing for the
//! error reported at the first line's first token, or for the invalid token it starts with;
//! lines that are errors anyway join the run, and so do blocks under its lines. Right after a
//! header reported without its block, in the same block or as the last line of the block just
//! closed, the run is that block, and stands for that error. A block that is part of an error allows
//! anything.
//!
//! **Reserved.** `match`, `try`, `with` and `finally` aren't supported yet. A line they lead
//! is skipped with its block, and so are the `with` and `finally` lines after it; in an
//! expression, the rest of the construct is skipped. Each gives one error.

mod def;
mod expr;
mod invocation;
mod line;

use trsh_lexer::{LexErrorId, TokenKind, World};

use crate::parser::{CompletedMarker, Marker, Parser, Progress};
use crate::token_set::TokenSet;
use crate::{ErrorCause, Expected, NodeKind, ParseErrorId, ParseErrorKind};

pub(crate) use line::source_file;

/// How a line ended, which decides what an indented block right after it is.
#[derive(Debug, Clone, Copy)]
enum Outcome {
    Clean,
    /// Its line ended in this error: a block under it is part of it.
    LineError(ErrorCause),
    /// It is a header whose block is missing, reported as this error. A header split from its
    /// block by a line break, as when `cmd prod --dry` becomes `cmd prod`, a line break and
    /// `--dry`, has its block under the next line: a block under the next command is part of
    /// this error.
    MissingBlock(ParseErrorId),
    /// It is a header whose block ends in a header reported without a block, as this error,
    /// directly or in a block of its own. If the lines right after it are misplaced, they are
    /// that lost block, pushed out of its block: they are part of this error. Any other line
    /// after it, and a block under it, are as after a clean command.
    LostBlock(ParseErrorId),
}

/// What a block is the body of, which decides whether it may hold definitions.
#[derive(Debug, Clone, Copy)]
enum Body {
    /// The file: definitions, `source` lines and commands other than `default`.
    File,
    /// A `cmd`'s block: definitions and commands.
    Cmd,
    /// The block of any other header: commands only.
    Other,
    /// A block in a `fn`, in expression world: statements a `fn` allows, and expressions.
    Fn,
    /// A block that is part of this error, under an orphan clause or a line that ended in one:
    /// anything, as nothing more is reported there. Its lines are misplaced in that error.
    InError(ErrorCause),
}

/// A parsed line, of either world: its node, and how it ended.
struct ParsedLine {
    marker: CompletedMarker,
    outcome: Outcome,
}

impl ParsedLine {
    fn new(p: &mut Parser, m: Marker, kind: NodeKind, outcome: Outcome) -> ParsedLine {
        ParsedLine {
            marker: m.complete(p, kind),
            outcome,
        }
    }
}

/// Ends a header line, then parses the indented block after it. A `CutBlock` stands for a
/// block the lexer didn't open and reported, so it isn't reported missing here; nor is a block
/// after a line the lexer cut, which may have taken the block into the cut bracket, nor one
/// where an invalid token starts the next line, which stands for its lexer error there. A
/// block missing after any other error on the line is reported. A missing block has a `Missing` node
/// in its place, after the `CutBlock` if there is one.
fn block_after_header(p: &mut Parser, body: Body) -> Outcome {
    let line = line_end(p);
    if p.at_block() {
        return match block(p, body) {
            Some(error) => Outcome::LostBlock(error),
            None => Outcome::Clean,
        };
    }
    if p.at(TokenKind::CutBlock) {
        let error = p.current_lex_error();
        p.bump();
        p.missing(error);
        return Outcome::Clean;
    }
    if p.current().is_some_and(TokenKind::stands_for_error) {
        let error = p.current_lex_error();
        p.missing(error);
        return Outcome::Clean;
    }
    match line {
        LineEnd::Clean | LineEnd::Error(_) => {
            let error = p.error_missing_block();
            p.missing(ErrorCause::Parse(error));
            Outcome::MissingBlock(error)
        }
        LineEnd::Cut(cut) => {
            let error = ErrorCause::Lex(cut);
            p.missing(error);
            Outcome::LineError(error)
        }
    }
}

/// A block, from its opening token to its `Dedent`, in the world that token says, a `Block` in
/// command world and a `BlockExpr` in expression world: its lines as `body` allows. Gives the error of a header
/// reported without a block that the block ends in, if it does.
fn block(p: &mut Parser, body: Body) -> Option<ParseErrorId> {
    p.in_block(|p| {
        let m = p.start();
        p.bump();
        let kind = match p.world() {
            World::Command => NodeKind::Block,
            World::Expression => NodeKind::BlockExpr,
        };
        let lost = match body {
            Body::InError(cause) => p.misplaced(cause, |p| line::lines(p, body, at_block_end)),
            Body::File | Body::Cmd | Body::Other | Body::Fn => line::lines(p, body, at_block_end),
        };
        assert!(
            p.eat(TokenKind::Dedent),
            "the lexer closes every block with a Dedent"
        );
        m.complete(p, kind);
        lost
    })
}

/// Whether the parser is at the end of a block's lines.
fn at_block_end(p: &Parser) -> bool {
    p.at(TokenKind::Dedent) || p.at_eof()
}

/// How a line ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineEnd {
    Clean,
    /// In this error: its last node is a recovery node standing for it.
    Error(ErrorCause),
    /// Where the lexer cut a bracket or string, as this error, which may have taken the lines
    /// after it.
    Cut(LexErrorId),
}

/// Ends a simple line or a header line: consumes its `Newline`, after skipping and
/// reporting anything left on the line.
fn line_end(p: &mut Parser) -> LineEnd {
    let skipped = if p.at_line_end() {
        None
    } else {
        Some(p.skip_to_line_end(Expected::LineEnd))
    };
    let end = if let Some(cut) = p.cut_before() {
        LineEnd::Cut(cut)
    } else if let Some(error) = skipped.or_else(|| p.error_node_here()) {
        LineEnd::Error(error)
    } else {
        LineEnd::Clean
    };
    p.eat(TokenKind::Newline);
    end
}

/// Ends a simple line, one that opens no block, completing its node.
fn simple_line_end(p: &mut Parser, m: Marker, kind: NodeKind) -> ParsedLine {
    let outcome = line_end(p).outcome();
    ParsedLine::new(p, m, kind, outcome)
}

impl LineEnd {
    /// How a line that ends here ended.
    fn outcome(self) -> Outcome {
        match self {
            LineEnd::Clean => Outcome::Clean,
            LineEnd::Error(error) => Outcome::LineError(error),
            LineEnd::Cut(cut) => Outcome::LineError(ErrorCause::Lex(cut)),
        }
    }
}

/// Whether a list goes on after an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListStep {
    Next,
    End,
}

/// Comma-separated elements up to `close`, which is not consumed: the caller closes the
/// bracket. A trailing comma is allowed.
fn comma_list(p: &mut Parser, close: TokenKind, mut element: impl FnMut(&mut Parser)) {
    let mut progress = Progress::default();
    while !p.at(close) && !p.at_cut() {
        progress.advanced(p);
        element(p);
        match separator(p, close) {
            ListStep::Next => {}
            ListStep::End => break,
        }
    }
}

/// After a list element: a `,`, or the end of the list. Anything else is reported and
/// skipped up to the next `,` or the end of the list, so one bad element gives one error.
fn separator(p: &mut Parser, close: TokenKind) -> ListStep {
    if !p.at(TokenKind::Comma) && !p.at(close) && !p.at_cut() {
        p.recover(Expected::Comma, TokenSet::new(&[TokenKind::Comma, close]));
    }
    if p.eat(TokenKind::Comma) {
        ListStep::Next
    } else {
        ListStep::End
    }
}

/// The name bound by `let`, `for`, `fn` or a parameter, in a `Name` node. `$name` is taken as
/// the name, with an error. If there is no name, skips up to a token in `stop`.
fn name(p: &mut Parser, stop: TokenSet) {
    if !p.at(TokenKind::Ident) && !p.at(TokenKind::Var) {
        p.recover_piece(Expected::Name, stop);
        return;
    }
    let m = p.start();
    if p.at(TokenKind::Var) {
        var_in_expression(p);
    } else {
        p.bump();
    }
    m.complete(p, NodeKind::Name);
}

/// `$name` where a bare name belongs: reported, and consumed.
fn var_in_expression(p: &mut Parser) -> ParseErrorId {
    let range = p.current_range();
    let error = p.error(range, ParseErrorKind::VarInExpression);
    p.bump();
    error
}
