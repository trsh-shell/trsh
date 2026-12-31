//! The HIR's types: definitions, bindings, and the bodies that hold commands, expressions
//! and invocations.

use std::collections::HashMap;

use index_vec::IndexVec;
use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{BinaryOpKind, PrefixOpKind};
use trsh_syntax::starts_flag;
use ustr::Ustr;

use crate::ids::{
    ArgId, BindingId, BodyId, CommandId, CommandScopeId, DefId, ExprId, FileId, InvocationId,
    LocalDefId, ParamIdx, PlaceId, StmtId,
};

/// The definitions, bindings and bodies of one file. Its top level holds only definitions,
/// those with no parent, in the order of their ids.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub id: FileId,
    pub defs: IndexVec<LocalDefId, Def>,
    pub bindings: IndexVec<BindingId, Binding>,
    /// Every body, each after the bodies nested in it.
    pub bodies: IndexVec<BodyId, Body>,
}

impl File {
    /// The id of its definition at `local`.
    pub fn def_id(&self, local: LocalDefId) -> DefId {
        DefId {
            file: self.id,
            local,
        }
    }
}

/// The two namespaces names are looked up in. An invocation's head is looked up among
/// commands; a name in an expression, or a `$name`, among values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Namespace {
    /// Variables and functions.
    Value,
    /// `cmd`s; a command found in neither is an external program.
    Command,
}

/// A `cmd` or `fn`, or a global of the prelude: defined in its file, or declared `extern`.
#[derive(Debug, Clone, PartialEq)]
pub struct Def {
    /// The name, as written: a `cmd`'s keeps its dashes, as `deploy-prod`.
    pub name: Result<Ustr, ErrorEmitted>,
    pub kind: DefKind,
    /// The `cmd` whose block holds this one; `None` at the top level.
    pub parent: Option<DefId>,
    /// The definitions whose parent this one is, in the order they are defined. A `cmd`'s
    /// `cmd`s are its subcommands.
    pub children: Box<[DefId]>,
    /// Its body, which holds its defaults and the code its kind names.
    pub body: BodyId,
    /// The variables declared outside the definition that its own body, nested definitions
    /// aside, reads or sets, each once per access, in the order they are declared.
    pub captures: Box<[Capture]>,
    /// The variables declared outside the definition that must be declared before it is used, in
    /// the order they are: those it captures, and those the definitions it uses need. A head
    /// known only when it runs may name a `cmd` that needs others.
    pub needs: Box<[NeededVar]>,
    /// The error reported if its block already defines its name in its namespace. Such a
    /// duplicate is lowered, but never in scope.
    pub duplicate: Option<ErrorEmitted>,
}

impl Def {
    /// Whether a `cmd` is defined in this one, a definition of `file`.
    pub fn subcommands(&self, file: &File) -> Subcommands {
        let is_cmd = |child: &DefId| matches!(file.defs[child.local].kind, DefKind::Cmd { .. });
        if self.children.iter().any(is_cmd) {
            Subcommands::Some
        } else {
            Subcommands::None
        }
    }
}

/// Whether `cmd`s are defined in a `cmd`, so that an argument past its last parameter may name
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subcommands {
    None,
    Some,
}

/// What a definition is, and its code, in its body.
#[derive(Debug, Clone, PartialEq)]
pub enum DefKind {
    /// A `cmd`: its signature, whose defaults are in its body, and what it runs.
    Cmd { signature: Signature, code: CmdCode },
    /// A `fn`: its parameters, whose defaults are in its body, and what gives its value.
    Fn {
        params: Result<Box<[Param]>, ErrorEmitted>,
        code: FnCode,
    },
    /// A variable declared `extern … let`, as the prelude's `env`, which `set` can change
    /// outside a `fn`: what its ABI says holds it.
    Global { abi: Result<Abi, ErrorEmitted> },
}

impl DefKind {
    pub fn namespace(&self) -> Namespace {
        match self {
            DefKind::Cmd { .. } => Namespace::Command,
            DefKind::Fn { .. } | DefKind::Global { .. } => Namespace::Value,
        }
    }

    /// The ABI of an `extern` declaration, whose body holds only its defaults; `None` for a
    /// definition with code of its own.
    pub fn abi(&self) -> Option<Result<Abi, ErrorEmitted>> {
        match self {
            DefKind::Cmd {
                code: CmdCode::Extern(abi),
                ..
            }
            | DefKind::Fn {
                code: FnCode::Extern(abi),
                ..
            }
            | DefKind::Global { abi } => Some(*abi),
            DefKind::Cmd {
                code: CmdCode::Block(_),
                ..
            }
            | DefKind::Fn {
                code: FnCode::Expr(_),
                ..
            } => None,
        }
    }
}

/// What a `cmd` runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CmdCode {
    /// Its block.
    Block(Result<Block, ErrorEmitted>),
    /// What its ABI says, as an `extern` declaration.
    Extern(Result<Abi, ErrorEmitted>),
}

/// What gives a `fn`'s value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FnCode {
    /// Its body, the expression whose value it gives.
    Expr(ExprId),
    /// What its ABI says, as an `extern` declaration.
    Extern(Result<Abi, ErrorEmitted>),
}

/// What implements an `extern` declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Abi {
    /// The interpreter, as a prelude definition declared `extern "builtin"`.
    Builtin,
}

/// A variable a definition needs declared before it is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NeededVar {
    pub binding: BindingId,
    /// The definition that captures it: this one if it does, else one that it uses.
    pub captured_by: DefId,
}

/// A variable declared outside a definition that its body reads or sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Capture {
    pub binding: BindingId,
    pub access: Access,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Access {
    Read,
    /// By `set`, which only a `cmd` may do.
    Set,
}

/// A variable: what a `let`, a loop, a comprehension or a parameter declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Binding {
    /// The name it is bound as: a flag's `--dry-run` binds `dry_run`.
    pub name: Ustr,
    pub kind: BindingKind,
    /// The definition it is declared in.
    pub def: DefId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BindingKind {
    Let,
    For,
    Comprehension,
    /// A `fn`'s parameter.
    Param,
    /// A signature's positional, rest positional, switch or option.
    SigParam,
}

/// What a body is, and what it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyKind {
    /// A definition's body, which holds its defaults too, and the code its kind names.
    Def { def: DefId },
    /// A `default` block, in a definition.
    Default {
        def: DefId,
        block: Result<Block, ErrorEmitted>,
    },
}

/// Code that runs as one unit, with its own arenas: a definition's body, its defaults among
/// it, or a `default` block. Its commands, expressions, invocations, arguments and places are
/// indices into them, and only into them. An `extern`'s body has no commands.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub kind: BodyKind,
    pub commands: IndexVec<CommandId, Command>,
    pub stmts: IndexVec<StmtId, Stmt>,
    pub exprs: IndexVec<ExprId, Expr>,
    pub invocations: IndexVec<InvocationId, Invocation>,
    pub args: IndexVec<ArgId, Arg>,
    pub places: IndexVec<PlaceId, Place>,
    pub command_scopes: IndexVec<CommandScopeId, CommandScope>,
    /// For each call whose arguments match its `fn`'s parameters, the parameter each argument
    /// passes, in the order of the arguments. A call with a mistake in its arguments, or of a
    /// `fn` whose parameters hold an error, has none: either was reported.
    pub call_params: HashMap<ExprId, Box<[ParamIdx]>>,
}

/// An indented block's commands, or the script's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub commands: Box<[CommandId]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Let {
        binding: Result<BindingId, ErrorEmitted>,
        value: ExprId,
    },
    Set {
        place: Result<PlaceId, ErrorEmitted>,
        value: ExprId,
    },
    Run(FallbackChain),
    /// `if`, then `elif`s: one branch each, in order.
    If {
        branches: Box<[Branch<Block>]>,
        else_block: Option<Result<Block, ErrorEmitted>>,
    },
    For {
        binding: Result<BindingId, ErrorEmitted>,
        iterable: ExprId,
        block: Result<Block, ErrorEmitted>,
    },
    While {
        condition: ExprId,
        block: Result<Block, ErrorEmitted>,
    },
    Return(Option<ExprId>),
    /// `break` or `continue`, which jumps in the innermost `for` or `while` loop around it.
    Jump(Result<Jump, ErrorEmitted>),
    /// A `cmd` or `fn`, in its block's scope from here on.
    Def(DefId),
    /// `default` and its body.
    Default(BodyId),
}

/// A command that jumps within a loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Jump {
    /// Leaves the loop.
    Break,
    /// Goes on with the loop's next pass.
    Continue,
}

impl Jump {
    pub fn keyword(self) -> &'static str {
        match self {
            Jump::Break => "break",
            Jump::Continue => "continue",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch<B> {
    pub condition: ExprId,
    pub block: Result<B, ErrorEmitted>,
}

/// The statements of a block in a `fn` that gives no value: a branch of an `if` statement,
/// or a loop's block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtBlock {
    pub stmts: Box<[StmtId]>,
}

/// A statement in a `fn`. It changes only the `fn`'s own variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Let {
        binding: Result<BindingId, ErrorEmitted>,
        value: ExprId,
    },
    /// `place = value`: assigns to a variable the `fn` declares, or a field or index of one.
    Assign {
        place: Result<PlaceId, ErrorEmitted>,
        value: ExprId,
    },
    /// `if`, then `elif`s: one branch each, in order. Its value, if it has one, is dropped.
    If {
        branches: Box<[Branch<StmtBlock>]>,
        else_block: Option<Result<StmtBlock, ErrorEmitted>>,
    },
    For {
        binding: Result<BindingId, ErrorEmitted>,
        iterable: ExprId,
        block: Result<StmtBlock, ErrorEmitted>,
    },
    While {
        condition: ExprId,
        block: Result<StmtBlock, ErrorEmitted>,
    },
    /// `break` or `continue`, which jumps in the innermost `for` or `while` loop around it.
    Jump(Result<Jump, ErrorEmitted>),
    /// An expression whose value is dropped, as `print(x)`.
    Expr(ExprId),
}

/// A `cmd`'s parameters, as they are written and in that order: a whole description of its
/// command line. Calls are matched to the [`CmdParams`](crate::CmdParams) made from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub params: Box<[SigParam]>,
    /// The first syntax error in it, if any: `params` may then lack some that were written.
    pub syntax_error: Option<ErrorEmitted>,
}

/// A `cmd`'s parameter. A name its signature already binds, or a flag its signature or an
/// enclosing `cmd` already has, is an error where it is written, and binds nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigParam {
    /// `stage`, `times:num`
    Positional {
        name: Result<SigName, ErrorEmitted>,
        /// `None` if it is written with none, for a string.
        ty: Option<Result<ItemType, ErrorEmitted>>,
    },
    /// `...hosts`, `...ports:num`
    Rest {
        name: Result<SigName, ErrorEmitted>,
        /// The type of each item. `None` if it is written with none, for strings.
        ty: Option<Result<ItemType, ErrorEmitted>>,
    },
    /// `-v/--verbose`
    Switch {
        short: Option<Result<Ustr, ErrorEmitted>>,
        long: Result<SigName, ErrorEmitted>,
    },
    /// `-r/--region=us-east-1`, `--retries:num=3`, `--token:str`, `--tag?:str`: written with a
    /// type, a default or both.
    Option {
        short: Option<Result<Ustr, ErrorEmitted>>,
        long: Result<SigName, ErrorEmitted>,
        /// `None` if it is written with none, for a string.
        ty: Option<Result<ParamType, ErrorEmitted>>,
        need: Need,
        /// `None` if it is written with none. The default of `--sep=` is a word of no parts,
        /// the empty string.
        default: Option<Word>,
    },
}

/// Whether a call must pass an option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Need {
    Required,
    /// It has a `?`, a default or a list type. Not passed, it is its default if it has one, else
    /// `[]` for a list type, else null.
    Optional,
}

/// The type of one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemType {
    /// `str`
    Str,
    /// `num`
    Num,
}

impl ItemType {
    /// Its name, as a signature has it.
    pub fn name(self) -> &'static str {
        match self {
            ItemType::Str => "str",
            ItemType::Num => "num",
        }
    }
}

/// An option's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParamType {
    /// `num`: the option is passed at most once.
    One(ItemType),
    /// `[num]`: the option is passed any number of times, an item each.
    List(ItemType),
}

/// A signature's name as written, as `--dry-run`, and the variable it binds, `dry_run`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SigName {
    pub spelling: Ustr,
    pub binding: BindingId,
}

/// A `fn`'s parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Param {
    pub binding: Result<BindingId, ErrorEmitted>,
    pub default: Option<ExprId>,
}

/// What an assignment changes, with `set` or without.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// A variable, or a settable global of the prelude.
    Root(PlaceRoot),
    Field {
        base: PlaceId,
        field: Result<Ustr, ErrorEmitted>,
    },
    Index {
        base: PlaceId,
        index: ExprId,
    },
    /// `base[start:end]`, which `set` can't change: `error` says so. Its parts are lowered all
    /// the same, so that the names in them resolve.
    Slice {
        base: PlaceId,
        start: Option<ExprId>,
        end: Option<ExprId>,
        error: ErrorEmitted,
    },
    /// An expression that isn't a variable, a field or an index, which can't be assigned to:
    /// `error` says so. It is lowered all the same, so that the names in it resolve.
    Invalid {
        expr: ExprId,
        error: ErrorEmitted,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaceRoot {
    Local(BindingId),
    Global(DefId),
    Err(ErrorEmitted),
}

/// Pipelines joined by `||`: each runs if the one before it fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackChain {
    /// One or more.
    pub pipelines: Box<[Pipeline]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pipeline {
    /// One or more.
    pub invocations: Box<[InvocationId]>,
    /// The pipe after each invocation but the last, into the next: one fewer than
    /// `invocations`.
    pub pipes: Box<[Pipe]>,
}

/// What a pipe between two invocations carries into the next one's stdin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pipe {
    /// `|`: stdout.
    Out,
    /// `&|`: stdout and stderr.
    All,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub env_assigns: Box<[EnvAssign]>,
    pub head: Result<Head, ErrorEmitted>,
    /// The arguments after the head, redirects aside.
    pub args: Box<[ArgId]>,
    /// Every redirect, in source order, those misplaced before the head included.
    pub redirects: Box<[Redirect]>,
}

/// `NAME=value` before an invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvAssign {
    pub name: Ustr,
    /// `None` for `NAME=`, the empty string.
    pub value: Option<Word>,
}

/// An invocation's head: the argument, and what it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Head {
    pub arg: ArgId,
    pub target: HeadTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeadTarget {
    /// A head of plain text, looked up among commands.
    Named(CommandRes),
    /// Any other head, as `$cmd` or `...$argv`, known only when it runs. It is looked up then,
    /// as a head of plain text is when it is lowered, among the commands in scope at it.
    Dynamic(CommandScopeId),
}

/// The commands in scope at a head known only when it runs, by name. Any other name is a
/// program on `PATH`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandScope {
    pub names: HashMap<Ustr, DefId>,
}

impl CommandScope {
    /// The definition the command `name` is here, if it is not a program on `PATH`.
    pub fn get(&self, name: &str) -> Option<DefId> {
        Ustr::from_existing(name).and_then(|name| self.names.get(&name).copied())
    }
}

/// What a command's name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandRes {
    Def(DefId),
    /// Not a definition in scope: a program found on `PATH` when it runs.
    External(Ustr),
    /// A name that can't be resolved.
    Err(ErrorEmitted),
}

/// What a name in an expression, or a `$name`, is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueRes {
    Local(BindingId),
    Def(DefId),
}

/// An invocation's argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Word(Word),
    /// `(expr)`
    Expr(ExprId),
    /// `...$xs`, `...(expr)`
    Spread(Spread),
    /// `--exclude=...$xs`, `--exclude=...(expr)`: one `--exclude=item` for each item.
    FlagSpread {
        /// With its dashes.
        flag: Ustr,
        items: Spread,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spread {
    Word(Word),
    Expr(ExprId),
}

/// A word: its parts, quoted and not. One or more, but for an option's or environment
/// assignment's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub parts: Box<[WordPart]>,
}

impl Word {
    /// Whether it is written as a flag, as `-v` or `--region=$r`: it starts with an unquoted
    /// `--`, or `-` and a letter.
    pub fn is_flag(&self) -> bool {
        self.written_flag().is_some()
    }

    /// What it is as a flag, if it [is written as one](Word::is_flag).
    pub fn written_flag(&self) -> Option<WrittenFlag<'_>> {
        let (first, rest) = self.parts.split_first()?;
        let WordPart::Bare(text) = first else {
            return None;
        };
        if !starts_flag(text.as_bytes()) {
            return None;
        }
        Some(match text.split_once('=') {
            Some((name, value)) => WrittenFlag::Flag {
                name,
                value: Some(FlagValue { start: value, rest }),
            },
            None if !rest.is_empty() => WrittenFlag::NameNotFixed,
            None if &**text == "--" => WrittenFlag::End,
            None => WrittenFlag::Flag {
                name: text,
                value: None,
            },
        })
    }

    /// Its text, if that is fixed: it has no `$` part, quoted or not, and no error.
    pub fn fixed_text(&self) -> Option<String> {
        let mut text = String::new();
        push_fixed_text(&mut text, &self.parts)?;
        Some(text)
    }
}

/// A word written as a flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrittenFlag<'a> {
    /// `--`
    End,
    /// `-v`, `--region`, `--region=$r`
    Flag {
        /// With its dashes.
        name: &'a str,
        value: Option<FlagValue<'a>>,
    },
    /// A flag whose name isn't written out, as `--$name` or `--"dry"`.
    NameNotFixed,
}

/// What is after the `=` of a word written as a flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlagValue<'a> {
    /// The rest of the text the `=` is in.
    start: &'a str,
    rest: &'a [WordPart],
}

impl FlagValue<'_> {
    /// Its text, if that is fixed.
    pub fn fixed_text(self) -> Option<String> {
        let mut text = self.start.to_owned();
        push_fixed_text(&mut text, self.rest)?;
        Some(text)
    }

    /// The expression that is all of it, as in `--region=$region`.
    pub fn expr(self) -> Option<ExprId> {
        match self.rest {
            [WordPart::Expr(expr)] if self.start.is_empty() => Some(*expr),
            _ => None,
        }
    }
}

/// Adds the text of `parts` to `text`, if all of it is fixed.
fn push_fixed_text(text: &mut String, parts: &[WordPart]) -> Option<()> {
    for part in parts {
        match part {
            WordPart::Bare(bare) => text.push_str(bare),
            WordPart::String(parts) => {
                for part in parts {
                    match part {
                        StringPart::Text(part) => text.push_str(part),
                        StringPart::Expr(_) | StringPart::Err(_) => return None,
                    }
                }
            }
            WordPart::Expr(_) | WordPart::Err(_) => return None,
        }
    }
    Some(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordPart {
    /// Unquoted text.
    Bare(Box<str>),
    /// A string, `"…"` or `'…'`: its parts, as an [`Expr::String`]'s. `''` and `""` have none.
    String(Box<[StringPart]>),
    /// `$name`, `$(…)` or `${…}`, unquoted.
    Expr(ExprId),
    Err(ErrorEmitted),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Redirect {
    pub op: RedirectOp,
    /// `None` for `N>&M`, which has none.
    pub target: Option<Result<ArgId, ErrorEmitted>>,
}

/// A redirect's operator, with the file descriptors it names or implies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RedirectOp {
    /// `>`, `N>`
    Out(Fd),
    /// `>>`, `N>>`
    Append(Fd),
    /// `<`
    In,
    /// `<<<`
    HereString,
    /// `&>`
    All,
    /// `&>>`
    AllAppend,
    /// `N>&M`
    Dup { from: Fd, to: Fd },
}

impl RedirectOp {
    /// Whether its target names a file it opens: for `<<<` the target is the value fed, and
    /// `N>&M` has none.
    pub fn opens_file(self) -> bool {
        match self {
            RedirectOp::Out(_)
            | RedirectOp::Append(_)
            | RedirectOp::In
            | RedirectOp::All
            | RedirectOp::AllAppend => true,
            RedirectOp::HereString | RedirectOp::Dup { .. } => false,
        }
    }
}

/// A file descriptor a redirect names, as `2` in `2>`: one of the standard three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fd {
    /// 0
    Stdin,
    /// 1
    Stdout,
    /// 2
    Stderr,
    Err(ErrorEmitted),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Err(ErrorEmitted),
    Literal(Literal),
    /// A bare name, or a `$name` in an expression, a word or a string: a variable or a global,
    /// never a `fn`, which is only ever called.
    Name(ValueRes),
    /// A string, `"…"` or `'…'`.
    String(Box<[StringPart]>),
    /// `$(…)`
    Subst(Result<FallbackChain, ErrorEmitted>),
    List(Box<[ExprId]>),
    ListComp {
        element: ExprId,
        /// The first is a `for`.
        clauses: Box<[CompClause]>,
    },
    Map(Box<[MapEntry]>),
    /// A one-line `if` expression, or an indented one, whose branches are blocks: an `elif`
    /// is an `If` in the `else` branch.
    If {
        condition: ExprId,
        then_branch: ExprId,
        else_branch: ExprId,
    },
    /// An indented block in a `fn`: its statements, each `let` in scope in the lines after it,
    /// then the tail, its last line, whose value the block gives.
    Block {
        stmts: Box<[StmtId]>,
        tail: ExprId,
    },
    Prefix {
        op: PrefixOpKind,
        operand: ExprId,
    },
    Binary {
        lhs: ExprId,
        op: BinaryOp,
        rhs: ExprId,
    },
    /// `value || fallback`
    Fallback {
        value: ExprId,
        fallback: ExprId,
    },
    Field {
        base: ExprId,
        field: Result<Ustr, ErrorEmitted>,
    },
    Index {
        base: ExprId,
        index: ExprId,
    },
    /// `base[start:end]`; an end left out is `None`.
    Slice {
        base: ExprId,
        start: Option<ExprId>,
        end: Option<ExprId>,
    },
    /// `f(args)`: a call of the `fn` named `f`. A function is not a value, so a callee is
    /// always a `fn`'s name.
    Call {
        callee: Result<DefId, ErrorEmitted>,
        args: Box<[CallArg]>,
    },
    /// `return value`, or a bare `return`, whose value is `null`: leaves the `fn` whose code
    /// it is in. `allowed` is the error of one anywhere else, which still has its value.
    Return {
        value: Option<ExprId>,
        allowed: Result<(), ErrorEmitted>,
    },
}

impl Expr {
    /// The error this expression itself stands for, if it does: one reported where it is,
    /// not in an operand.
    pub fn own_error(&self) -> Option<ErrorEmitted> {
        match self {
            Expr::Err(error)
            | Expr::Subst(Err(error))
            | Expr::Field {
                field: Err(error), ..
            }
            | Expr::Call {
                callee: Err(error), ..
            }
            | Expr::Return {
                allowed: Err(error),
                ..
            } => Some(*error),
            Expr::Literal(_)
            | Expr::Name(_)
            | Expr::String(_)
            | Expr::Subst(Ok(_))
            | Expr::List(_)
            | Expr::ListComp { .. }
            | Expr::Map(_)
            | Expr::If { .. }
            | Expr::Block { .. }
            | Expr::Prefix { .. }
            | Expr::Binary { .. }
            | Expr::Fallback { .. }
            | Expr::Field { field: Ok(_), .. }
            | Expr::Index { .. }
            | Expr::Slice { .. }
            | Expr::Call { callee: Ok(_), .. }
            | Expr::Return {
                allowed: Ok(()), ..
            } => None,
        }
    }
}

/// A binary operator other than `||`, grouped by what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    Arith(ArithOp),
    Order(OrderOp),
    Eq(EqOp),
    In,
    Logic(LogicOp),
}

/// `+ - * / // %`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Rem,
}

/// `< <= > >=`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderOp {
    Lt,
    LtEq,
    Gt,
    GtEq,
}

/// `==` and `!=`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EqOp {
    Eq,
    NotEq,
}

/// `and` and `or`, which short-circuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogicOp {
    And,
    Or,
}

impl From<BinaryOpKind> for BinaryOp {
    fn from(kind: BinaryOpKind) -> BinaryOp {
        match kind {
            BinaryOpKind::Or => BinaryOp::Logic(LogicOp::Or),
            BinaryOpKind::And => BinaryOp::Logic(LogicOp::And),
            BinaryOpKind::Eq => BinaryOp::Eq(EqOp::Eq),
            BinaryOpKind::NotEq => BinaryOp::Eq(EqOp::NotEq),
            BinaryOpKind::Lt => BinaryOp::Order(OrderOp::Lt),
            BinaryOpKind::LtEq => BinaryOp::Order(OrderOp::LtEq),
            BinaryOpKind::Gt => BinaryOp::Order(OrderOp::Gt),
            BinaryOpKind::GtEq => BinaryOp::Order(OrderOp::GtEq),
            BinaryOpKind::In => BinaryOp::In,
            BinaryOpKind::Add => BinaryOp::Arith(ArithOp::Add),
            BinaryOpKind::Sub => BinaryOp::Arith(ArithOp::Sub),
            BinaryOpKind::Mul => BinaryOp::Arith(ArithOp::Mul),
            BinaryOpKind::Div => BinaryOp::Arith(ArithOp::Div),
            BinaryOpKind::FloorDiv => BinaryOp::Arith(ArithOp::FloorDiv),
            BinaryOpKind::Rem => BinaryOp::Arith(ArithOp::Rem),
        }
    }
}

impl BinaryOp {
    /// The operator as written.
    pub fn text(self) -> &'static str {
        match self {
            BinaryOp::Arith(op) => op.text(),
            BinaryOp::Order(op) => op.text(),
            BinaryOp::Eq(op) => op.text(),
            BinaryOp::In => "in",
            BinaryOp::Logic(op) => op.text(),
        }
    }
}

impl ArithOp {
    pub fn text(self) -> &'static str {
        match self {
            ArithOp::Add => "+",
            ArithOp::Sub => "-",
            ArithOp::Mul => "*",
            ArithOp::Div => "/",
            ArithOp::FloorDiv => "//",
            ArithOp::Rem => "%",
        }
    }
}

impl OrderOp {
    pub fn text(self) -> &'static str {
        match self {
            OrderOp::Lt => "<",
            OrderOp::LtEq => "<=",
            OrderOp::Gt => ">",
            OrderOp::GtEq => ">=",
        }
    }
}

impl EqOp {
    pub fn text(self) -> &'static str {
        match self {
            EqOp::Eq => "==",
            EqOp::NotEq => "!=",
        }
    }
}

impl LogicOp {
    pub fn text(self) -> &'static str {
        match self {
            LogicOp::And => "and",
            LogicOp::Or => "or",
        }
    }
}

/// A literal. An int is its value; a float is as written: how floats are represented is still
/// open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Literal {
    Int(i64),
    Float(Box<str>),
    Bool(bool),
    Null,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StringPart {
    /// Text, escapes decoded.
    Text(Box<str>),
    /// `$name`, `$(…)` or `${…}`.
    Expr(ExprId),
    Err(ErrorEmitted),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompClause {
    For {
        binding: Result<BindingId, ErrorEmitted>,
        iterable: ExprId,
    },
    If(ExprId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntry {
    /// The key's parts, as a string's: a bare key is one run of text.
    pub key: Result<Box<[StringPart]>, ErrorEmitted>,
    pub value: ExprId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallArg {
    Positional(ExprId),
    /// `name = value`: `name` is a parameter of the function called.
    Named {
        name: Ustr,
        value: ExprId,
    },
    /// An argument the parser couldn't read, or an error among the arguments: what it stands
    /// for isn't known. `value` is the expression of a positional argument after a named one,
    /// lowered all the same, so that the names in it resolve.
    Err {
        error: ErrorEmitted,
        value: Option<ExprId>,
    },
}
