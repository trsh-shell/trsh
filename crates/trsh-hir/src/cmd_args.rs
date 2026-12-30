//! Matching a call's arguments to a `cmd`'s parameters.
//!
//! [`CmdParams`] is made from a [`Signature`], and a [`Matcher`] reads a call's arguments against
//! it, one at a time: lowering does for the calls it knows, and the interpreter as any other call
//! runs, so that the rules and the messages are the same.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::OsStr;

use index_vec::IndexVec;
use trsh_diag::ErrorEmitted;
use ustr::Ustr;

use crate::error::{CallMistake, NotNum, UnknownFlagHint};
use crate::hir::{ItemType, Need, ParamType, SigName, SigParam, Signature, Subcommands};
use crate::ids::BindingId;
use crate::num_text::{NotNumText, NumText, num_from_text};

index_vec::define_index_type! {
    /// A switch's or an option's place in [`CmdParams::flags`].
    pub struct FlagIdx = u32;
    MAX_INDEX = u32::MAX as usize;
}

/// A `cmd`'s parameters, as a call's arguments are matched to them.
#[derive(Debug)]
pub struct CmdParams {
    /// The `cmd`'s name.
    pub cmd: Ustr,
    /// The positional parameters before the rest parameter, or all of them if it has none.
    pub before: Box<[PositionalParam]>,
    /// With the type of each item.
    pub rest: Option<PositionalParam>,
    pub after: Box<[PositionalParam]>,
    pub flags: IndexVec<FlagIdx, FlagParam>,
    /// The flag each long and short name is.
    by_name: HashMap<Ustr, FlagIdx>,
    subcommands: Subcommands,
}

#[derive(Debug, Clone, Copy)]
pub struct PositionalParam {
    pub name: SigName,
    /// An error if the type is not one a parameter can have.
    pub ty: Result<ItemType, ErrorEmitted>,
}

/// A switch or an option.
#[derive(Debug, Clone, Copy)]
pub struct FlagParam {
    pub name: SigName,
    pub kind: FlagKind,
    /// Whether a call must pass it.
    pub need: Need,
    /// Whether it is an option with a default, evaluated in a call that doesn't pass it.
    pub has_default: bool,
}

impl FlagParam {
    /// What it is bound to in a call that doesn't pass it.
    fn unbound<T>(&self) -> BoundFlag<T> {
        match self.kind {
            FlagKind::Switch => BoundFlag::Off,
            FlagKind::Option(Ok(ParamType::List(_))) => BoundFlag::List(Vec::new()),
            FlagKind::Option(Ok(ParamType::One(_)) | Err(_)) => BoundFlag::Omitted,
        }
    }

    /// Whether null can be its value, which leaves it out.
    fn can_be_null(&self) -> bool {
        match (self.kind, self.need) {
            (FlagKind::Option(Ok(ParamType::One(_)) | Err(_)), Need::Optional) => true,
            (FlagKind::Option(Ok(ParamType::List(_))) | FlagKind::Switch, _)
            | (FlagKind::Option(_), Need::Required) => false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum FlagKind {
    Switch,
    /// An option, with its type, or the error in that.
    Option(Result<ParamType, ErrorEmitted>),
}

/// An argument of a call, or the part of one that is a flag's value.
pub trait ArgText {
    /// Where an argument is.
    type Place: Clone + PartialEq;
    /// What a parameter that it passes is bound to.
    type Value;

    /// Its text; `None` if that is only known when the call runs.
    fn text(&self) -> Option<Cow<'_, str>>;

    /// Whether it is known to be null, which has no text.
    fn is_null(&self) -> bool;

    /// Where the argument is.
    fn place(&self) -> Self::Place;

    /// It as a value of the type `ty`, that of `param`.
    fn value(&self, param: Ustr, ty: Result<ItemType, ErrorEmitted>)
    -> Result<Self::Value, NotNum>;

    /// It as the state of `switch`.
    fn switch_state(&self, switch: Ustr) -> Result<Self::Value, CallMistake>;
}

/// An argument of a call.
#[derive(Debug, Clone)]
pub struct CmdArg<V> {
    /// The whole of it.
    pub arg: V,
    /// What it is as a flag, if it is written as one.
    pub flag: Option<FlagArg<V>>,
}

/// An argument written as a flag.
#[derive(Debug, Clone)]
pub enum FlagArg<V> {
    /// `--`, after which nothing is a flag.
    End,
    /// `-v`, `-vq`, `--region` or `--region=x`.
    Flag {
        /// With its dashes.
        name: Box<str>,
        value: Option<V>,
    },
    /// One whose name isn't written out, as `--$name`.
    NameNotFixed,
}

/// A call's arguments, matched to the parameters they pass.
pub struct Matched<V: ArgText> {
    pub flags: Vec<PassedFlag<V>>,
    /// The flags that are given each item of a list that isn't known, so that they may be passed
    /// or not.
    pub spread: Vec<FlagIdx>,
    pub positionals: Vec<V>,
}

/// A flag a call passes.
pub struct PassedFlag<V: ArgText> {
    pub flag: FlagIdx,
    pub value: FlagValue<V>,
    /// The argument that names it.
    pub at: V::Place,
}

/// What a call gives a flag.
pub enum FlagValue<V: ArgText> {
    /// Nothing, as `--dry`: it is a switch.
    On,
    /// A switch's state.
    Switch(V::Value),
    Option(V),
    /// Null, which leaves out an option that a call may leave out.
    Null(V::Place),
}

/// What a call binds a `cmd`'s parameters to.
pub struct Bound<T> {
    pub before: Vec<T>,
    pub rest: Vec<T>,
    pub after: Vec<T>,
    pub flags: BoundFlags<T>,
}

pub type BoundFlags<T> = IndexVec<FlagIdx, BoundFlag<T>>;

/// What a call binds a flag to.
pub enum BoundFlag<T> {
    /// A switch that isn't passed.
    Off,
    /// A switch without a value.
    On,
    /// A switch or an option.
    One(T),
    /// An option with a list type.
    List(Vec<T>),
    /// An option that isn't passed.
    Omitted,
}

/// The positional arguments, by the parameters they pass.
struct Split<'a, V> {
    before: &'a [V],
    rest: &'a [V],
    after: &'a [V],
}

/// What the items of a flag spread, as `--exclude=...$xs`, are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadSpread {
    /// Values of its flag.
    Flag,
    /// Arguments, since a `--` came before.
    Args,
}

/// The list of a flag spread, where its items aren't arguments of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpreadList {
    /// Only known when the call runs.
    Unknown,
    Empty,
}

/// Why a call's arguments stop being matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop<P> {
    Misuse(Misuse<P>),
    /// The argument may name a subcommand, whose the ones after it are.
    Subcommand,
}

/// A mistake in a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misuse<P> {
    pub mistake: CallMistake,
    pub at: MisuseAt<P>,
}

/// What part of a call a mistake is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MisuseAt<P> {
    Arg(P),
    /// The arguments from `first` to `last`.
    Args {
        first: P,
        last: P,
    },
    /// An argument that passes what `earlier`, another one, did.
    Repeat {
        arg: P,
        earlier: P,
    },
    /// All of it: it doesn't pass this parameter.
    Call {
        missing: BindingId,
    },
}

impl CmdParams {
    /// The parameters of `cmd`, whose signature is `signature`; or the error that leaves them
    /// unknown: a syntax error in the signature, or one in a parameter's name.
    pub fn new(
        cmd: Ustr,
        signature: &Signature,
        subcommands: Subcommands,
    ) -> Result<CmdParams, ErrorEmitted> {
        if let Some(error) = signature.syntax_error {
            return Err(error);
        }
        let mut before = Vec::new();
        let mut rest = None;
        let mut after = Vec::new();
        let mut flags = IndexVec::new();
        let mut by_name = HashMap::new();
        for param in &signature.params {
            match param {
                SigParam::Positional { name, ty } => {
                    let param = PositionalParam {
                        name: (*name)?,
                        ty: ty.unwrap_or(Ok(ItemType::Str)),
                    };
                    match rest {
                        None => before.push(param),
                        Some(_) => after.push(param),
                    }
                }
                SigParam::Rest { name, ty } => {
                    let earlier = rest.replace(PositionalParam {
                        name: (*name)?,
                        ty: ty.unwrap_or(Ok(ItemType::Str)),
                    });
                    assert!(earlier.is_none(), "a second rest parameter is an error");
                }
                SigParam::Switch { short, long } => {
                    let flag = FlagParam {
                        name: (*long)?,
                        kind: FlagKind::Switch,
                        need: Need::Optional,
                        has_default: false,
                    };
                    name_flag(&mut by_name, flags.push(flag), flag.name.spelling, *short)?;
                }
                SigParam::Option {
                    short,
                    long,
                    ty,
                    need,
                    default,
                } => {
                    let ty = ty.unwrap_or(Ok(ParamType::One(ItemType::Str)));
                    let flag = FlagParam {
                        name: (*long)?,
                        kind: FlagKind::Option(ty),
                        need: *need,
                        has_default: default.is_some(),
                    };
                    name_flag(&mut by_name, flags.push(flag), flag.name.spelling, *short)?;
                }
            }
        }
        Ok(CmdParams {
            cmd,
            before: before.into(),
            rest,
            after: after.into(),
            flags,
            by_name,
            subcommands,
        })
    }

    /// The most positional arguments a call can pass; `None` for any number.
    pub fn max_positionals(&self) -> Option<usize> {
        match self.rest {
            Some(_) => None,
            None => Some(self.before.len() + self.after.len()),
        }
    }

    fn flag(&self, name: &str) -> Option<FlagIdx> {
        let name = Ustr::from_existing(name)?;
        self.by_name.get(&name).copied()
    }

    /// Whether `args` pass each positional parameter, and no more.
    pub fn check_count<V: ArgText>(&self, args: &[V]) -> Result<(), Stop<V::Place>> {
        let mut required = self.before.iter().chain(&self.after);
        if let Some(missing) = required.nth(args.len()) {
            return Err(self.missing(missing.name));
        }
        self.check_no_more(args)
    }

    /// What a call that doesn't pass `param` has wrong.
    fn missing<P>(&self, param: SigName) -> Stop<P> {
        let mistake = CallMistake::MissingArg {
            cmd: self.cmd,
            param: param.spelling,
        };
        let missing = param.binding;
        misuse(mistake, MisuseAt::Call { missing })
    }

    /// Whether `matched` has each option that a call must pass. One whose type is an error may
    /// have been meant not to be.
    fn check_required<V: ArgText>(&self, matched: &Matched<V>) -> Result<(), Stop<V::Place>> {
        for (index, flag) in self.flags.iter_enumerated() {
            let required = match (flag.need, flag.kind) {
                (Need::Required, FlagKind::Option(Ok(_))) => true,
                (Need::Required, FlagKind::Option(Err(_)) | FlagKind::Switch)
                | (Need::Optional, _) => false,
            };
            let mut passed = matched.flags.iter().map(|passed| passed.flag);
            if required && !passed.any(|flag| flag == index) && !matched.spread.contains(&index) {
                return Err(self.missing(flag.name));
            }
        }
        Ok(())
    }

    /// Whether `args`, positional arguments, are no more than its positional parameters.
    pub fn check_no_more<V: ArgText>(&self, args: &[V]) -> Result<(), Stop<V::Place>> {
        let Some(max) = self.max_positionals() else {
            return Ok(());
        };
        match (&args[max.min(args.len())..], self.subcommands) {
            ([], _) => Ok(()),
            ([..], Subcommands::Some) => Err(Stop::Subcommand),
            ([first, ..], Subcommands::None) => {
                let last = args.last().expect("there are too many arguments");
                let mistake = CallMistake::TooManyArgs { cmd: self.cmd, max };
                let (first, last) = (first.place(), last.place());
                Err(misuse(mistake, MisuseAt::Args { first, last }))
            }
        }
    }

    /// What a call that passes `matched` binds the parameters to, if it passes each that it must
    /// and each value is of its parameter's type.
    pub fn bind<V: ArgText>(&self, matched: Matched<V>) -> Result<Bound<V::Value>, Stop<V::Place>> {
        self.check_count(&matched.positionals)?;
        self.check_required(&matched)?;
        let args = self.split(&matched.positionals);
        let rest = self.rest.iter().flat_map(|rest| {
            let items = args.rest.iter();
            items.map(move |item| rest.read(item))
        });
        Ok(Bound {
            before: read_each(&self.before, args.before)?,
            rest: rest.collect::<Result<_, _>>()?,
            after: read_each(&self.after, args.after)?,
            flags: self.bind_flags(matched.flags)?,
        })
    }

    fn bind_flags<V: ArgText>(
        &self,
        passed: Vec<PassedFlag<V>>,
    ) -> Result<BoundFlags<V::Value>, Stop<V::Place>> {
        let unbound = self.flags.iter().map(FlagParam::unbound);
        let mut bound: BoundFlags<_> = unbound.collect();
        for PassedFlag { flag, value, at: _ } in passed {
            let FlagParam { name, kind, .. } = self.flags[flag];
            let value = match value {
                FlagValue::On => {
                    bound[flag] = BoundFlag::On;
                    continue;
                }
                FlagValue::Null(_) => continue,
                FlagValue::Switch(state) => state,
                FlagValue::Option(arg) => {
                    let FlagKind::Option(ty) = kind else {
                        panic!("only an option has a type");
                    };
                    let item = ty.map(|(ParamType::One(item) | ParamType::List(item))| item);
                    typed_value(name, item, &arg)?
                }
            };
            match &mut bound[flag] {
                BoundFlag::List(items) => items.push(value),
                once
                @ (BoundFlag::Off | BoundFlag::On | BoundFlag::One(_) | BoundFlag::Omitted) => {
                    *once = BoundFlag::One(value);
                }
            }
        }
        Ok(bound)
    }

    /// `args`, whose number was checked, by the parameters they pass.
    fn split<'a, V>(&self, args: &'a [V]) -> Split<'a, V> {
        let (before, others) = args.split_at(self.before.len());
        let (rest, after) = others.split_at(others.len() - self.after.len());
        Split {
            before,
            rest,
            after,
        }
    }

    /// What to say of `name`, a flag it doesn't have.
    fn unknown_flag(&self, name: &str) -> CallMistake {
        let hint = match self.similar_flag(name) {
            Some(flag) => UnknownFlagHint::DidYouMean(flag),
            None if self.max_positionals() == Some(0) => UnknownFlagHint::None,
            None => UnknownFlagHint::EndFlags,
        };
        CallMistake::UnknownFlag {
            cmd: self.cmd,
            flag: name.into(),
            hint,
        }
    }

    /// The flag `name` was most likely meant to be, if one is close: the same name with another
    /// number of dashes, one it starts, or one a few letters away.
    fn similar_flag(&self, name: &str) -> Option<Ustr> {
        let bare = name.trim_start_matches('-');
        if bare.is_empty() {
            return None;
        }
        let distance = |flag: &str| {
            let flag = flag.trim_start_matches('-');
            if flag == bare {
                Some(0)
            } else if flag.len() == 1 || bare.len() == 1 {
                None
            } else if flag.starts_with(bare) {
                Some(1)
            } else {
                let distance = strsim::damerau_levenshtein(flag, bare);
                (distance <= bare.len().max(3) / 3).then_some(distance)
            }
        };
        let mut flags: Vec<Ustr> = self.by_name.keys().copied().collect();
        flags.sort_unstable();
        let close = flags
            .into_iter()
            .filter_map(|flag| Some((distance(&flag)?, flag)));
        close
            .min_by_key(|(distance, _)| *distance)
            .map(|(_, flag)| flag)
    }
}

/// What text is, as a value of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypedText<'a> {
    /// Any text, or bytes that aren't UTF-8.
    Str(&'a OsStr),
    Num(NumText<'a>),
}

impl ItemType {
    /// `text`, which is given to `param`, as a value of this type.
    pub fn parse(self, param: Ustr, text: &OsStr) -> Result<TypedText<'_>, NotNum> {
        match self {
            ItemType::Str => Ok(TypedText::Str(text)),
            ItemType::Num => {
                let num = text.to_str().ok_or(NotNumText::NotNumber);
                num.and_then(num_from_text)
                    .map(TypedText::Num)
                    .map_err(|why| NotNum {
                        param,
                        found: text.to_string_lossy().into(),
                        why,
                    })
            }
        }
    }
}

/// Records that `long` and `short` name the flag at `index`.
fn name_flag(
    by_name: &mut HashMap<Ustr, FlagIdx>,
    index: FlagIdx,
    long: Ustr,
    short: Option<Result<Ustr, ErrorEmitted>>,
) -> Result<(), ErrorEmitted> {
    let earlier = by_name.insert(long, index);
    assert!(earlier.is_none(), "a second long flag is an error");
    if let Some(short) = short {
        let earlier = by_name.insert(short?, index);
        assert!(earlier.is_none(), "a second short flag is an error");
    }
    Ok(())
}

impl PositionalParam {
    fn read<V: ArgText>(&self, arg: &V) -> Result<V::Value, Stop<V::Place>> {
        typed_value(self.name, self.ty, arg)
    }
}

/// `args`, each as a value of its parameter's type.
fn read_each<V: ArgText>(
    params: &[PositionalParam],
    args: &[V],
) -> Result<Vec<V::Value>, Stop<V::Place>> {
    let args = params.iter().zip(args);
    args.map(|(param, arg)| param.read(arg)).collect()
}

/// `arg` as a value of the type `ty`, that of `param`.
fn typed_value<V: ArgText>(
    param: SigName,
    ty: Result<ItemType, ErrorEmitted>,
    arg: &V,
) -> Result<V::Value, Stop<V::Place>> {
    arg.value(param.spelling, ty)
        .map_err(|not_num| misuse(CallMistake::NotNum(not_num), MisuseAt::Arg(arg.place())))
}

/// `text`, the value given to `switch`, as its state.
pub fn parse_switch_state(switch: Ustr, text: &str) -> Result<bool, CallMistake> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(CallMistake::SwitchValue {
            switch,
            found: text.into(),
        }),
    }
}

fn misuse<P>(mistake: CallMistake, at: MisuseAt<P>) -> Stop<P> {
    Stop::Misuse(Misuse { mistake, at })
}

/// Reads a call's arguments, in order.
pub struct Matcher<'p, V: ArgText> {
    params: &'p CmdParams,
    reading: Reading,
    /// The option just read, which takes the next argument as its value.
    taking: Option<Taking<V::Place>>,
    matched: Matched<V>,
}

/// Whether an argument written as a flag is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    Flags,
    /// Not after `--`.
    ArgsOnly,
}

struct Taking<P> {
    flag: FlagIdx,
    /// As it is written, `-r` or `--region`.
    written: Box<str>,
    at: P,
}

impl<'p, V: ArgText> Matcher<'p, V> {
    pub fn new(params: &'p CmdParams) -> Self {
        Matcher {
            params,
            reading: Reading::Flags,
            taking: None,
            matched: Matched {
                flags: Vec::new(),
                spread: Vec::new(),
                positionals: Vec::new(),
            },
        }
    }

    /// Whether the next argument may be a flag.
    pub(crate) fn reading(&self) -> Reading {
        self.reading
    }

    /// The positional arguments read so far.
    pub fn into_positionals(self) -> Vec<V> {
        self.matched.positionals
    }

    /// Reads the next argument.
    pub fn read(&mut self, CmdArg { arg, flag }: CmdArg<V>) -> Result<(), Stop<V::Place>> {
        if let Some(option) = self.taking.take() {
            return match flag {
                Some(flag) => Err(option_before_flag(option, flag, &arg)),
                None => self.pass(option.flag, option_value(arg), option.at),
            };
        }
        match flag {
            Some(flag) if self.reading == Reading::Flags => self.read_flag(flag, arg.place()),
            Some(_) | None => self.read_positional(arg),
        }
    }

    /// Reads the next argument, `arg`, that gives the flag `name` each item of `list`.
    pub fn read_flag_spread(
        &mut self,
        name: &str,
        arg: &V,
        list: SpreadList,
    ) -> Result<ReadSpread, Stop<V::Place>> {
        if let Some(option) = self.taking.take() {
            let (name, value) = (name.into(), None);
            return Err(option_before_flag(
                option,
                FlagArg::Flag { name, value },
                arg,
            ));
        }
        if self.reading == Reading::ArgsOnly {
            return Ok(ReadSpread::Args);
        }
        match self.params.flag(name) {
            Some(flag) => match list {
                SpreadList::Unknown => self.matched.spread.push(flag),
                SpreadList::Empty => {}
            },
            None => self.read_joined(name, Some(arg), arg.place())?,
        }
        Ok(ReadSpread::Flag)
    }

    /// What the arguments pass, once all are read.
    pub fn finish(self) -> Result<Matched<V>, Stop<V::Place>> {
        match self.taking {
            Some(Taking { written, at, .. }) => {
                let mistake = CallMistake::OptionWithoutValue { option: written };
                Err(misuse(mistake, MisuseAt::Arg(at)))
            }
            None => Ok(self.matched),
        }
    }

    fn read_positional(&mut self, arg: V) -> Result<(), Stop<V::Place>> {
        if self.params.subcommands == Subcommands::Some
            && self.params.max_positionals() == Some(self.matched.positionals.len())
        {
            return Err(Stop::Subcommand);
        }
        self.matched.positionals.push(arg);
        Ok(())
    }

    fn read_flag(&mut self, flag: FlagArg<V>, at: V::Place) -> Result<(), Stop<V::Place>> {
        let (name, value) = match flag {
            FlagArg::End => {
                self.reading = Reading::ArgsOnly;
                return Ok(());
            }
            FlagArg::NameNotFixed => {
                return Err(misuse(CallMistake::FlagNameNotFixed, MisuseAt::Arg(at)));
            }
            FlagArg::Flag { name, value } => (name, value),
        };
        let Some(flag) = self.params.flag(&name) else {
            return self.read_joined(&name, value.as_ref(), at);
        };
        match (self.params.flags[flag].kind, value) {
            (FlagKind::Switch, value) => self.read_switch(flag, value, at),
            (FlagKind::Option(_), Some(value)) => self.pass(flag, option_value(value), at),
            (FlagKind::Option(_), None) => {
                self.taking = Some(Taking {
                    flag,
                    written: name,
                    at,
                });
                Ok(())
            }
        }
    }

    fn read_switch(
        &mut self,
        flag: FlagIdx,
        value: Option<V>,
        at: V::Place,
    ) -> Result<(), Stop<V::Place>> {
        let value = match value {
            None => FlagValue::On,
            Some(null) if null.is_null() => FlagValue::Null(null.place()),
            Some(value) => {
                let state = value.switch_state(self.params.flags[flag].name.spelling);
                FlagValue::Switch(
                    state.map_err(|mistake| misuse(mistake, MisuseAt::Arg(at.clone())))?,
                )
            }
        };
        self.pass(flag, value, at)
    }

    /// Switches in one word, `-vq`. The `cmd` has no flag named `word`, the whole of it.
    fn read_joined(
        &mut self,
        word: &str,
        value: Option<&V>,
        at: V::Place,
    ) -> Result<(), Stop<V::Place>> {
        if value.is_some() && word.bytes().all(|byte| byte == b'-') {
            let mistake = CallMistake::FlagWithoutName { flag: word.into() };
            return Err(misuse(mistake, MisuseAt::Arg(at)));
        }
        let switches = match (self.joined_switches(word), value) {
            (Ok(switches), None) => switches,
            (Ok(_), Some(_)) => {
                let mistake = CallMistake::JoinedWithValue { word: word.into() };
                return Err(misuse(mistake, MisuseAt::Arg(at)));
            }
            (Err(mistake), _) => return Err(misuse(mistake, MisuseAt::Arg(at))),
        };
        switches
            .into_iter()
            .try_for_each(|switch| self.pass(switch, FlagValue::On, at.clone()))
    }

    fn joined_switches(&self, word: &str) -> Result<Vec<FlagIdx>, CallMistake> {
        let unknown = |flag: &str| Err(self.params.unknown_flag(flag));
        let letters = word.trim_start_matches('-');
        if word.starts_with("--")
            || letters.chars().count() < 2
            || self.params.flag(&format!("--{letters}")).is_some()
        {
            return unknown(word);
        }
        let mut switches = Vec::new();
        for (at, letter) in letters.char_indices() {
            let written = format!("-{letter}");
            let Some(flag) = self.params.flag(&written) else {
                return unknown(if at == 0 { word } else { &written });
            };
            match self.params.flags[flag].kind {
                FlagKind::Switch => switches.push(flag),
                FlagKind::Option(_) if at == 0 => {
                    return Err(CallMistake::ValueAttached {
                        option: written.into(),
                        value: letters[letter.len_utf8()..].into(),
                    });
                }
                FlagKind::Option(_) => {
                    return Err(CallMistake::OptionJoined {
                        option: written.into(),
                        word: word.into(),
                    });
                }
            }
        }
        Ok(switches)
    }

    /// Passes `flag`, which only an option with a list type may be more than once. A null item of a
    /// spread doesn't pass it.
    fn pass(
        &mut self,
        flag: FlagIdx,
        value: FlagValue<V>,
        at: V::Place,
    ) -> Result<(), Stop<V::Place>> {
        let FlagParam { name, kind, .. } = self.params.flags[flag];
        let once = match kind {
            FlagKind::Switch | FlagKind::Option(Ok(ParamType::One(_))) => true,
            FlagKind::Option(Ok(ParamType::List(_)) | Err(_)) => false,
        };
        let is_null = |value: &FlagValue<V>| matches!(value, FlagValue::Null(_));
        let is_repeat = |passed: &&PassedFlag<V>| {
            let null_item = passed.at == at && (is_null(&passed.value) || is_null(&value));
            passed.flag == flag && !null_item
        };
        let mut flags = self.matched.flags.iter();
        if let Some(earlier) = flags.find(|passed| once && is_repeat(passed)) {
            let earlier = earlier.at.clone();
            let mistake = CallMistake::PassedTwice(name.spelling);
            let at = if earlier == at {
                MisuseAt::Arg(at)
            } else {
                MisuseAt::Repeat { arg: at, earlier }
            };
            return Err(misuse(mistake, at));
        }
        if let FlagValue::Null(null) = &value
            && !self.params.flags[flag].can_be_null()
        {
            let mistake = CallMistake::NullValue(name.spelling);
            return Err(misuse(mistake, MisuseAt::Arg(null.clone())));
        }
        self.matched.flags.push(PassedFlag { flag, value, at });
        Ok(())
    }
}

/// `value`, given to an option.
fn option_value<V: ArgText>(value: V) -> FlagValue<V> {
    if value.is_null() {
        FlagValue::Null(value.place())
    } else {
        FlagValue::Option(value)
    }
}

/// `option` followed by `arg`, written as the flag `flag`, which isn't its value.
fn option_before_flag<V: ArgText>(
    option: Taking<V::Place>,
    flag: FlagArg<V>,
    arg: &V,
) -> Stop<V::Place> {
    let Taking {
        written: option,
        at: first,
        ..
    } = option;
    let mistake = match flag {
        FlagArg::End => CallMistake::OptionBeforeFlag {
            option,
            flag: "--".into(),
        },
        FlagArg::Flag { name, .. } => CallMistake::OptionBeforeFlag {
            option,
            flag: arg.text().map_or(name, Into::into),
        },
        FlagArg::NameNotFixed => CallMistake::OptionWithoutValue { option },
    };
    misuse(
        mistake,
        MisuseAt::Args {
            first,
            last: arg.place(),
        },
    )
}
