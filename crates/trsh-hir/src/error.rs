//! What lowering reports: the mistakes name resolution finds, and those in calls' arguments.

use std::fmt;
use std::ops::Range;

use trsh_diag::DiagId;
use trsh_syntax::quote;
use ustr::Ustr;

use crate::hir::Jump;
use crate::ids::LowerErrorIdx;
use crate::num_text::NotNumText;

/// A lowering error, by its index in its file's [`LoweredFile::errors`](crate::LoweredFile::errors).
pub type LowerErrorId = DiagId<LowerErrorIdx>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowerError {
    pub range: Range<u32>,
    pub kind: LowerErrorKind,
    /// Another span the error is about: the first definition of a name defined twice, the
    /// definition of a name used above it, the `cmd main` a command is beside, the declaration of a variable a `fn` sets, the
    /// parent's flag a subcommand redefines, the argument that already passes a parameter
    /// passed twice, the declaration of a parameter a call must pass, or the pipe or redirect that
    /// already takes an output redirected again.
    pub related: Option<Range<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LowerErrorKind {
    /// A name in an expression, or a `$name`, that no variable or function in scope has.
    Undefined(Ustr),
    /// A block in a `fn` whose last line is a statement, where its value must be.
    BlockWithoutValue,
    /// An indented `if` that gives its block's value, without an `else` block.
    IfWithoutElse,
    /// A `fn`'s name used as a value, not called: a function is not a value.
    FnNotCalled(Ustr),
    /// A call of a name that is a variable or a global, not a `fn`.
    NotAFn(Ustr, NotAFn),
    /// A `cmd`'s name in an expression, as a value or called: a `cmd` runs as a command.
    CmdInExpr(Ustr, RunCmd),
    /// A call of something other than a name, as `xs[0](1)`.
    CalleeNotAName,
    /// A use of a definition, `what`, above the declaration of `variable`, which it needs.
    UsedTooEarly {
        name: Ustr,
        what: DefWhat,
        variable: Ustr,
        /// The definition it uses that captures the variable, if it doesn't itself.
        through: Option<Ustr>,
    },
    /// A second definition of one name, in one namespace, in one place; `first` is what the
    /// first one is.
    DefinedTwice {
        name: Ustr,
        first: DefWhat,
        place: DefPlace,
    },
    /// A signature or parameter list that binds a name twice, as `--dry-run` and `dry_run`.
    BoundTwice(Ustr),
    /// An assignment, with `set` or in a `fn`, to something that isn't a variable.
    NotAVariable(Ustr),
    /// An assignment to a slice, or to a place inside one, as `set xs[1:3] = ys`.
    AssignToSlice(AssignIn),
    /// An assignment to this expression, which isn't a variable, a field or an index.
    NotAPlace(Box<str>),
    /// An assignment in a `fn` to a variable declared outside it.
    AssignOutsideFn(Ustr),
    /// A signature that has a short flag twice, as `-v/--verbose -v/--version`.
    ShortFlagTwice(Ustr),
    /// A short flag that isn't one letter, as `-vb/--verbose`, which a call would read as
    /// several, or `-1/--one`, which it would read as a number.
    ShortFlagNotLetter(Ustr),
    /// A parameter's type that is not `num` or `str`, as the `int` of `times:int`.
    UnknownType(Ustr),
    /// A list type of a rest parameter, `name`.
    ListRest(Ustr),
    /// A list type of a positional parameter, `name`.
    ListPositional(Ustr),
    /// A default of an option with a list type, `flag`.
    ListWithDefault(Ustr),
    /// A `?` on a parameter that must not have one.
    MisplacedQuestion(MisplacedQuestion),
    /// A default whose text is fixed and isn't a number, of a parameter with the type `num`.
    NotNum(NotNum),
    /// A subcommand's flag, as `--verbose` or `-v`, that an enclosing `cmd` already has.
    FlagRedefined(Ustr),
    /// `N>` with an `N` other than 0, 1 and 2.
    FdNotStandard,
    /// An invocation's head of fixed text that is empty, as `''`, which names no program.
    EmptyProgramName,
    /// A redirect's target of fixed text that is empty, as `''`, which names no file.
    EmptyRedirectTarget,
    /// A redirect of an output that the pipe after the invocation or an earlier redirect
    /// already takes, as `echo x > f | cat` or `echo x > a > b`.
    OutputTaken(OutputClash),
    /// A redirect of stdin in an invocation that the pipe before it already gives stdin, as
    /// `echo x | cat < f`.
    InputPiped,
    /// A second redirect of stdin in an invocation, as `cat < a < b`.
    InputRedirectedTwice,
    /// An int literal outside `i64`.
    IntTooLarge,
    /// A script of definitions alone, with no `cmd main` and no `fn main`, reported at its
    /// start.
    MissingMain,
    /// A command at the top level of a script that defines `cmd main`.
    CommandBesideMain,
    /// A command at the top level of a sourced file.
    CommandInSourcedFile,
    /// A `fn main` in a script of definitions with no `cmd main`.
    FnMain,
    /// An `extern` whose ABI is a string trsh doesn't know.
    UnknownAbi(Ustr),
    /// An `extern` whose ABI string isn't plain text, as `"$abi"`.
    AbiNotText,
    /// An `extern` without an ABI, which would declare a program on `PATH`.
    ExternWithoutAbi,
    /// A name a `source` line brings in, `what` it is, that the file or an earlier `source`
    /// line, `with`, already has in its namespace, as `first`.
    SourcedClash {
        name: Ustr,
        what: DefWhat,
        first: DefWhat,
        with: ClashWith,
    },
    /// A `cmd main` in a sourced file, which never runs.
    MainInSourcedFile,
    /// A `break` or `continue` with no loop around it.
    OutsideLoop(Jump),
    /// A `return` expression outside a `fn`'s code.
    ReturnOutsideFn(NotFnCode),
    /// A `break` or `continue` with no loop around it in its `default` block, which is
    /// inside a loop.
    LoopAroundDefault(Jump),
    /// Positional arguments past the last parameter of `callee`, which has `params`.
    TooManyArgs { callee: Ustr, params: usize },
    /// A named argument whose name no parameter of `callee` has.
    UnknownParam { callee: Ustr, name: Ustr },
    /// An argument for a parameter that an earlier argument, by position or by name, already
    /// passes.
    PassedTwice(Ustr),
    /// A call that passes nothing for `param`, a parameter of `callee` with no default.
    MissingArg { callee: Ustr, param: Ustr },
    /// A call of a `cmd` whose arguments don't match its parameters.
    CmdCall(CallMistake),
    /// A signature with two rest parameters, as `...a ...b`.
    RestTwice,
    /// A `cmd`'s `return` of a value that is not an exit code, an int from 0 to 255.
    NotExitCode,
}

/// What has a `?` that it must not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MisplacedQuestion {
    /// An option with a default.
    Default(Ustr),
    /// An option with a list type.
    List(Ustr),
    /// A flag with neither a type nor a default.
    Switch(Ustr),
    Positional(Ustr),
    Rest(Ustr),
}

/// Why a call's arguments don't match the parameters of the `cmd` it calls. It displays as the
/// message, before the script runs or when the call does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallMistake {
    /// Nothing passes `param`, a positional parameter or a required option.
    MissingArg { cmd: Ustr, param: Ustr },
    /// Arguments past the last of `max` positional parameters.
    TooManyArgs { cmd: Ustr, max: usize },
    /// A flag that the `cmd` doesn't have.
    UnknownFlag {
        cmd: Ustr,
        flag: Box<str>,
        hint: UnknownFlagHint,
    },
    /// A word written as a flag whose name isn't written out, as `--$name`.
    FlagNameNotFixed,
    /// Only dashes before a `=`, as `--=x`.
    FlagWithoutName { flag: Box<str> },
    /// An option at the end of the call.
    OptionWithoutValue { option: Box<str> },
    /// An option followed by a word written as a flag, as `--region -v`.
    OptionBeforeFlag { option: Box<str>, flag: Box<str> },
    /// An option's value attached to its short flag, as the `eu` of `-reu`.
    ValueAttached { option: Box<str>, value: Box<str> },
    /// An option's short flag after others in one word, as in `-vr`.
    OptionJoined { option: Box<str>, word: Box<str> },
    /// Switches in one word with a value, as `-vq=true`.
    JoinedWithValue { word: Box<str> },
    /// A switch's value that isn't `true` or `false`.
    SwitchValue { switch: Ustr, found: Box<str> },
    /// A switch, or an option without a list type, passed a second time.
    PassedTwice(Ustr),
    /// Null for a flag that isn't an option a call may leave out.
    NullValue(Ustr),
    /// An argument for a parameter with the type `num` that isn't a number.
    NotNum(NotNum),
}

/// What a message about an unknown flag suggests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnknownFlagHint {
    /// A flag close to it.
    DidYouMean(Ustr),
    /// To end the flags before it, if it is an argument.
    EndFlags,
    None,
}

/// Text for a parameter with the type `num` that isn't a number. It displays as the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotNum {
    /// The parameter, as its signature spells it.
    pub param: Ustr,
    pub found: Box<str>,
    pub why: NotNumText,
}

/// The outputs of an invocation that a redirect sends to a second place, and what took each
/// first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputClash {
    Stdout(Taken),
    Stderr(Taken),
    Both { stdout: Taken, stderr: Taken },
}

/// What first took an invocation's output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Taken {
    /// The pipe after the invocation.
    Pipe,
    /// An earlier redirect.
    Redirect,
}

/// What a sourced name clashes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClashWith {
    /// A top-level definition of the file.
    Own,
    /// A name an earlier `source` line brought in.
    Source,
}

/// Code that isn't a `fn`'s, where a `return` expression can't be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotFnCode {
    /// A `cmd`'s lines.
    CmdLines,
    /// A parameter's default.
    ParamDefault,
    /// A command substitution, `$(…)`.
    Subst,
}

/// What code an assignment is a line of, which says how it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssignIn {
    /// A `cmd`'s, with `set`.
    Cmd,
    /// A `fn`'s, without it.
    Fn,
}

/// Where a `cmd` named in an expression can run instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RunCmd {
    /// On a line of its own, or in `$(…)`: the expression is in a `cmd`'s lines.
    LineOrSubst,
    /// Only in `$(…)`: the expression is in a `fn`'s code, a parameter's default, or `$(…)`.
    Subst,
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
    /// A file's top level.
    File,
    /// A `cmd`'s block.
    Cmd,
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
            Self::NotNum(ref not_num) => return not_num.fmt(f),
            Self::CmdCall(ref mistake) => return mistake.fmt(f),
            Self::Undefined(name) => undefined(name),
            Self::BlockWithoutValue => block_without_value(),
            Self::IfWithoutElse => if_without_else(),
            Self::FnNotCalled(name) => fn_not_called(name),
            Self::NotAFn(name, what) => not_a_fn(name, what),
            Self::CmdInExpr(name, run) => cmd_in_expr(name, run),
            Self::CalleeNotAName => callee_not_a_name(),
            Self::UsedTooEarly {
                name,
                what,
                variable,
                through,
            } => used_too_early(name, what, variable, through),
            Self::DefinedTwice { name, first, place } => defined_twice(name, first, place),
            Self::BoundTwice(name) => bound_twice(name),
            Self::NotAVariable(name) => not_a_variable(name),
            Self::AssignToSlice(assign) => assign_to_slice(assign),
            Self::NotAPlace(ref target) => not_a_place(target),
            Self::AssignOutsideFn(name) => assign_outside_fn(name),
            Self::ShortFlagTwice(flag) => short_flag_twice(flag),
            Self::ShortFlagNotLetter(flag) => short_flag_not_letter(flag),
            Self::UnknownType(name) => unknown_type(name),
            Self::ListRest(name) => list_rest(name),
            Self::ListPositional(name) => list_positional(name),
            Self::ListWithDefault(flag) => list_with_default(flag),
            Self::MisplacedQuestion(on) => misplaced_question(on),
            Self::FlagRedefined(flag) => flag_redefined(flag),
            Self::FdNotStandard => fd_not_standard(),
            Self::EmptyProgramName => empty_program_name(),
            Self::EmptyRedirectTarget => empty_redirect_target(),
            Self::OutputTaken(clash) => output_taken(clash),
            Self::InputPiped => input_piped(),
            Self::InputRedirectedTwice => input_redirected_twice(),
            Self::IntTooLarge => int_too_large(),
            Self::MissingMain => missing_main(),
            Self::CommandBesideMain => command_beside_main(),
            Self::CommandInSourcedFile => command_in_sourced_file(),
            Self::FnMain => fn_main(),
            Self::UnknownAbi(abi) => unknown_abi(abi),
            Self::AbiNotText => abi_not_text(),
            Self::ExternWithoutAbi => extern_without_abi(),
            Self::SourcedClash {
                name,
                what,
                first,
                with,
            } => sourced_clash(name, what, first, with),
            Self::MainInSourcedFile => main_in_sourced_file(),
            Self::OutsideLoop(jump) => outside_loop(jump),
            Self::ReturnOutsideFn(code) => return_outside_fn(code),
            Self::LoopAroundDefault(jump) => loop_around_default(jump),
            Self::TooManyArgs { callee, params } => too_many_args(callee, params),
            Self::UnknownParam { callee, name } => unknown_param(callee, name),
            Self::PassedTwice(name) => passed_twice(name),
            Self::MissingArg { callee, param } => missing_arg(callee, param),
            Self::RestTwice => rest_twice(),
            Self::NotExitCode => not_exit_code(),
        };
        f.write_str(&message)
    }
}

impl fmt::Display for CallMistake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            CallMistake::MissingArg { cmd, param } => missing_cmd_arg(*cmd, *param),
            CallMistake::TooManyArgs { cmd, max } => too_many_cmd_args(*cmd, *max),
            CallMistake::UnknownFlag { cmd, flag, hint } => unknown_flag(*cmd, flag, *hint),
            CallMistake::FlagNameNotFixed => flag_name_not_fixed(),
            CallMistake::FlagWithoutName { flag } => flag_without_name(flag),
            CallMistake::OptionWithoutValue { option } => option_without_value(option),
            CallMistake::OptionBeforeFlag { option, flag } => option_before_flag(option, flag),
            CallMistake::ValueAttached { option, value } => value_attached(option, value),
            CallMistake::OptionJoined { option, word } => option_joined(option, word),
            CallMistake::JoinedWithValue { word } => joined_with_value(word),
            CallMistake::SwitchValue { switch, found } => switch_value(*switch, found),
            CallMistake::PassedTwice(flag) => passed_twice(*flag),
            CallMistake::NullValue(flag) => null_value(*flag),
            CallMistake::NotNum(not_num) => return not_num.fmt(f),
        };
        f.write_str(&message)
    }
}

impl fmt::Display for NotNum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let NotNum { param, found, why } = self;
        f.write_str(&match why {
            NotNumText::NotNumber => format!(
                "`{param}` must be a number, as `3` or `-1.5`, not `{}`",
                quote(found)
            ),
            NotNumText::IntTooLarge => {
                format!("`{param}` must not be `{found}`: {}", int_too_large())
            }
        })
    }
}

fn undefined(name: Ustr) -> String {
    format!("`{name}` is not defined here: a name must be declared before it is used")
}

fn block_without_value() -> String {
    "a block in a `fn` must end with an expression: the value the block gives".to_owned()
}

fn if_without_else() -> String {
    "an `if` that gives its block's value must have an `else` block: it gives a value whichever way the condition goes".to_owned()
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

fn cmd_in_expr(name: Ustr, run: RunCmd) -> String {
    let advice = match run {
        RunCmd::LineOrSubst => "run it on a line of its own, or capture its output with",
        RunCmd::Subst => "capture its output with",
    };
    format!(
        "`{name}` is a `cmd`, which runs as a command, not in an expression: {advice} `$({name} …)`"
    )
}

fn callee_not_a_name() -> String {
    "a call must name the `fn` it calls, as `f(x)`: a function is not a value".to_owned()
}

fn used_too_early(name: Ustr, what: DefWhat, variable: Ustr, through: Option<Ustr>) -> String {
    let uses = match through {
        None => format!("`{name}` uses `{variable}`, which is not declared yet"),
        Some(through) => format!(
            "`{name}` uses `{variable}` through `{through}`, but `{variable}` is not declared yet"
        ),
    };
    format!(
        "{uses}: {} must be used only after the variables it uses are declared",
        def_what(what)
    )
}

fn defined_twice(name: Ustr, first: DefWhat, place: DefPlace) -> String {
    let (here, rule) = match place {
        DefPlace::File => ("this file already defines", "at the top level"),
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

fn not_a_variable(name: Ustr) -> String {
    format!("an assignment must change a variable, and `{name}` is not one")
}

fn assign_to_slice(assign: AssignIn) -> String {
    let example = match assign {
        AssignIn::Cmd => "set xs = xs[:1] + ys + xs[3:]",
        AssignIn::Fn => "xs = xs[:1] + ys + xs[3:]",
    };
    format!(
        "an assignment must change a variable, a field or an index, not a slice: build a new list instead, as in `{example}`"
    )
}

fn not_a_place(target: &str) -> String {
    format!("an assignment must change a variable, a field or an index, not `{target}`")
}

fn assign_outside_fn(name: Ustr) -> String {
    format!(
        "a `fn` must not assign to `{name}`, a variable declared outside it: give the new value as the `fn`'s value, or use a `cmd`"
    )
}

fn short_flag_twice(flag: Ustr) -> String {
    format!("`{flag}` is already a short flag here: each short flag must name one parameter")
}

fn short_flag_not_letter(flag: Ustr) -> String {
    let message = format!("`{flag}` must be a single letter, as in `-v/--verbose`");
    if flag.len() > "-v".len() {
        format!("{message}: `-vq` passes `-v` and `-q`")
    } else {
        message
    }
}

fn unknown_type(name: Ustr) -> String {
    format!("`{name}` isn't a type: a parameter's type must be `num`, `str`, `[num]` or `[str]`")
}

fn list_rest(name: Ustr) -> String {
    format!("`...{name}` must not have a list type: its type is that of each item")
}

fn list_positional(name: Ustr) -> String {
    format!(
        "`{name}` must not have a list type: it takes one argument, and a `...` parameter any number"
    )
}

fn list_with_default(flag: Ustr) -> String {
    format!(
        "`{flag}` must not have a default: an option with a list type is `[]` if it isn't passed"
    )
}

fn misplaced_question(on: MisplacedQuestion) -> String {
    match on {
        MisplacedQuestion::Default(flag) => format!(
            "`{flag}` must not have both a `?` and a default: a call that doesn't pass it uses the default"
        ),
        MisplacedQuestion::List(flag) => format!(
            "`{flag}` must not have a `?`: an option with a list type is `[]` if it isn't passed"
        ),
        MisplacedQuestion::Switch(flag) => format!(
            "`{flag}` must have a type after its `?`, as `{flag}?:str`: with none it is a switch, which is false if it isn't passed"
        ),
        MisplacedQuestion::Positional(name) => {
            format!("`{name}` must not have a `?`: only an option can be left out")
        }
        MisplacedQuestion::Rest(name) => format!(
            "`...{name}` must not have a `?`: a `...` parameter is `[]` if no argument is left for it"
        ),
    }
}

fn flag_redefined(flag: Ustr) -> String {
    format!(
        "an enclosing `cmd` already has the flag `{flag}`: a subcommand must not redefine its parent's flags"
    )
}

fn fd_not_standard() -> String {
    "a redirect's file descriptor must be 0, 1 or 2".to_owned()
}

fn empty_program_name() -> String {
    "a program's name must not be empty".to_owned()
}

fn empty_redirect_target() -> String {
    "a redirect's target must not be empty".to_owned()
}

fn input_piped() -> String {
    "stdin already comes from the pipe: an input must come from one place".to_owned()
}

fn input_redirected_twice() -> String {
    "stdin is already redirected: an input must come from one place".to_owned()
}

fn output_taken(clash: OutputClash) -> String {
    let taken = match clash {
        OutputClash::Stdout(taken) => output_is_taken("stdout", taken),
        OutputClash::Stderr(taken) => output_is_taken("stderr", taken),
        OutputClash::Both { stdout, stderr } if stdout == stderr => match stdout {
            Taken::Pipe => "stdout and stderr already go to the pipe".to_owned(),
            Taken::Redirect => "stdout and stderr are already redirected".to_owned(),
        },
        OutputClash::Both { stdout, stderr } => format!(
            "{} and {}",
            output_is_taken("stdout", stdout),
            output_is_taken("stderr", stderr)
        ),
    };
    format!("{taken}: an output must go to one place")
}

fn output_is_taken(output: &str, taken: Taken) -> String {
    match taken {
        Taken::Pipe => format!("{output} already goes to the pipe"),
        Taken::Redirect => format!("{output} is already redirected"),
    }
}

fn int_too_large() -> String {
    format!("an int must be between {} and {}", i64::MIN, i64::MAX)
}

fn missing_main() -> String {
    "this script has nothing to run: beside its definitions it must have commands or a `cmd main`"
        .to_owned()
}

fn command_beside_main() -> String {
    "a script with a `cmd main` must have only definitions and `source` lines beside it: put commands in `cmd main`".to_owned()
}

fn command_in_sourced_file() -> String {
    "a sourced file must hold only definitions and `source` lines: sourcing it runs nothing"
        .to_owned()
}

fn fn_main() -> String {
    "`main` must be a `cmd`, not a `fn`: `cmd main` runs the script, and its signature parses the script's arguments".to_owned()
}

fn unknown_abi(abi: Ustr) -> String {
    format!(
        "`{}` is not an ABI trsh supports: the only one is `\"builtin\"`",
        quote(&abi)
    )
}

fn abi_not_text() -> String {
    "an ABI must be plain text, as `\"builtin\"`".to_owned()
}

fn extern_without_abi() -> String {
    "`extern` without an ABI, a program on `PATH`, is not supported yet: run the program by its name".to_owned()
}

fn sourced_clash(name: Ustr, what: DefWhat, first: DefWhat, with: ClashWith) -> String {
    let other = match with {
        ClashWith::Own => "this file",
        ClashWith::Source => "a file sourced above",
    };
    format!(
        "the file sourced here defines {} named `{name}`, and {other} defines {} of that name: names at a file's top level, sourced ones included, must be unique",
        def_what(what),
        def_what(first)
    )
}

fn main_in_sourced_file() -> String {
    "only the script run may define `cmd main`: a sourced file's would never run".to_owned()
}

fn outside_loop(jump: Jump) -> String {
    format!("`{}` must be in a `for` or `while` loop", jump.keyword())
}

fn return_outside_fn(code: NotFnCode) -> String {
    match code {
        NotFnCode::CmdLines => "a `return` in an expression must be in a `fn`'s code: a `cmd` returns with a `return` line of its own",
        NotFnCode::ParamDefault => "a `return` must be in a `fn`'s code, not in a parameter's default",
        NotFnCode::Subst => "a `return` must be in a `fn`'s code, not in `$(…)`, whose commands give their output",
    }
    .to_owned()
}

fn loop_around_default(jump: Jump) -> String {
    format!(
        "{}: a `default` block is a body of its own, so the loop around it doesn't count",
        outside_loop(jump)
    )
}

fn too_many_args(callee: Ustr, params: usize) -> String {
    match params {
        0 => format!("`{callee}` has no parameters: a call of it must pass no arguments"),
        1 => format!("`{callee}` has 1 parameter: a call of it must pass at most 1 argument"),
        n => format!("`{callee}` has {n} parameters: a call of it must pass at most {n} arguments"),
    }
}

fn unknown_param(callee: Ustr, name: Ustr) -> String {
    format!(
        "`{callee}` has no parameter named `{name}`: a named argument must name a parameter of the `fn` called"
    )
}

fn passed_twice(name: Ustr) -> String {
    format!("`{name}` is already passed in this call: each parameter must be passed once")
}

fn missing_arg(callee: Ustr, param: Ustr) -> String {
    format!("this call must pass `{param}`: it is a parameter of `{callee}` with no default")
}

fn missing_cmd_arg(cmd: Ustr, param: Ustr) -> String {
    format!("`{cmd}` must be given an argument for `{param}`")
}

fn too_many_cmd_args(cmd: Ustr, max: usize) -> String {
    match max {
        0 => format!("`{cmd}` takes no arguments: it must be given none"),
        1 => format!("`{cmd}` takes 1 argument: it must be given no more"),
        n => format!("`{cmd}` takes {n} arguments: it must be given no more"),
    }
}

fn unknown_flag(cmd: Ustr, flag: &str, hint: UnknownFlagHint) -> String {
    let message = format!("`{cmd}` has no flag `{flag}`");
    match hint {
        UnknownFlagHint::DidYouMean(similar) => format!("{message}: did you mean `{similar}`?"),
        UnknownFlagHint::EndFlags => {
            format!("{message}: to pass it as an argument, quote it or put `--` before it")
        }
        UnknownFlagHint::None => message,
    }
}

fn flag_name_not_fixed() -> String {
    "a flag's name must be written out, as in `--region=$x`: to pass a word that starts with `-` as an argument, quote it".to_owned()
}

fn flag_without_name(flag: &str) -> String {
    format!(
        "`{flag}` must have a name before its `=`, as in `--region=x`: to pass the word as an argument, quote it or put `--` before it"
    )
}

fn option_without_value(option: &str) -> String {
    format!("`{option}` must be given a value, as `{option}=…`")
}

fn option_before_flag(option: &str, flag: &str) -> String {
    format!("`{option}` must be given a value: if that is `{flag}`, write `{option}={flag}`")
}

fn value_attached(option: &str, value: &str) -> String {
    format!(
        "`{option}` must have a blank or `=` before its value: write `{option}={value}`, not `{option}{value}`"
    )
}

fn option_joined(option: &str, word: &str) -> String {
    format!("`{option}` takes a value, so it must be a word of its own, not part of `{word}`")
}

fn joined_with_value(word: &str) -> String {
    format!(
        "`{word}` is several switches, which must not have a value: write each as a word of its own"
    )
}

fn switch_value(switch: Ustr, found: &str) -> String {
    format!(
        "`{switch}` is a switch, whose value must be `true` or `false`, not `{}`",
        quote(found)
    )
}

fn null_value(flag: Ustr) -> String {
    format!("`{flag}` must not be null: only an option with a `?` or a default can be")
}

fn rest_twice() -> String {
    "this signature already has a `...` parameter: it must have at most one".to_owned()
}

fn not_exit_code() -> String {
    "a `cmd` must return an exit code, an int from 0 to 255".to_owned()
}

fn def_what(what: DefWhat) -> &'static str {
    match what {
        DefWhat::Cmd => "a `cmd`",
        DefWhat::Fn => "a `fn`",
        DefWhat::Global => "a `let` global",
    }
}
