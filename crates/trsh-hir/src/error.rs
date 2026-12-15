//! What lowering reports: the mistakes name resolution finds.

use std::fmt;
use std::ops::Range;

use trsh_diag::DiagId;
use ustr::Ustr;

use crate::hir::{FileId, Namespace};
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
    /// A use of a `cmd` or `fn` above its definition in a `cmd`'s block.
    DefinedBelow { name: Ustr, namespace: Namespace },
    /// A second `cmd`, or a second `fn`, of one name in one place.
    DefinedTwice {
        name: Ustr,
        namespace: Namespace,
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
    /// An `extern` whose ABI is a string trsh doesn't know, in `file`.
    UnknownAbi { abi: Ustr, file: FileId },
    /// An `extern` whose ABI string isn't plain text, as `"$abi"`.
    AbiNotText,
    /// An `extern` without an ABI, which would declare a program on `PATH`.
    ExternWithoutAbi,
    /// A default of an `extern` declaration's parameter, which has no body to run it in.
    ExternDefault,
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
            Self::DefinedBelow { name, namespace } => defined_below(name, namespace),
            Self::DefinedTwice {
                name,
                namespace,
                place,
            } => defined_twice(name, namespace, place),
            Self::BoundTwice(name) => bound_twice(name),
            Self::NotAVariable(name, mutation) => not_a_variable(name, mutation),
            Self::SetOutsideFn(name, mutation) => set_outside_fn(name, mutation),
            Self::ShortFlagTwice(flag) => short_flag_twice(flag),
            Self::FlagRedefined(flag) => flag_redefined(flag),
            Self::FdTooLarge => fd_too_large(),
            Self::MissingMain => missing_main(),
            Self::FnMain => fn_main(),
            Self::BuiltinOutsidePrelude => builtin_outside_prelude(),
            Self::UnknownAbi { abi, file } => unknown_abi(abi, file),
            Self::AbiNotText => abi_not_text(),
            Self::ExternWithoutAbi => extern_without_abi(),
            Self::ExternDefault => extern_default(),
        };
        f.write_str(&message)
    }
}

fn undefined(name: Ustr) -> String {
    format!("`{name}` is not defined here: a name must be declared before it is used")
}

fn defined_below(name: Ustr, namespace: Namespace) -> String {
    let what = def_keyword(namespace);
    let message = format!(
        "`{name}` is defined below: a `{what}` in a `cmd` must be defined before it is used"
    );
    match namespace {
        Namespace::Value => message,
        Namespace::Command => format!("{message}; to run the program, write `env {name}`"),
    }
}

fn defined_twice(name: Ustr, namespace: Namespace, place: DefPlace) -> String {
    let what = def_keyword(namespace);
    let (here, rule) = match place {
        DefPlace::File => ("the script already defines", "at the top level"),
        DefPlace::Cmd => ("this `cmd` already defines", "in a `cmd`"),
    };
    format!("{here} a `{what}` named `{name}`: names must be unique {rule}")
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

fn unknown_abi(abi: Ustr, file: FileId) -> String {
    let rule = match file {
        FileId::Prelude => "the prelude's builtins must be declared `extern \"builtin\"`",
        FileId::Script => "define a `cmd` or `fn` instead",
    };
    format!("`\"{abi}\"` is not an ABI trsh supports: {rule}")
}

fn abi_not_text() -> String {
    "an ABI must be plain text, as `\"builtin\"`".to_owned()
}

fn extern_without_abi() -> String {
    "`extern` without an ABI, a program on `PATH`, is not supported yet: run the program by its name".to_owned()
}

fn extern_default() -> String {
    "a parameter of an `extern` declaration must not have a default".to_owned()
}

fn def_keyword(namespace: Namespace) -> &'static str {
    match namespace {
        Namespace::Value => "fn",
        Namespace::Command => "cmd",
    }
}

fn keyword(mutation: Mutation) -> &'static str {
    match mutation {
        Mutation::Set => "set",
        Mutation::Unset => "unset",
    }
}
