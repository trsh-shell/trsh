//! The table of views: each node kind's parts, in order, and the enums over alternatives. See
//! the `macros` module for how it reads.

use trsh_parser::{NodeKind, SyntaxKind};

use super::macros::ast;
use super::support;
use super::tokens::{BinaryOp, LiteralToken, PrefixOp, RedirectOp};
use super::{Arity, AstNode, InvalidToken, Many, Part, Piece, PieceKinds, Required};
use crate::{SyntaxElement, SyntaxNode, SyntaxToken, TokenKind};

ast! {
    // Files, blocks and statements.

    /// A script: its definitions and `source` lines.
    struct SourceFile {
        items: Many<Item>,
    }

    /// A line at the top level: a `source`, or a definition.
    enum Item {
        Source(SourceStmt),
        Definition(Definition),
    }

    /// A definition: a `cmd`, a `fn` or an `extern` declaration.
    enum Definition {
        Cmd(CmdDef),
        Fn(FnDef),
        ExternCmd(ExternCmd),
        ExternFn(ExternFn),
        ExternLet(ExternLet),
    }

    /// An indented block in command world, a scope: its statements.
    struct Block {
        statements: Many<CmdStmt>,
    }

    /// A statement in command world: a line, or a compound statement's header line and its
    /// blocks.
    enum CmdStmt {
        Let(LetStmt),
        Set(SetStmt),
        Command(CommandStmt),
        If(IfStmt),
        For(ForStmt),
        While(WhileStmt),
        Return(ReturnStmt),
        Break(BreakStmt),
        Continue(ContinueStmt),
        Cmd(CmdDef),
        Fn(FnDef),
        Default(DefaultBlock),
        ExternCmd(ExternCmd),
        ExternFn(ExternFn),
        ExternLet(ExternLet),
    }

    /// `source path`: brings the top-level definitions of the file at `path`, relative to this
    /// file's directory, into scope.
    struct SourceStmt {
        /// A word written out: plain text and strings, with no expansion.
        path: Required<Word>,
    }

    /// `let name = value`: declares a variable.
    struct LetStmt {
        /// The variable it declares.
        name: Required<Name>,
        value: Required<Expr>,
    }

    /// `set place = value`: changes a variable, or a field or element of one.
    struct SetStmt {
        place: Required<Place>,
        value: Required<Expr>,
    }

    /// `place = value`, in a `fn`: changes a variable, or a field or element of one.
    struct AssignStmt {
        place: Required<Place>,
        value: Required<Expr>,
    }

    /// A line that is a command line.
    struct CommandStmt {
        chain: FallbackChain,
    }

    /// `if condition` and its block, then `elif` clauses and an `else` clause.
    struct IfStmt {
        condition: Required<Expr>,
        block: Required<Block>,
        elif_clauses: Many<ElifClause>,
        else_clause: Option<ElseClause>,
    }

    /// `elif condition` and its block.
    struct ElifClause {
        condition: Required<Expr>,
        block: Required<Block>,
    }

    /// `else` and its block.
    struct ElseClause {
        block: Required<Block>,
    }

    /// `for name in iterable` and its block. The loop variable is local to the loop.
    struct ForStmt {
        /// The loop variable.
        name: Required<Name>,
        iterable: Required<Expr>,
        block: Required<Block>,
    }

    /// `while condition` and its block.
    struct WhileStmt {
        condition: Required<Expr>,
        block: Required<Block>,
    }

    /// `return`, or `return value`.
    struct ReturnStmt {
        /// The value, if the line goes on after `return`.
        value: Option<Required<Expr>>,
    }

    /// `break`: leaves the innermost loop, a `for` or `while`.
    struct BreakStmt {}

    /// `continue`: goes on with the innermost loop's next pass.
    struct ContinueStmt {}

    /// What `set` changes: a variable, then `.field` and `[index]` steps. It always
    /// holds a target of that shape: an invalid one is an `Error` node, and the place is
    /// `Missing`. A `[start:end]` step has the shape too, but can't be set, which lowering
    /// reports.
    struct Place {
        target: PlaceTarget,
    }

    /// A place: a variable, or a field or element of a place.
    enum PlaceTarget {
        Name(NameRef),
        /// `$name`, which is reported: a place starts with a bare name.
        Var(VarRef),
        Field(FieldPlace),
        Index(IndexPlace),
        /// `base[start:end]`, which can't be set.
        Slice(SlicePlace),
    }

    /// `base.field` in a place.
    struct FieldPlace {
        base: PlaceTarget,
        field: Required<token(Ident)>,
    }

    /// `base[index]` in a place.
    struct IndexPlace {
        base: PlaceTarget,
        index: Required<Expr>,
    }

    /// `base[start:end]` in a place, which can't be set.
    struct SlicePlace {
        base: PlaceTarget,
        start: Option<Expr>,
        end: Option<SliceEnd>,
    }

    /// A name a statement or parameter binds: of `let`, `for`, `fn`, a parameter, a
    /// comprehension's `for`.
    struct Name {
        /// An `Ident`, or a `Var` such as `$x`, which is reported: a binding takes a bare name.
        name: token(Ident | Var),
    }

    // Definitions.

    /// `cmd name signature` and its block: defines a command.
    struct CmdDef {
        name: Required<CmdName>,
        signature: Signature,
        /// The body. Nested `cmd`s in it are subcommands.
        block: Required<Block>,
    }

    /// The name of a `cmd`, which may contain dashes, as `deploy-prod`.
    struct CmdName {
        name: token(SigName),
    }

    /// `fn name(params)` and its body: defines a function, which gives the body's value.
    struct FnDef {
        name: Required<Name>,
        params: Required<ParamList>,
        /// A `BlockExpr` under the line, or the expression after `=` on it.
        body: Required<Expr>,
    }

    /// `default` and its block: what a `cmd` runs when no subcommand is given.
    struct DefaultBlock {
        block: Required<Block>,
    }

    /// `extern "abi" cmd name signature`: declares a command defined elsewhere, which the ABI
    /// says how to run.
    struct ExternCmd {
        abi: Option<Abi>,
        name: Required<CmdName>,
        signature: Signature,
    }

    /// `extern "abi" fn name(params)`: declares a function defined elsewhere.
    struct ExternFn {
        abi: Option<Abi>,
        name: Required<Name>,
        params: Required<ParamList>,
    }

    /// `extern "abi" let name`: declares a value defined elsewhere.
    struct ExternLet {
        abi: Option<Abi>,
        name: Required<Name>,
    }

    /// An `extern` declaration's ABI, which says where what it declares is defined, as
    /// `"builtin"`.
    enum Abi {
        DqString(DqString),
        SqString(SqString),
    }

    /// The words of a `cmd` line after the name, a CLI definition: its parameters.
    struct Signature {
        params: Many<SigParam>,
    }

    /// A parameter of a signature.
    enum SigParam {
        Positional(PositionalParam),
        Rest(RestParam),
        Switch(SwitchParam),
        Valued(OptionParam),
    }

    /// `stage`: a required positional, bound as a string.
    struct PositionalParam {
        name: token(SigName),
    }

    /// `...hosts`: the remaining positionals, bound as a list.
    struct RestParam {
        /// The name. If something else follows the `...`, it is an invalid token, reported by
        /// the lexer, and the name is `Missing` for that error.
        name: Required<token(SigName)>,
    }

    /// `--dry` or `-v/--verbose`: a switch, bound as a bool.
    struct SwitchParam {
        /// The short alias, `-v`.
        short: Option<token(ShortFlag)>,
        /// The long flag, `--verbose`, after which the switch is named. `Missing` after a `/`
        /// with none, and for a short flag alone, which is reported.
        long: Required<token(LongFlag)>,
    }

    /// `--region=us-east-1`: an option with a default, bound as a string, or as a number if
    /// the default is one.
    struct OptionParam {
        /// The short alias, `-r`.
        short: Option<token(ShortFlag)>,
        /// The long flag, `--region`, after which the option is named. `Missing` for a short
        /// flag alone, which is reported. Never missing after a `/`: the lexer makes `-r/=1` one
        /// invalid token.
        long: Required<token(LongFlag)>,
        /// The default's parts; `None` for `--sep=`, whose default is the empty string.
        default: Option<WordParts>,
    }

    /// `(users, min_age = 18)`: a function's parameters.
    struct ParamList {
        params: Many<Param>,
    }

    /// A function's parameter: a name, and a default after `=`.
    struct Param {
        name: Required<Name>,
        default: Option<Required<Expr>> begun by Eq,
    }

    // Commands.

    /// A command line: pipelines joined by `||`, each run if the one before it fails. It is
    /// always there around a single pipeline too.
    struct FallbackChain {
        /// One or more.
        pipelines: Many<Pipeline>,
    }

    /// Commands joined by `|`, each stage's stdout piped to the next's stdin.
    struct Pipeline {
        /// One or more.
        commands: Many<Command>,
    }

    /// A command: environment assignments, its head, then its arguments.
    struct Command {
        /// `NAME=value` before the head, for this command only.
        env_assigns: Many<EnvAssign>,
        /// Redirects before the head, which are reported: redirects belong after it.
        misplaced_redirects: Many<Redirect>,
        head: Required<CommandHead>,
        args: Many<CommandArg>,
    }

    /// A command's head: what it runs, its first argument that isn't a redirect.
    struct CommandHead {
        arg: HeadArg,
    }

    /// What a command's head can be: any argument but a redirect.
    enum HeadArg {
        Word(Word),
        Expr(ExprArg),
        Spread(Spread),
    }

    /// A command's argument after its head.
    enum CommandArg {
        Word(Word),
        Expr(ExprArg),
        Spread(Spread),
        Redirect(Redirect),
    }

    /// `NAME=value` before a command, which sets an environment variable for it.
    struct EnvAssign {
        name: token(EnvName),
        /// The value's parts; `None` for `NAME=`, the empty string.
        value: Option<WordParts>,
    }

    /// A whole blank-separated word of a command, as its parts: plain text, variables,
    /// strings and interpolations.
    struct Word {
        /// One or more.
        parts: Many<WordPart>,
    }

    /// Parts inside a whole word: an environment assignment's value, an option's default,
    /// what `...` spreads.
    struct WordParts {
        /// One or more.
        parts: Many<WordPart>,
    }

    /// A part of a word.
    enum WordPart {
        /// Plain text.
        Text(token(WordText)),
        /// `$name`, a variable.
        Var(token(Var)),
        DqString(DqString),
        SqString(SqString),
        /// `$(…)`, a command's stdout.
        Subst(CommandSubst),
        /// `${…}`, an expression's value.
        Interp(Interp),
        /// An invalid token the lexer reported, as the `(1)` of `report(1).pdf`.
        Invalid(InvalidToken),
    }

    /// `(expr)` as a whole argument: the expression's value, as one argument.
    struct ExprArg {
        paren: ParenExpr,
    }

    /// `...$xs` or `...(expr)`: a list, spread into one argument per element.
    struct Spread {
        operand: SpreadOperand,
    }

    /// What `...` spreads.
    enum SpreadOperand {
        Parts(WordParts),
        Paren(ParenExpr),
    }

    /// A redirect: its operator and its target.
    struct Redirect {
        op: RedirectOp,
        /// The file or value; `None` for `N>&M`, which has none.
        target: Option<Required<RedirectTarget>>
            begun by RedirectOut | RedirectAppend | RedirectIn | HereString | RedirectAll
                | FdRedirectOut | FdRedirectAppend,
    }

    /// A redirect's target: a whole word, but not a spread.
    enum RedirectTarget {
        Word(Word),
        Expr(ExprArg),
    }

    /// `$(command line)`: runs it and yields its stdout, one trailing newline removed.
    struct CommandSubst {
        chain: Required<FallbackChain>,
    }

    /// `${expr}` in a word or string: the expression's value, interpolated.
    struct Interp {
        expr: Required<Expr>,
    }

    /// `"…"`: a string with interpolation.
    struct DqString {
        parts: Many<StringPart>,
    }

    /// A part of a double-quoted string.
    enum StringPart {
        Text(token(StrText)),
        /// `\n`, `\t`, `\\`, `\"`, `\$`, or `\` and a line break, which joins the lines and
        /// stands for nothing: [`unescape`](crate::unescape) decodes it. An invalid escape is
        /// an `Invalid` part.
        Escape(token(Escape)),
        /// `$name`, a variable.
        Var(token(Var)),
        /// `$(…)`, a command's stdout.
        Subst(CommandSubst),
        /// `${…}`, an expression's value.
        Interp(Interp),
        /// An invalid token the lexer reported.
        Invalid(InvalidToken),
    }

    /// `'…'`: a raw string.
    struct SqString {
        /// The text; `None` for `''`.
        text: Option<token(StrText)>,
    }

    // Expression world: a `fn`'s block.

    /// An indented block in a `fn`, a scope: its statements and expression lines. Its value is
    /// its last line's, which must be an expression.
    struct BlockExpr {
        statements: Many<FnStmt>,
    }

    /// A statement in a `fn`: a line, or a compound statement's header line and its blocks.
    enum FnStmt {
        Let(LetStmt),
        Assign(AssignStmt),
        For(FnForStmt),
        While(FnWhileStmt),
        Break(BreakStmt),
        Continue(ContinueStmt),
        /// An expression, or an indented `if`: the block's value if it is the last line, else
        /// a statement whose value is dropped.
        Expr(ExprLine),
    }

    /// `for name in iterable` and its block, in a `fn`.
    struct FnForStmt {
        name: Required<Name>,
        iterable: Required<Expr>,
        block: Required<BlockExpr>,
    }

    /// `while condition` and its block, in a `fn`.
    struct FnWhileStmt {
        condition: Required<Expr>,
        block: Required<BlockExpr>,
    }

    /// A line that is an expression: an expression, or an indented `if`.
    struct ExprLine {
        expr: Expr,
    }

    /// `if condition` and its block, then `elif` blocks and an `else` block if it has one: as
    /// a statement, runs the block whose condition holds first; as the last line of a block,
    /// gives its value, and must have an `else` block.
    struct IfBlockExpr {
        condition: Required<Expr>,
        block: Required<BlockExpr>,
        elif_blocks: Many<ElifBlock>,
        else_block: Option<ElseBlock>,
    }

    /// `elif condition` and its block, in an indented `if` expression.
    struct ElifBlock {
        condition: Required<Expr>,
        block: Required<BlockExpr>,
    }

    /// `else` and its block, in an indented `if` expression.
    struct ElseBlock {
        block: Required<BlockExpr>,
    }

    // Expressions.

    /// An expression.
    enum Expr {
        Literal(Literal),
        /// A bare name: a variable or a function.
        Name(NameRef),
        /// `$name`, which is reported: names are bare in an expression.
        Var(VarRef),
        DqString(DqString),
        SqString(SqString),
        /// `$(…)`, a command's stdout.
        Subst(CommandSubst),
        Paren(ParenExpr),
        List(ListExpr),
        ListComp(ListComp),
        Map(MapExpr),
        If(IfExpr),
        /// An indented block in a `fn`.
        Block(BlockExpr),
        /// An indented `if` expression, in a `fn`.
        IfBlock(IfBlockExpr),
        Prefix(PrefixExpr),
        Binary(BinaryExpr),
        Fallback(FallbackExpr),
        Field(FieldExpr),
        Index(IndexExpr),
        Slice(SliceExpr),
        Call(CallExpr),
    }

    /// A number, `true`, `false` or `null`.
    struct Literal {
        token: LiteralToken,
    }

    /// A bare name in an expression: a variable or a function.
    struct NameRef {
        name: token(Ident),
    }

    /// `$name` in an expression, which is reported: names are bare there. Kept so that what
    /// it names is still known; it stands for its error, which
    /// [`emitted`](VarRef::emitted) gives.
    struct VarRef {
        name: token(Var),
    }

    /// `(expr)`
    struct ParenExpr {
        expr: Required<Expr>,
    }

    /// `[a, b]`
    struct ListExpr {
        elements: Many<Required<Expr>>,
    }

    /// `[element for name in iterable if condition]`
    struct ListComp {
        element: Required<Expr>,
        /// `for` and `if` clauses, in order; the first is a `for`.
        clauses: Many<CompClause>,
    }

    /// A comprehension's clause.
    enum CompClause {
        For(CompFor),
        If(CompIf),
    }

    /// `for name in iterable` in a comprehension.
    struct CompFor {
        name: Required<Name>,
        iterable: Required<Expr>,
    }

    /// `if condition` in a comprehension.
    struct CompIf {
        condition: Required<Expr>,
    }

    /// `{key: value, …}`
    struct MapExpr {
        entries: Many<MapEntry>,
    }

    /// `key: value` in a map.
    struct MapEntry {
        key: Required<MapKey>,
        value: Required<Expr>,
    }

    /// A map's key: a bare name, taken literally, or a string.
    struct MapKey {
        kind: MapKeyKind,
    }

    /// What a map's key is written as.
    enum MapKeyKind {
        /// A bare name, taken literally: `{host: …}` has the key `"host"`.
        Bare(token(Ident)),
        DqString(DqString),
        SqString(SqString),
    }

    /// `if condition then a else b`
    struct IfExpr {
        condition: Required<Expr>,
        then_branch: ThenBranch,
        else_branch: Required<ElseBranch>,
    }

    /// `then value` in an `if` expression.
    struct ThenBranch {
        value: Required<Expr>,
    }

    /// `else value` in an `if` expression. `else if …` is an `IfExpr` here.
    struct ElseBranch {
        value: Required<Expr>,
    }

    /// `not x` or `-x`.
    struct PrefixExpr {
        op: PrefixOp,
        operand: Required<Expr>,
    }

    /// `lhs op rhs`, for every binary operator but `||`.
    struct BinaryExpr {
        lhs: Expr,
        op: BinaryOp,
        rhs: Required<Expr>,
    }

    /// `value || fallback`: `fallback` if evaluating `value` fails.
    struct FallbackExpr {
        value: Expr,
        fallback: Required<Expr>,
    }

    /// `base.field`
    struct FieldExpr {
        base: Expr,
        field: Required<token(Ident)>,
    }

    /// `base[index]`
    struct IndexExpr {
        base: Expr,
        index: Required<Expr>,
    }

    /// `base[start:end]`, either end left out or not.
    struct SliceExpr {
        base: Expr,
        /// The start, if written: an expression, never `Missing`.
        start: Option<Expr>,
        end: Option<SliceEnd>,
    }

    /// A slice's end, after its `:`.
    struct SliceEnd {
        value: Required<Expr>,
    }

    /// `callee(args)`: a function call.
    struct CallExpr {
        callee: Expr,
        args: ArgList,
    }

    /// `(a, b, name = c)`: a call's arguments, positional ones first.
    struct ArgList {
        args: Many<Required<CallArg>>,
    }

    /// A call's argument.
    enum CallArg {
        Named(NamedArg),
        Positional(Expr),
    }

    /// `name = value` in a call.
    struct NamedArg {
        name: ParamRef,
        value: Required<Expr>,
    }

    /// A named argument's name: it refers to a parameter of the function called, not to a
    /// variable in scope as a [`NameRef`] does.
    struct ParamRef {
        name: token(Ident),
    }
}
