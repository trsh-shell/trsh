//! What lowering reports: the mistakes name resolution finds.

use std::fmt;
use std::ops::Range;

use trsh_diag::DiagId;
use trsh_syntax::quote;
use ustr::Ustr;

use crate::ids::LowerErrorIdx;

/// A lowering error, by its index in [`Lowered::errors`](crate::Lowered::errors).
pub type LowerErrorId = DiagId<LowerErrorIdx>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowerError {
    pub range: Range<u32>,
    pub kind: LowerErrorKind,
    /// Another span the error is about: the first definition of a name defined twice, the
    /// definition of a name used above it, the declaration of a variable a `fn` sets, or the
    /// parent's flag a subcommand redefines.
    pub related: Option<Range<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LowerErrorKind {
    /// A name in an expression, or a `$name`, that no variable or function in scope has.
    Undefined(Ustr),
    /// A `fn`'s name used as a value, not called: a function is not a value.
    FnNotCalled(Ustr),
    /// A call of a name that is a variable or a global, not a `fn`.
    NotAFn(Ustr, NotAFn),
    /// A `cmd`'s name in an expression, as a value or called: a `cmd` runs as a command.
    CmdInExpr(Ustr),
    /// A call of something other than a name, as `xs[0](1)`.
    CalleeNotAName,
    /// A use of a definition above it in a `cmd`'s block; `what` is what the definition is.
    DefinedBelow { name: Ustr, what: DefWhat },
    /// A second definition of one name, in one namespace, in one place; `first` is what the
    /// first one is.
    DefinedTwice {
        name: Ustr,
        first: DefWhat,
        place: DefPlace,
    },
    /// A signature or parameter list that binds a name twice, as `--dry-run` and `dry_run`.
    BoundTwice(Ustr),
    /// `set` or `unset` of something that isn't a variable.
    NotAVariable(Ustr, Mutation),
    /// `set` or `unset` in a `fn` of a variable declared outside it.
    SetOutsideFn(Ustr, Mutation),
    /// A signature that has a short flag twice, as `-v/--verbose -v/--version`.
    ShortFlagTwice(Ustr),
    /// A subcommand's flag, as `--verbose` or `-v`, that an enclosing `cmd` already has.
    FlagRedefined(Ustr),
    /// `N>` with an `N` past `u32`.
    FdTooLarge,
    /// A script with no `cmd main` and no `fn main`, reported at its start.
    MissingMain,
    /// A `fn main` in a script with no `cmd main`.
    FnMain,
    /// `extern "builtin"` outside the prelude.
    BuiltinOutsidePrelude,
    /// An `extern` whose ABI is a string trsh doesn't know.
    UnknownAbi(Ustr),
    /// An `extern` whose ABI string isn't plain text, as `"$abi"`.
    AbiNotText,
    /// An `extern` without an ABI, which would declare a program on `PATH`.
    ExternWithoutAbi,
}

/// What a name called is, if it is not a `fn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotAFn {
    Variable,
    /// An `extern … let`.
    Global,
}

/// What a definition is, as a message names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DefWhat {
    Cmd,
    Fn,
    /// An `extern … let`.
    Global,
}

/// Where definitions are: the only two places that hold them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DefPlace {
    /// The script's top level.
    File,
    /// A `cmd`'s block.
    Cmd,
}

/// Which statement changes a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mutation {
    Set,
    Unset,
}

impl fmt::Display for LowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl std::error::Error for LowerError {}

impl fmt::Display for LowerErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match *self {
            Self::Undefined(name) => undefined(name),
            Self::FnNotCalled(name) => fn_not_called(name),
            Self::NotAFn(name, what) => not_a_fn(name, what),
            Self::CmdInExpr(name) => cmd_in_expr(name),
            Self::CalleeNotAName => callee_not_a_name(),
            Self::DefinedBelow { name, what } => defined_below(name, what),
            Self::DefinedTwice { name, first, place } => defined_twice(name, first, place),
            Self::BoundTwice(name) => bound_twice(name),
            Self::NotAVariable(name, mutation) => not_a_variable(name, mutation),
            Self::SetOutsideFn(name, mutation) => set_outside_fn(name, mutation),
            Self::ShortFlagTwice(flag) => short_flag_twice(flag),
            Self::FlagRedefined(flag) => flag_redefined(flag),
            Self::FdTooLarge => fd_too_large(),
            Self::MissingMain => missing_main(),
            Self::FnMain => fn_main(),
            Self::BuiltinOutsidePrelude => builtin_outside_prelude(),
            Self::UnknownAbi(abi) => unknown_abi(abi),
            Self::AbiNotText => abi_not_text(),
            Self::ExternWithoutAbi => extern_without_abi(),
        };
        f.write_str(&message)
    }
}

fn undefined(name: Ustr) -> String {
    format!("`{name}` is not defined here: a name must be declared before it is used")
}

fn fn_not_called(name: Ustr) -> String {
    format!("`{name}` is a `fn` and must be called: a function is not a value")
}

fn not_a_fn(name: Ustr, what: NotAFn) -> String {
    let what = match what {
        NotAFn::Variable => "a variable",
        NotAFn::Global => "a `let` global",
    };
    format!("`{name}` is {what}, not a `fn`: only a `fn` can be called")
}

fn cmd_in_expr(name: Ustr) -> String {
    format!(
        "`{name}` is a `cmd`, which runs as a command, not in an expression: run it on a line of its own, or capture its output with `$({name} …)`"
    )
}

fn callee_not_a_name() -> String {
    "a call must name the `fn` it calls, as `f(x)`: a function is not a value".to_owned()
}

fn defined_below(name: Ustr, what: DefWhat) -> String {
    let message = format!(
        "`{name}` is defined below: {} in a `cmd` must be defined before it is used",
        def_what(what)
    );
    match what {
        DefWhat::Fn | DefWhat::Global => message,
        DefWhat::Cmd => format!("{message}; to run the program, write `env {name}`"),
    }
}

fn defined_twice(name: Ustr, first: DefWhat, place: DefPlace) -> String {
    let (here, rule) = match place {
        DefPlace::File => ("the script already defines", "at the top level"),
        DefPlace::Cmd => ("this `cmd` already defines", "in a `cmd`"),
    };
    format!(
        "{here} {} named `{name}`: names must be unique {rule}",
        def_what(first)
    )
}

fn bound_twice(name: Ustr) -> String {
    format!("`{name}` is already a parameter here: each parameter must bind a name of its own")
}

fn not_a_variable(name: Ustr, mutation: Mutation) -> String {
    format!(
        "`{}` must change a variable, and `{name}` is not one",
        keyword(mutation)
    )
}

fn set_outside_fn(name: Ustr, mutation: Mutation) -> String {
    format!(
        "a `fn` must not `{}` `{name}`, a variable declared outside it: return the new value, or use a `cmd`",
        keyword(mutation)
    )
}

fn short_flag_twice(flag: Ustr) -> String {
    format!("`{flag}` is already a short flag here: each short flag must name one parameter")
}

fn flag_redefined(flag: Ustr) -> String {
    format!(
        "an enclosing `cmd` already has the flag `{flag}`: a subcommand must not redefine its parent's flags"
    )
}

fn fd_too_large() -> String {
    format!("a file descriptor must be at most {}", u32::MAX)
}

fn missing_main() -> String {
    "a script must define `cmd main`, which runs it: its signature parses the script's arguments"
        .to_owned()
}

fn fn_main() -> String {
    "`main` must be a `cmd`, not a `fn`: `cmd main` runs the script, and its signature parses the script's arguments".to_owned()
}

fn builtin_outside_prelude() -> String {
    "only the prelude may declare `extern \"builtin\"`: define a `cmd` or `fn` instead".to_owned()
}

fn unknown_abi(abi: Ustr) -> String {
    format!(
        "`{}` is not an ABI trsh supports: the only one is `\"builtin\"`, for the prelude",
        quote(&abi)
    )
}

fn abi_not_text() -> String {
    "an ABI must be plain text, as `\"builtin\"`".to_owned()
}

fn extern_without_abi() -> String {
    "`extern` without an ABI, a program on `PATH`, is not supported yet: run the program by its name".to_owned()
}

fn def_what(what: DefWhat) -> &'static str {
    match what {
        DefWhat::Cmd => "a `cmd`",
        DefWhat::Fn => "a `fn`",
        DefWhat::Global => "a `let` global",
    }
}

fn keyword(mutation: Mutation) -> &'static str {
    match mutation {
        Mutation::Set => "set",
        Mutation::Unset => "unset",
    }
}
