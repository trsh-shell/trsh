use std::ffi::OsStr;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::{fmt, io};

use nix::sys::signal::Signal;

use trsh_hir::{ArithOp, DefWhat, FileId, LogicOp, LowerErrorKind, OrderOp};
use trsh_lexer::quote;
use trsh_syntax::ast::PrefixOpKind;
use ustr::Ustr;

use crate::pipeline::is_broken_pipe;
use crate::value::ValueKind;

/// An error while a script runs: what went wrong, and where.
#[derive(Debug)]
pub struct RuntimeError {
    pub kind: RuntimeErrorKind,
    pub span: Span,
    /// Another span that explains the error, as the definition it is about.
    pub related: Option<Span>,
    /// The calls it came out of, the innermost first.
    pub calls: Vec<CallSite>,
}

/// A call of a `cmd` or `fn` that an error came out of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSite {
    pub callee: Ustr,
    pub span: Span,
}

/// A span of a file's source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub file: FileId,
    pub range: Range<u32>,
}

#[derive(Debug)]
pub enum RuntimeErrorKind {
    /// Writing an invocation's output failed.
    Write(io::Error),
    /// Setting up a command's stdin, stdout and stderr failed, as making a pipe or copying a
    /// file descriptor can when the process has too many open.
    Stdio(io::Error),
    /// A command's argument whose value has no text an argument can hold.
    ArgKind(ValueKind),
    /// A value of `NAME=value` before an invocation that has no text a variable can hold.
    EnvValueKind(ValueKind),
    /// A head known only when it runs, a spread, whose list is empty.
    EmptyHead,
    /// A head known only when it runs whose value is neither a string nor bytes.
    HeadKind(ValueKind),
    /// A head known only when it runs that names a `cmd` which needs `variable`, not declared yet.
    CommandTooEarly {
        name: Ustr,
        variable: Ustr,
        /// The definition it uses that captures the variable, if it doesn't itself.
        through: Option<Ustr>,
    },
    /// A spread argument, `...$xs`, whose value is not a list.
    SpreadNotList(ValueKind),
    /// A redirect's target whose value has no text a path can hold.
    RedirectTargetKind(ValueKind),
    /// A redirect's target known only when it runs that is empty, which names no file.
    EmptyRedirectTarget,
    /// A head or a redirect's target that isn't valid UTF-8, which a program's or a file's name
    /// must be.
    NonUtf8Name(NameOf),
    /// A word of `echo`'s that isn't valid UTF-8, which `echo` writes only as text.
    NonUtf8Echo,
    /// Bytes formatted as text, as in `"$b"` or `print(b)`, that aren't valid UTF-8.
    NonUtf8Text,
    /// A here-string's value that is neither a list nor has text, as a map.
    HereStringKind(ValueKind),
    /// An item of a here-string's list that has no text, as a list.
    HereStringItemKind(ValueKind),
    /// A redirect's file that couldn't be opened.
    Open {
        path: Box<Path>,
        open: OpenFor,
        error: io::Error,
    },
    /// Two or more invocations of a pipeline that failed: their errors, in order.
    InvocationsFailed { invocations: Box<[RuntimeError]> },
    /// A `cmd` that returned an exit code other than 0.
    CmdFailed { cmd: Ustr, status: u8 },
    /// An external program that exited with a status other than 0.
    ProgramFailed { program: Box<OsStr>, status: i32 },
    /// Waiting for an external program to exit failed.
    Wait {
        program: Box<OsStr>,
        error: io::Error,
    },
    /// An external program that a signal killed.
    ProgramKilled { program: Box<OsStr>, signal: i32 },
    /// An external program that couldn't be started.
    Spawn {
        program: Box<OsStr>,
        error: SpawnError,
    },
    /// An operand of a kind its operator never takes, as in `-'a'` or `1 + true`.
    OperandKind { op: Operator, found: ValueKind },
    /// `+` on values of kinds it takes, but not together, as in `1 + 'a'`.
    JoinKinds { lhs: ValueKind, rhs: ValueKind },
    /// An ordering operator on two values, or on the first items of two lists that differ, that
    /// are not two numbers, two strings or two lists, as in `1 < 'a'` or `[1] < ['a']`.
    Unordered {
        op: OrderOp,
        lhs: ValueKind,
        rhs: ValueKind,
    },
    /// An operation on ints whose result does not fit in 64 bits.
    IntOverflow(Operator),
    /// `/`, `//` or `%` by zero.
    DivisionByZero(ArithOp),
    /// An `if`, `elif` or `while` condition that is not a bool.
    ConditionNotBool(ValueKind),
    /// A `for` loop over a value that is neither a list nor a map.
    NotIterable(ValueKind),
    /// A field of a value that is not a map.
    NoFields(ValueKind),
    /// An index into a value that is neither a list nor a map.
    NotIndexable(ValueKind),
    /// A list's index that is not a number.
    ListIndexNotInt(ValueKind),
    /// A list's index that is a float.
    ListIndexFloat,
    /// A map's index that is not a string.
    MapKeyNotString(ValueKind),
    /// A list's index past either end.
    IndexOutOfRange { index: i64, len: usize },
    /// A slice of a value that is neither a list nor a string.
    NotSliceable(ValueKind),
    /// A slice's start or end that is not a number.
    SliceBoundNotInt { bound: SliceBound, found: ValueKind },
    /// A slice's start or end that is a float.
    SliceBoundFloat(SliceBound),
    /// A slice's start or end, `position`, past either end of the `sequence` of `len` items it
    /// slices. It may be the length itself.
    SliceBoundOutOfRange {
        bound: SliceBound,
        position: i64,
        len: usize,
        sequence: Sequence,
    },
    /// A string's slice whose start or end, `position`, or `resolved` once counted from the end,
    /// is a byte offset inside the character `around`.
    SliceInsideChar {
        bound: SliceBound,
        position: i64,
        resolved: usize,
        around: CharAround,
    },
    /// A slice whose start, once counted from the end if negative, is after its end.
    SliceBackwards { start: usize, end: usize },
    /// A map's key that it does not have.
    MissingKey(Rc<str>),
    /// A call that would nest deeper than the limit, the `usize`.
    CallsTooDeep(usize),
    /// An invocation of `cmd` that passes nothing for `param`, a positional parameter of it.
    MissingCmdArg { cmd: Ustr, param: Ustr },
    /// An invocation of `cmd` with arguments past the last of its `max` positional parameters.
    TooManyCmdArgs { cmd: Ustr, max: usize },
    /// A `cmd`'s `return` of a value that is not an exit code.
    NotExitCode(NotExitCode),
    /// `len` of a value that has no length: not a string, a list or a map.
    NoLength(ValueKind),
    /// `in` a string or a map, looking for something that is not a string.
    NeedleNotString {
        haystack: ValueKind,
        found: ValueKind,
    },
}

/// What a value that is not an exit code is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotExitCode {
    Kind(ValueKind),
    Float,
    /// An int that is not from 0 to 255.
    OutOfRange(i64),
}

/// Why an external program couldn't be started.
#[derive(Debug)]
pub enum SpawnError {
    /// A name with no `/` that no directory on `PATH` has a file of.
    NotOnPath(LooksLike),
    /// An empty name, which names no file.
    EmptyName,
    /// A path that names no file.
    NoSuchFile(io::Error),
    /// A file that is there, but that names an interpreter on its `#!` line, if it has one,
    /// or needs some other file, that isn't.
    BadInterpreter {
        interpreter: Option<PathBuf>,
        error: io::Error,
    },
    /// A file whose permissions don't let it be executed.
    PermissionDenied(io::Error),
    /// A directory.
    IsDirectory(io::Error),
    /// A file of no format the system can execute, as a script with no `#!` line.
    NotExecutable(io::Error),
    /// Any other failure, as too many processes.
    Other(io::Error),
}

/// What a name names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameOf {
    /// A head's: a program.
    Program,
    /// A redirect's target's: a file.
    File,
}

/// What a redirect opens its file for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenFor {
    /// `<`
    Read,
    /// `>`, `N>`, `&>`: the file is made if it isn't there, and emptied if it is.
    Write,
    /// `>>`, `N>>`, `&>>`: the file is made if it isn't there.
    Append,
}

/// What an invocation looks like, for a note on what it may have meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LooksLike {
    Command,
    /// `x = 5`: its first argument after the head is `=`.
    Assignment,
}

/// A slice's start or end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceBound {
    Start,
    End,
}

impl SliceBound {
    /// "start" or "end", as a message names it.
    fn name(self) -> &'static str {
        match self {
            SliceBound::Start => "start",
            SliceBound::End => "end",
        }
    }
}

/// A character that a byte offset falls inside, and the byte it starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharAround {
    pub character: char,
    pub start: usize,
}

/// What a slice or an index is taken of, as a message names its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sequence {
    /// A list, of items.
    List,
    /// A string, of bytes.
    Str,
}

/// An operator that takes values of only some kinds, as an error names it. `==` and `!=` take
/// any values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Prefix(PrefixOpKind),
    Arith(ArithOp),
    In,
    Logic(LogicOp),
}

impl RuntimeError {
    pub(crate) fn new(kind: RuntimeErrorKind, span: Span) -> RuntimeError {
        RuntimeError {
            kind,
            span,
            related: None,
            calls: Vec::new(),
        }
    }

    /// A head known only when it runs, at `span`, that names the `cmd` `name`, which needs
    /// `variable`, not declared yet, but later at `declared`.
    pub(crate) fn command_too_early(
        name: Ustr,
        variable: Ustr,
        through: Option<Ustr>,
        span: Span,
        declared: Span,
    ) -> RuntimeError {
        RuntimeError {
            kind: RuntimeErrorKind::CommandTooEarly {
                name,
                variable,
                through,
            },
            span,
            related: Some(declared),
            calls: Vec::new(),
        }
    }

    /// Whether the script stopped because the reader of its output went away, as in
    /// `trsh main.trsh | head -1`: other shells say nothing about it.
    pub fn is_broken_pipe(&self) -> bool {
        is_broken_pipe(&self.kind)
    }

    /// The exit code of a script that stops with this error, as zsh gives: a program's own
    /// status, 128 and the signal's number for one killed by a signal, 127 for a program that
    /// isn't there and 126 for one that can't be started; else 1. A builtin whose reader went
    /// away exits as a program that `SIGPIPE` killed.
    pub fn exit_code(&self) -> i32 {
        match &self.kind {
            kind if is_broken_pipe(kind) => 128 + Signal::SIGPIPE as i32,
            RuntimeErrorKind::InvocationsFailed { invocations } => {
                exit_invocation(invocations).exit_code()
            }
            RuntimeErrorKind::ProgramFailed { status, .. } => *status,
            RuntimeErrorKind::CmdFailed { status, .. } => i32::from(*status),
            RuntimeErrorKind::ProgramKilled { signal, .. } => 128 + signal,
            RuntimeErrorKind::Spawn { error, .. } => match error {
                SpawnError::NotOnPath(_)
                | SpawnError::NoSuchFile(_)
                | SpawnError::BadInterpreter { .. } => 127,
                SpawnError::EmptyName
                | SpawnError::PermissionDenied(_)
                | SpawnError::IsDirectory(_)
                | SpawnError::NotExecutable(_)
                | SpawnError::Other(_) => 126,
            },
            RuntimeErrorKind::Write(_)
            | RuntimeErrorKind::Stdio(_)
            | RuntimeErrorKind::Wait { .. }
            | RuntimeErrorKind::ArgKind(_)
            | RuntimeErrorKind::SpreadNotList(_)
            | RuntimeErrorKind::RedirectTargetKind(_)
            | RuntimeErrorKind::EmptyRedirectTarget
            | RuntimeErrorKind::NonUtf8Name(_)
            | RuntimeErrorKind::NonUtf8Echo
            | RuntimeErrorKind::NonUtf8Text
            | RuntimeErrorKind::HereStringKind(_)
            | RuntimeErrorKind::HereStringItemKind(_)
            | RuntimeErrorKind::Open { .. }
            | RuntimeErrorKind::EnvValueKind(_)
            | RuntimeErrorKind::EmptyHead
            | RuntimeErrorKind::HeadKind(_)
            | RuntimeErrorKind::CommandTooEarly { .. }
            | RuntimeErrorKind::OperandKind { .. }
            | RuntimeErrorKind::JoinKinds { .. }
            | RuntimeErrorKind::Unordered { .. }
            | RuntimeErrorKind::IntOverflow(_)
            | RuntimeErrorKind::DivisionByZero(_)
            | RuntimeErrorKind::NeedleNotString { .. }
            | RuntimeErrorKind::ConditionNotBool(_)
            | RuntimeErrorKind::NotIterable(_)
            | RuntimeErrorKind::NoFields(_)
            | RuntimeErrorKind::NotIndexable(_)
            | RuntimeErrorKind::ListIndexNotInt(_)
            | RuntimeErrorKind::ListIndexFloat
            | RuntimeErrorKind::MapKeyNotString(_)
            | RuntimeErrorKind::IndexOutOfRange { .. }
            | RuntimeErrorKind::NotSliceable(_)
            | RuntimeErrorKind::SliceBoundNotInt { .. }
            | RuntimeErrorKind::SliceBoundFloat(_)
            | RuntimeErrorKind::SliceBoundOutOfRange { .. }
            | RuntimeErrorKind::SliceInsideChar { .. }
            | RuntimeErrorKind::SliceBackwards { .. }
            | RuntimeErrorKind::MissingKey(_)
            | RuntimeErrorKind::CallsTooDeep(_)
            | RuntimeErrorKind::MissingCmdArg { .. }
            | RuntimeErrorKind::TooManyCmdArgs { .. }
            | RuntimeErrorKind::NotExitCode(_)
            | RuntimeErrorKind::NoLength(_) => 1,
        }
    }
}

impl RuntimeError {
    /// The error whose message and span head this one: for failed invocations of a pipeline,
    /// the one it leads with; else this error itself.
    pub fn headline(&self) -> &RuntimeError {
        match &self.kind {
            RuntimeErrorKind::InvocationsFailed { invocations } => {
                lead_invocation(invocations).headline()
            }
            RuntimeErrorKind::Write(_)
            | RuntimeErrorKind::Stdio(_)
            | RuntimeErrorKind::ArgKind(_)
            | RuntimeErrorKind::EnvValueKind(_)
            | RuntimeErrorKind::EmptyHead
            | RuntimeErrorKind::HeadKind(_)
            | RuntimeErrorKind::CommandTooEarly { .. }
            | RuntimeErrorKind::SpreadNotList(_)
            | RuntimeErrorKind::RedirectTargetKind(_)
            | RuntimeErrorKind::EmptyRedirectTarget
            | RuntimeErrorKind::NonUtf8Name(_)
            | RuntimeErrorKind::NonUtf8Echo
            | RuntimeErrorKind::NonUtf8Text
            | RuntimeErrorKind::HereStringKind(_)
            | RuntimeErrorKind::HereStringItemKind(_)
            | RuntimeErrorKind::Open { .. }
            | RuntimeErrorKind::CmdFailed { .. }
            | RuntimeErrorKind::ProgramFailed { .. }
            | RuntimeErrorKind::Wait { .. }
            | RuntimeErrorKind::ProgramKilled { .. }
            | RuntimeErrorKind::Spawn { .. }
            | RuntimeErrorKind::OperandKind { .. }
            | RuntimeErrorKind::JoinKinds { .. }
            | RuntimeErrorKind::Unordered { .. }
            | RuntimeErrorKind::IntOverflow(_)
            | RuntimeErrorKind::DivisionByZero(_)
            | RuntimeErrorKind::ConditionNotBool(_)
            | RuntimeErrorKind::NotIterable(_)
            | RuntimeErrorKind::NoFields(_)
            | RuntimeErrorKind::NotIndexable(_)
            | RuntimeErrorKind::ListIndexNotInt(_)
            | RuntimeErrorKind::ListIndexFloat
            | RuntimeErrorKind::MapKeyNotString(_)
            | RuntimeErrorKind::IndexOutOfRange { .. }
            | RuntimeErrorKind::NotSliceable(_)
            | RuntimeErrorKind::SliceBoundNotInt { .. }
            | RuntimeErrorKind::SliceBoundFloat(_)
            | RuntimeErrorKind::SliceBoundOutOfRange { .. }
            | RuntimeErrorKind::SliceInsideChar { .. }
            | RuntimeErrorKind::SliceBackwards { .. }
            | RuntimeErrorKind::MissingKey(_)
            | RuntimeErrorKind::CallsTooDeep(_)
            | RuntimeErrorKind::MissingCmdArg { .. }
            | RuntimeErrorKind::TooManyCmdArgs { .. }
            | RuntimeErrorKind::NotExitCode(_)
            | RuntimeErrorKind::NoLength(_)
            | RuntimeErrorKind::NeedleNotString { .. } => self,
        }
    }
}

impl RuntimeError {
    /// Whether this is the failure of a program, in a `cmd` or not, which `||` falls back from:
    /// one that exited with a status other than 0, as a `cmd` that returns one does, that a
    /// signal killed, or that couldn't be found or started;
    /// for failed invocations of a pipeline, whether each is. Anything else, as an argument of
    /// the wrong kind or a redirect's file that can't be opened, is an error in the script.
    pub(crate) fn is_program_failure(&self) -> bool {
        match &self.kind {
            RuntimeErrorKind::InvocationsFailed { invocations } => {
                invocations.iter().all(RuntimeError::is_program_failure)
            }
            RuntimeErrorKind::ProgramFailed { .. }
            | RuntimeErrorKind::CmdFailed { .. }
            | RuntimeErrorKind::ProgramKilled { .. }
            | RuntimeErrorKind::Spawn { .. } => true,
            RuntimeErrorKind::Write(_)
            | RuntimeErrorKind::Stdio(_)
            | RuntimeErrorKind::ArgKind(_)
            | RuntimeErrorKind::EnvValueKind(_)
            | RuntimeErrorKind::EmptyHead
            | RuntimeErrorKind::HeadKind(_)
            | RuntimeErrorKind::CommandTooEarly { .. }
            | RuntimeErrorKind::SpreadNotList(_)
            | RuntimeErrorKind::RedirectTargetKind(_)
            | RuntimeErrorKind::EmptyRedirectTarget
            | RuntimeErrorKind::NonUtf8Name(_)
            | RuntimeErrorKind::NonUtf8Echo
            | RuntimeErrorKind::NonUtf8Text
            | RuntimeErrorKind::HereStringKind(_)
            | RuntimeErrorKind::HereStringItemKind(_)
            | RuntimeErrorKind::Open { .. }
            | RuntimeErrorKind::Wait { .. }
            | RuntimeErrorKind::OperandKind { .. }
            | RuntimeErrorKind::JoinKinds { .. }
            | RuntimeErrorKind::Unordered { .. }
            | RuntimeErrorKind::IntOverflow(_)
            | RuntimeErrorKind::DivisionByZero(_)
            | RuntimeErrorKind::ConditionNotBool(_)
            | RuntimeErrorKind::NotIterable(_)
            | RuntimeErrorKind::NoFields(_)
            | RuntimeErrorKind::NotIndexable(_)
            | RuntimeErrorKind::ListIndexNotInt(_)
            | RuntimeErrorKind::ListIndexFloat
            | RuntimeErrorKind::MapKeyNotString(_)
            | RuntimeErrorKind::IndexOutOfRange { .. }
            | RuntimeErrorKind::NotSliceable(_)
            | RuntimeErrorKind::SliceBoundNotInt { .. }
            | RuntimeErrorKind::SliceBoundFloat(_)
            | RuntimeErrorKind::SliceBoundOutOfRange { .. }
            | RuntimeErrorKind::SliceInsideChar { .. }
            | RuntimeErrorKind::SliceBackwards { .. }
            | RuntimeErrorKind::MissingKey(_)
            | RuntimeErrorKind::CallsTooDeep(_)
            | RuntimeErrorKind::MissingCmdArg { .. }
            | RuntimeErrorKind::TooManyCmdArgs { .. }
            | RuntimeErrorKind::NotExitCode(_)
            | RuntimeErrorKind::NoLength(_)
            | RuntimeErrorKind::NeedleNotString { .. } => false,
        }
    }
}

/// The failed invocation, of `invocations`, that a pipeline's error leads with: the first,
/// whose failure may be what made the later ones fail.
fn lead_invocation(invocations: &[RuntimeError]) -> &RuntimeError {
    invocations.first().expect("two or more invocations failed")
}

/// The failed invocation, of `invocations`, whose exit code a pipeline's error has: the
/// last, as zsh's `pipefail` has it.
fn exit_invocation(invocations: &[RuntimeError]) -> &RuntimeError {
    invocations.last().expect("two or more invocations failed")
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl fmt::Display for RuntimeErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeErrorKind::InvocationsFailed { invocations } => {
                lead_invocation(invocations).fmt(f)
            }
            RuntimeErrorKind::Write(error) => write!(f, "can't write the output: {error}"),
            RuntimeErrorKind::Stdio(error) => {
                write!(
                    f,
                    "can't set up a command's stdin, stdout and stderr: {error}"
                )
            }
            RuntimeErrorKind::ArgKind(found) => write_arg_kind(f, *found),
            RuntimeErrorKind::EnvValueKind(found) => write_env_value_kind(f, *found),
            RuntimeErrorKind::EmptyHead => {
                f.write_str("a command's head must name a command, but its spread list is empty")
            }
            RuntimeErrorKind::HeadKind(found) => {
                write!(f, "a command's head must be a string, not {found}")
            }
            RuntimeErrorKind::CommandTooEarly {
                name,
                variable,
                through,
            } => LowerErrorKind::UsedTooEarly {
                name: *name,
                variable: *variable,
                through: *through,
                what: DefWhat::Cmd,
            }
            .fmt(f),
            RuntimeErrorKind::SpreadNotList(found) => {
                write!(f, "`...` must spread a list, not {found}")
            }
            RuntimeErrorKind::RedirectTargetKind(found) => write!(
                f,
                "a redirect's target must be a string, a number or a bool, not {found}"
            ),
            RuntimeErrorKind::EmptyRedirectTarget => {
                fmt::Display::fmt(&LowerErrorKind::EmptyRedirectTarget, f)
            }
            RuntimeErrorKind::NonUtf8Name(of) => write_non_utf8_name(f, *of),
            RuntimeErrorKind::NonUtf8Text => {
                write!(f, "bytes formatted as text must be valid UTF-8")
            }
            RuntimeErrorKind::NonUtf8Echo => write!(f, "`echo`'s words must be valid UTF-8"),
            RuntimeErrorKind::HereStringKind(found) => write_here_string_kind(f, *found),
            RuntimeErrorKind::HereStringItemKind(found) => write!(
                f,
                "each item `<<<` feeds must be a string, a number, a bool or bytes, not {found}"
            ),
            RuntimeErrorKind::Open { path, open, error } => write_open(f, path, *open, error),
            RuntimeErrorKind::CmdFailed { cmd, status } => {
                write!(f, "`{cmd}` returned {status}")
            }
            RuntimeErrorKind::ProgramFailed { program, status } => {
                write!(f, "`{}` exited with status {status}", program.display())
            }
            RuntimeErrorKind::ProgramKilled { program, signal } => {
                write_program_killed(f, program, *signal)
            }
            RuntimeErrorKind::Spawn { program, error } => write_spawn_error(f, program, error),
            RuntimeErrorKind::Wait { program, error } => {
                write!(f, "can't wait for `{}` to exit: {error}", program.display())
            }
            RuntimeErrorKind::OperandKind { op, found } => write_operand_kind(f, *op, *found),
            RuntimeErrorKind::JoinKinds { lhs, rhs } => write_join_kinds(f, *lhs, *rhs),
            RuntimeErrorKind::Unordered { op, lhs, rhs } => write!(
                f,
                "`{}` must compare two numbers, two strings or two lists, not {lhs} and {rhs}",
                op.text()
            ),
            RuntimeErrorKind::IntOverflow(op) => {
                write!(f, "`{op}` overflows: an int must fit in 64 bits")
            }
            RuntimeErrorKind::ConditionNotBool(found) => write_condition_not_bool(f, *found),
            RuntimeErrorKind::CallsTooDeep(limit) => {
                write!(f, "calls must not nest more than {limit} deep")
            }
            RuntimeErrorKind::MissingCmdArg { cmd, param } => LowerErrorKind::MissingCmdArg {
                cmd: *cmd,
                param: *param,
            }
            .fmt(f),
            RuntimeErrorKind::TooManyCmdArgs { cmd, max } => LowerErrorKind::TooManyCmdArgs {
                cmd: *cmd,
                max: *max,
            }
            .fmt(f),
            RuntimeErrorKind::NotExitCode(found) => write_not_exit_code(f, *found),
            RuntimeErrorKind::NoLength(found) => {
                write!(f, "`len` must take a string, a list or a map, not {found}")
            }
            RuntimeErrorKind::NotIterable(found) => {
                write!(f, "`for` must run over a list or a map, not {found}")
            }
            RuntimeErrorKind::NoFields(found) => write!(f, "only a map has fields, not {found}"),
            RuntimeErrorKind::NotIndexable(found) => {
                write!(f, "only a list or a map can be indexed, not {found}")
            }
            RuntimeErrorKind::ListIndexNotInt(found) => {
                write!(f, "a list's index must be an int, not {found}")
            }
            RuntimeErrorKind::ListIndexFloat => {
                f.write_str("a list's index must be an int, not a float")
            }
            RuntimeErrorKind::MapKeyNotString(found) => {
                write!(f, "a map's key must be a string, not {found}")
            }
            RuntimeErrorKind::IndexOutOfRange { index, len } => {
                write_index_out_of_range(f, *index, *len)
            }
            RuntimeErrorKind::NotSliceable(found) => {
                write!(f, "only a list or a string can be sliced, not {found}")
            }
            RuntimeErrorKind::SliceBoundNotInt { bound, found } => {
                write_slice_bound_not_int(f, *bound, &found.to_string())
            }
            RuntimeErrorKind::SliceBoundFloat(bound) => {
                write_slice_bound_not_int(f, *bound, "a float")
            }
            RuntimeErrorKind::SliceBoundOutOfRange {
                bound,
                position,
                len,
                sequence,
            } => write_slice_bound_out_of_range(f, *bound, *position, *len, *sequence),
            RuntimeErrorKind::SliceInsideChar {
                bound,
                position,
                resolved,
                around,
            } => write_slice_inside_char(f, *bound, *position, *resolved, *around),
            RuntimeErrorKind::SliceBackwards { start, end } => write!(
                f,
                "a slice must not start after its end: this one starts at {start} and ends at {end}"
            ),
            RuntimeErrorKind::MissingKey(key) => write!(f, "the map has no key {}", quote(key)),
            RuntimeErrorKind::NeedleNotString { haystack, found } => {
                write!(f, "`in` {haystack} must look for a string, not {found}")
            }
            RuntimeErrorKind::DivisionByZero(op) => {
                write!(f, "`{}` by zero: a divisor must not be zero", op.text())
            }
        }
    }
}

fn write_not_exit_code(f: &mut fmt::Formatter<'_>, found: NotExitCode) -> fmt::Result {
    write!(f, "{}, not ", LowerErrorKind::NotExitCode)?;
    match found {
        NotExitCode::Kind(kind) => write!(f, "{kind}"),
        NotExitCode::Float => f.write_str("a float"),
        NotExitCode::OutOfRange(code) => write!(f, "{code}"),
    }
}

fn write_arg_kind(f: &mut fmt::Formatter<'_>, found: ValueKind) -> fmt::Result {
    write!(
        f,
        "a command's argument must be a string, a number, a bool or bytes, not {found}"
    )?;
    match found {
        ValueKind::List => {
            f.write_str(": spread a list with `...`, or quote it to format it as text")
        }
        ValueKind::Null | ValueKind::Map => f.write_str(": quote it to format it as text"),
        ValueKind::Str | ValueKind::Num | ValueKind::Bool | ValueKind::Bytes => Ok(()),
    }
}

fn write_here_string_kind(f: &mut fmt::Formatter<'_>, found: ValueKind) -> fmt::Result {
    write!(
        f,
        "`<<<` must feed a string, a number, a bool, bytes or a list of them, not {found}"
    )?;
    match found {
        ValueKind::Map => f.write_str(": format a map as text with `to_json`"),
        ValueKind::Null => f.write_str(": quote it to format it as text"),
        ValueKind::Str | ValueKind::Num | ValueKind::Bool | ValueKind::Bytes | ValueKind::List => {
            Ok(())
        }
    }
}

fn write_open(
    f: &mut fmt::Formatter<'_>,
    path: &Path,
    open: OpenFor,
    error: &io::Error,
) -> fmt::Result {
    let what = match open {
        OpenFor::Read => "read it",
        OpenFor::Write => "write to it",
        OpenFor::Append => "append to it",
    };
    write!(f, "can't open `{}` to {what}: {error}", path.display())
}

fn write_env_value_kind(f: &mut fmt::Formatter<'_>, found: ValueKind) -> fmt::Result {
    write!(
        f,
        "an environment variable's value must be a string, a number, a bool or bytes, not {found}"
    )?;
    match found {
        ValueKind::List | ValueKind::Null | ValueKind::Map => {
            f.write_str(": quote it to format it as text")
        }
        ValueKind::Str | ValueKind::Num | ValueKind::Bool | ValueKind::Bytes => Ok(()),
    }
}

fn write_program_killed(f: &mut fmt::Formatter<'_>, program: &OsStr, signal: i32) -> fmt::Result {
    write!(f, "`{}` was killed by signal {signal}", program.display())?;
    match Signal::try_from(signal) {
        Ok(name) => write!(f, " ({name})"),
        Err(_) => Ok(()),
    }
}

fn write_spawn_error(
    f: &mut fmt::Formatter<'_>,
    program: &OsStr,
    error: &SpawnError,
) -> fmt::Result {
    let program = program.display();
    match error {
        SpawnError::NotOnPath(looks_like) => {
            write!(f, "no program named `{program}` was found on PATH")?;
            match looks_like {
                LooksLike::Command => Ok(()),
                LooksLike::Assignment => {
                    write!(f, ": to assign a variable, write `set {program} = …`")
                }
            }
        }
        SpawnError::EmptyName => fmt::Display::fmt(&LowerErrorKind::EmptyProgramName, f),
        SpawnError::NoSuchFile(_) => write!(f, "there is no file `{program}`"),
        SpawnError::BadInterpreter {
            interpreter: Some(interpreter),
            error: _,
        } => write!(
            f,
            "`{program}` names `{}` as its interpreter, which doesn't exist",
            interpreter.display()
        ),
        SpawnError::BadInterpreter {
            interpreter: None,
            error,
        } => write!(
            f,
            "`{program}` is there, but a file it needs to run isn't: {error}"
        ),
        SpawnError::PermissionDenied(_) => {
            write!(
                f,
                "`{program}` must be executable to run: permission denied"
            )
        }
        SpawnError::IsDirectory(_) => write!(f, "`{program}` is a directory, not a program"),
        SpawnError::NotExecutable(_) => write!(
            f,
            "`{program}` is not a program the system can run: a script must start with a `#!` line"
        ),
        SpawnError::Other(error) => write!(f, "`{program}` couldn't be started: {error}"),
    }
}

fn write_non_utf8_name(f: &mut fmt::Formatter<'_>, of: NameOf) -> fmt::Result {
    let what = match of {
        NameOf::Program => "a program's",
        NameOf::File => "a file's",
    };
    write!(f, "{what} name must be valid UTF-8")
}

fn write_condition_not_bool(f: &mut fmt::Formatter<'_>, found: ValueKind) -> fmt::Result {
    write!(f, "a condition must be a bool, not {found}")?;
    match found {
        ValueKind::Str | ValueKind::List | ValueKind::Map => {
            f.write_str(": test its length, as `len(xs) > 0`")
        }
        ValueKind::Num | ValueKind::Bool | ValueKind::Null | ValueKind::Bytes => Ok(()),
    }
}

fn write_index_out_of_range(f: &mut fmt::Formatter<'_>, index: i64, len: usize) -> fmt::Result {
    write!(f, "index {index} is out of range: ")?;
    write_length(f, Sequence::List, len)
}

fn write_slice_bound_not_int(
    f: &mut fmt::Formatter<'_>,
    bound: SliceBound,
    found: &str,
) -> fmt::Result {
    write!(f, "a slice's {} must be an int, not {found}", bound.name())
}

fn write_slice_bound_out_of_range(
    f: &mut fmt::Formatter<'_>,
    bound: SliceBound,
    position: i64,
    len: usize,
    sequence: Sequence,
) -> fmt::Result {
    let name = bound.name();
    write!(f, "slice {name} {position} is out of range: ")?;
    write_length(f, sequence, len)?;
    let article = match bound {
        SliceBound::Start => "a",
        SliceBound::End => "an",
    };
    if len == 0 {
        write!(f, ", so {article} {name} must be 0")
    } else {
        write!(f, ", so {article} {name} must be from -{len} to {len}")
    }
}

fn write_slice_inside_char(
    f: &mut fmt::Formatter<'_>,
    bound: SliceBound,
    position: i64,
    resolved: usize,
    CharAround { character, start }: CharAround,
) -> fmt::Result {
    write!(f, "slice {} {position}", bound.name())?;
    if position < 0 {
        write!(f, ", byte {resolved},")?;
    }
    let last = start + character.len_utf8() - 1;
    write!(
        f,
        " is inside the character `{}`, bytes {start} to {last}: a string's slice must start and end between characters",
        character.escape_debug()
    )
}

/// "the list has 3 items"
fn write_length(f: &mut fmt::Formatter<'_>, sequence: Sequence, len: usize) -> fmt::Result {
    let (what, one, many) = match sequence {
        Sequence::List => ("list", "item", "items"),
        Sequence::Str => ("string", "byte", "bytes"),
    };
    let unit = if len == 1 { one } else { many };
    write!(f, "the {what} has {len} {unit}")
}

fn write_operand_kind(f: &mut fmt::Formatter<'_>, op: Operator, found: ValueKind) -> fmt::Result {
    write!(f, "`{op}` must take {}, not {found}", takes(op))
}

/// What `op` takes, for a message that says it must.
fn takes(op: Operator) -> &'static str {
    match op {
        Operator::Prefix(PrefixOpKind::Neg) => "a number",
        Operator::Prefix(PrefixOpKind::Not) => "a bool",
        Operator::Arith(ArithOp::Add) => "numbers, strings or lists",
        Operator::Arith(
            ArithOp::Sub | ArithOp::Mul | ArithOp::Div | ArithOp::FloorDiv | ArithOp::Rem,
        ) => "numbers",
        Operator::In => "a list, a string or a map on its right",
        Operator::Logic(_) => "bools",
    }
}

fn write_join_kinds(f: &mut fmt::Formatter<'_>, lhs: ValueKind, rhs: ValueKind) -> fmt::Result {
    write!(
        f,
        "`+` must join two values of one kind, not {lhs} and {rhs}"
    )?;
    if [lhs, rhs].contains(&ValueKind::Str) {
        f.write_str(": put a value in a string with interpolation, as \"n: $n\"")?;
    }
    Ok(())
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Operator::Prefix(PrefixOpKind::Neg) => "-",
            Operator::Prefix(PrefixOpKind::Not) => "not",
            Operator::Arith(op) => op.text(),
            Operator::In => "in",
            Operator::Logic(op) => op.text(),
        })
    }
}

/// A runtime error's message is all a person needs: one caused by an OS error says what that
/// error says, so it has no [`source`](std::error::Error::source) for a reporter to print
/// again. The OS error itself is kept in its kind.
impl std::error::Error for RuntimeError {}
