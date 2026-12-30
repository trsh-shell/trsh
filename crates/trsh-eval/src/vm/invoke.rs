//! Building an invocation, and running it.

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::rc::Rc;

use trsh_hir::{
    ArgText, Bound, BoundFlag, CmdCode, CmdParams, CommandScopeId, DefId, DefKind, Fd, FileId,
    FlagParam, InvocationId, Matched, Matcher, Misuse, MisuseAt, Need, NeededVar, RedirectOp,
    SpreadList, Stop,
};
use trsh_syntax::starts_flag;
use ustr::Ustr;

use super::code::{Origin, Pc, Reg, Tail, Target};
use super::machine::{
    Completion, Event, FiberId, Frame, Machine, Park, Return, Scope, Slot, Step, Stepped,
    WrittenBy, optional,
};
use super::streams::{Stream, Streams};
use crate::builtin::{self, BuiltinCmd};
use crate::cmd::{PushedArg, ReadArg, Written, reject_unsupported};
use crate::error::{OpenFor, RuntimeError, RuntimeErrorKind, Span};
use crate::format::TextError;
use crate::invocation::{ArgValue, Resolved, arg_text, look_up_head, looks_like_assignment};
use crate::program::{Program, wait_for};
use crate::redirect::{Feed, HereString, here_string_bytes, open_error, open_file, target_path};
use crate::run::valid;
use crate::value::{Value, ValueKind};

/// An invocation being built.
pub(crate) struct Pending<'io> {
    command: Option<Resolved>,
    env: Vec<(OsString, OsString)>,
    args: Vec<PushedArg>,
    /// Its streams, redirected; `None` before its first redirect.
    streams: Option<Streams<'io>>,
    feeds: Vec<Feed>,
}

impl Pending<'_> {
    pub(crate) fn new(target: Option<Target>) -> Self {
        Pending {
            command: target.map(|target| match target {
                Target::Def(def) => Resolved::Def(def),
                Target::Program(name) => Resolved::Program(OsString::from(name.as_str())),
            }),
            env: Vec::new(),
            args: Vec::new(),
            streams: None,
            feeds: Vec::new(),
        }
    }

    pub(crate) fn push(
        &mut self,
        value: &Value,
        written: Written,
        origin: Origin,
    ) -> Result<(), RuntimeErrorKind> {
        let text = arg_text(value).map_err(RuntimeErrorKind::ArgKind)?;
        self.args.push(PushedArg {
            text,
            num: value.num(),
            written,
            origin,
        });
        Ok(())
    }

    /// Passes the flag `name` with `value`, as text in the same word.
    pub(crate) fn push_flag_value(
        &mut self,
        name: Ustr,
        value: &Value,
        origin: Origin,
    ) -> Result<(), RuntimeErrorKind> {
        let written = match value.kind() {
            ValueKind::Str | ValueKind::Num | ValueKind::Bool | ValueKind::Bytes => Written::Flag,
            ValueKind::Null => Written::FlagNull,
            kind @ (ValueKind::List | ValueKind::Map) => Written::FlagValueKind(kind),
        };
        let mut text = OsString::from(format!("{name}="));
        match arg_text(value) {
            Ok(value) => text.push(value),
            Err(_) => text.push(
                &*value
                    .to_text()
                    .map_err(|TextError::NotUtf8| RuntimeErrorKind::NonUtf8Text)?,
            ),
        }
        self.args.push(PushedArg {
            text,
            num: value.num(),
            written,
            origin,
        });
        Ok(())
    }
}

fn texts(args: Vec<PushedArg>) -> Vec<OsString> {
    args.into_iter().map(|arg| arg.text).collect()
}

fn spread_items(value: &Value) -> Result<&[Value], RuntimeErrorKind> {
    match value {
        Value::List(items) => Ok(items),
        Value::Str(_)
        | Value::Num(_)
        | Value::Bool(_)
        | Value::Null
        | Value::Map(_)
        | Value::Bytes(_) => Err(RuntimeErrorKind::SpreadNotList(value.kind())),
    }
}

/// What the parameter `flag`, which a call binds to `bound`, starts as.
fn flag_slot(flag: &FlagParam, bound: BoundFlag<Value>) -> Slot {
    Slot::Value(match bound {
        BoundFlag::Off => Value::Bool(false),
        BoundFlag::On => Value::Bool(true),
        BoundFlag::One(value) => value,
        BoundFlag::List(items) => Value::List(items.into()),
        BoundFlag::Omitted if flag.has_default => return Slot::Omitted,
        BoundFlag::Omitted => {
            assert_eq!(flag.need, Need::Optional, "a required option is passed");
            Value::Null
        }
    })
}

/// An invocation's here-strings, being fed.
#[derive(Default)]
pub(crate) struct FeedGroup {
    running: Cell<usize>,
    error: RefCell<Option<RuntimeError>>,
    /// The fiber that waits for them.
    waiter: Cell<Option<FiberId>>,
}

impl FeedGroup {
    /// Counts one that ended with `result`. Gives the fiber to wake, after the last.
    pub(crate) fn done(&self, result: Result<(), RuntimeError>) -> Option<FiberId> {
        self.running.set(self.running.get() - 1);
        if let Err(error) = result {
            self.error.borrow_mut().get_or_insert(error);
        }
        if self.running.get() == 0 {
            self.waiter.take()
        } else {
            None
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running.get() > 0
    }

    /// Makes the last to end wake `fiber`.
    pub(crate) fn wake_when_done(&self, fiber: FiberId) {
        let earlier = self.waiter.replace(Some(fiber));
        assert!(earlier.is_none(), "one fiber waits for its here-strings");
    }

    pub(crate) fn result(&self) -> Result<(), RuntimeError> {
        self.error.take().map_or(Ok(()), Err)
    }
}

impl<'io> Machine<'_, '_, 'io> {
    /// The invocation `fiber` is building.
    pub(crate) fn pending(&mut self, fiber: FiberId) -> &mut Pending<'io> {
        match self.fibers[fiber].scopes.last_mut() {
            Some(Scope::Invocation(pending)) => pending,
            Some(Scope::Capture { .. } | Scope::Feeds(_)) | None => {
                panic!("an invocation is being built")
            }
        }
    }

    /// Passes an argument, or more, to the invocation `fiber` is building.
    pub(crate) fn push(
        &mut self,
        fiber: FiberId,
        push: impl FnOnce(&mut Pending<'io>, Origin) -> Result<(), RuntimeErrorKind>,
    ) -> Result<(), RuntimeError> {
        let origin = self.origin(fiber);
        push(self.pending(fiber), origin).map_err(|kind| self.error(fiber, kind))
    }

    /// Passes `value` as an argument that is never a flag.
    pub(crate) fn push_value(&mut self, fiber: FiberId, value: &Value) -> Result<(), RuntimeError> {
        if let Value::Null = value
            && self.next_may_be_option_value(fiber)
        {
            return self.push(fiber, |pending, origin| {
                pending.args.push(PushedArg {
                    text: OsString::new(),
                    num: None,
                    written: Written::Null,
                    origin,
                });
                Ok(())
            });
        }
        self.push(fiber, |pending, origin| {
            pending.push(value, Written::Value, origin)
        })
    }

    /// Whether the next argument may be the value of an option of a `cmd`, as in `--tag $tag`.
    fn next_may_be_option_value(&mut self, fiber: FiberId) -> bool {
        let may_take_next = |args: &[PushedArg]| args.last().is_some_and(PushedArg::may_take_next);
        self.calls_block(fiber) && may_take_next(&self.pending(fiber).args)
    }

    /// Whether the invocation being built calls a `cmd` with a block, which reads flags.
    fn calls_block(&mut self, fiber: FiberId) -> bool {
        let interp = self.interp;
        let Some(Resolved::Def(def)) = self.pending(fiber).command else {
            return false;
        };
        let DefKind::Cmd { code, .. } = &interp.def(def).kind else {
            panic!("a command runs a `cmd`");
        };
        match code {
            CmdCode::Block(_) => true,
            CmdCode::Extern(_) => false,
        }
    }

    /// Passes the flag `name` once for each item of a list, with the item as its value. A `cmd`
    /// reads one with no items too, since it ends what is before it, as in
    /// `--region --exclude=...$xs`, and decides itself what an item with no text means.
    pub(crate) fn push_flag_spread(
        &mut self,
        fiber: FiberId,
        name: Ustr,
        items: &Value,
    ) -> Result<(), RuntimeError> {
        let items = spread_items(items).map_err(|kind| self.error(fiber, kind))?;
        let calls_block = self.calls_block(fiber);
        if items.is_empty() && calls_block {
            let origin = self.origin(fiber);
            self.pending(fiber).args.push(PushedArg {
                text: name.as_str().into(),
                num: None,
                written: Written::FlagSpread,
                origin,
            });
        }
        items.iter().try_for_each(|item| {
            self.push(fiber, |pending, origin| {
                if !calls_block {
                    arg_text(item).map_err(RuntimeErrorKind::ArgKind)?;
                }
                pending.push_flag_value(name, item, origin)
            })
        })
    }

    pub(crate) fn push_spread(
        &mut self,
        fiber: FiberId,
        value: &Value,
    ) -> Result<(), RuntimeError> {
        let items = spread_items(value).map_err(|kind| self.error(fiber, kind))?;
        self.push_items(fiber, items)
    }

    /// Passes the items of a list, read as a command line.
    fn push_items(&mut self, fiber: FiberId, items: &[Value]) -> Result<(), RuntimeError> {
        for item in items {
            self.push_value(fiber, item)?;
            let args = &mut self.pending(fiber).args;
            let arg = args.last_mut().expect("an argument was passed");
            if arg.num.is_none() && starts_flag(arg.text.as_bytes()) {
                arg.written = Written::Flag;
            }
        }
        Ok(())
    }

    pub(crate) fn push_env(
        &mut self,
        fiber: FiberId,
        name: OsString,
        value: Reg,
    ) -> Result<(), RuntimeErrorKind> {
        let value = match optional(self.slot(fiber, value)) {
            Some(value) => arg_text(value).map_err(RuntimeErrorKind::EnvValueKind)?,
            None => OsString::new(),
        };
        self.pending(fiber).env.push((name, value));
        Ok(())
    }

    pub(crate) fn resolve_head(
        &mut self,
        fiber: FiberId,
        scope: CommandScopeId,
        head: Value,
    ) -> Result<(), RuntimeError> {
        let scope = &self.code(fiber).body.command_scopes[scope];
        let head = ArgValue {
            value: head,
            span: self.origin_span(fiber),
        };
        let command = look_up_head(scope, head)?;
        if let Resolved::Def(def) = command {
            self.check_needs(fiber, def)?;
        }
        self.pending(fiber).command = Some(command);
        Ok(())
    }

    /// Checks that each variable `cmd`, which a head known only now names, needs is declared.
    fn check_needs(&mut self, fiber: FiberId, cmd: DefId) -> Result<(), RuntimeError> {
        let Some(need) = self.undeclared_need(fiber, cmd) else {
            return Ok(());
        };
        let NeededVar {
            binding,
            captured_by,
        } = need;
        Err(RuntimeError::command_too_early(
            self.interp.def_name(cmd),
            self.interp.binding(cmd.file, binding).name,
            (captured_by != cmd).then(|| self.interp.def_name(captured_by)),
            self.origin_span(fiber),
            self.interp.binding_span(cmd.file, binding),
        ))
    }

    pub(crate) fn resolve_spread_head(
        &mut self,
        fiber: FiberId,
        scope: CommandScopeId,
        items: &Value,
    ) -> Result<(), RuntimeError> {
        let items = spread_items(items).map_err(|kind| self.error(fiber, kind))?;
        let [head, args @ ..] = items else {
            return Err(self.error(fiber, RuntimeErrorKind::EmptyHead));
        };
        self.resolve_head(fiber, scope, head.clone())?;
        self.push_items(fiber, args)
    }

    /// Applies a redirect to the invocation being built.
    pub(crate) fn redirect(&mut self, fiber: FiberId, op: RedirectOp, target: Reg) -> Stepped {
        if self.pending(fiber).streams.is_none() {
            let streams = Streams::clone(self.streams(fiber));
            self.pending(fiber).streams = Some(streams);
        }
        let open = match op {
            RedirectOp::Out(_) | RedirectOp::All => OpenFor::Write,
            RedirectOp::Append(_) | RedirectOp::AllAppend => OpenFor::Append,
            RedirectOp::In => OpenFor::Read,
            RedirectOp::Dup { from, to } => {
                let streams = self.redirected(fiber);
                let copy = streams.get(to).clone();
                streams.set(from, copy);
                return Ok(Step::Next);
            }
            RedirectOp::HereString => return self.here_string(fiber, target),
        };
        let value = self.take(fiber, target);
        let path = target_path(&value).map_err(|kind| self.error(fiber, kind))?;
        let full = self.interp.env.cwd.join(&path);
        Ok(self.wait(fiber, async move {
            let file = open_file(full, open).await;
            Completion::Opened { file, op, path }
        }))
    }

    fn redirected(&mut self, fiber: FiberId) -> &mut Streams<'io> {
        let streams = &mut self.pending(fiber).streams;
        streams.as_mut().expect("a redirect copies the streams")
    }

    pub(crate) fn opened(
        &mut self,
        fiber: FiberId,
        op: RedirectOp,
        path: PathBuf,
        file: io::Result<OwnedFd>,
    ) -> Result<(), RuntimeError> {
        let (fds, open): (&[Fd], _) = match &op {
            RedirectOp::Out(fd) => (std::slice::from_ref(fd), OpenFor::Write),
            RedirectOp::Append(fd) => (std::slice::from_ref(fd), OpenFor::Append),
            RedirectOp::In => (&[Fd::Stdin], OpenFor::Read),
            RedirectOp::All => (&[Fd::Stdout, Fd::Stderr], OpenFor::Write),
            RedirectOp::AllAppend => (&[Fd::Stdout, Fd::Stderr], OpenFor::Append),
            RedirectOp::HereString | RedirectOp::Dup { .. } => panic!("it opens no file"),
        };
        let file = file.map_err(|error| open_error(path, open, error, self.origin_span(fiber)))?;
        let stream = Stream::owned(file);
        for &fd in fds {
            self.redirected(fiber).set(fd, stream.clone());
        }
        Ok(())
    }

    fn here_string(&mut self, fiber: FiberId, target: Reg) -> Stepped {
        let value = self.take(fiber, target);
        let bytes = here_string_bytes(&value).map_err(|kind| self.error(fiber, kind))?;
        let HereString { reader, feed } = HereString::open(bytes, self.origin_span(fiber))
            .map_err(|error| self.error(fiber, RuntimeErrorKind::Stdio(error)))?;
        self.redirected(fiber).stdin = Stream::owned(reader);
        self.pending(fiber).feeds.push(feed);
        Ok(Step::Next)
    }

    /// Runs the invocation built. Inlined into the instruction loop, it made the `fib_16`
    /// benchmark about 5% slower, in 8 alternating runs.
    #[inline(never)]
    pub(crate) fn run_invocation(&mut self, fiber: FiberId, tail: Tail) -> Stepped {
        let Some(Scope::Invocation(pending)) = self.fibers[fiber].scopes.pop() else {
            panic!("an invocation is being built");
        };
        let Pending {
            command,
            env,
            args,
            streams,
            feeds,
        } = pending;
        let own = match tail {
            Tail::Tail => self.frame_mut(fiber).streams.take(),
            Tail::NotTail => None,
        };
        let streams = match (streams, own) {
            (Some(redirected), _) => redirected,
            (None, Some(own)) => Rc::unwrap_or_clone(own),
            (None, None) => Streams::clone(self.streams(fiber)),
        };
        if !feeds.is_empty() {
            self.start_feeds(fiber, feeds);
        }
        match command.expect("an invocation's head is known when it runs") {
            Resolved::Def(def) => self.run_def(fiber, def, args, &env, streams),
            Resolved::Program(name) => self.run_program(fiber, name, &texts(args), &env, streams),
        }
    }

    fn start_feeds(&mut self, fiber: FiberId, feeds: Vec<Feed>) {
        let group = Rc::new(FeedGroup::default());
        group.running.set(feeds.len());
        for feed in feeds {
            let group = Rc::clone(&group);
            self.wait_apart(async move { Event::Fed(group, feed.run().await) });
        }
        self.fibers[fiber].scopes.push(Scope::Feeds(group));
    }

    pub(crate) fn join_feeds(&mut self, fiber: FiberId) -> Stepped {
        let Some(Scope::Feeds(group)) = self.fibers[fiber].scopes.pop() else {
            panic!("an invocation's here-strings are being fed");
        };
        if !group.is_running() {
            group.result()?;
            return Ok(Step::Next);
        }
        group.wake_when_done(fiber);
        self.park(fiber, Park::Feeds { ran: Ok(()) });
        Ok(Step::Stop)
    }

    fn invocation_id(&self, fiber: FiberId) -> InvocationId {
        match self.origin(fiber) {
            Origin::Invocation(id) => id,
            Origin::None | Origin::Expr(_) | Origin::Arg(_) | Origin::Pipeline { .. } => {
                panic!("an invocation runs")
            }
        }
    }

    /// Where the head of the invocation `fiber` is running is.
    pub(crate) fn head_span(&self, fiber: FiberId) -> Span {
        let code = self.code(fiber);
        let head = &code.body.invocations[self.invocation_id(fiber)].head;
        code.span(Origin::Arg(valid(head.as_ref()).arg))
    }

    fn run_program(
        &mut self,
        fiber: FiberId,
        name: OsString,
        args: &[OsString],
        env: &[(OsString, OsString)],
        streams: Streams<'io>,
    ) -> Stepped {
        let body = self.code(fiber).body;
        let program = Program {
            name: &name,
            args,
            env_assigns: env,
            looks_like: looks_like_assignment(body, &body.invocations[self.invocation_id(fiber)]),
        };
        let started = streams
            .for_program()
            .map_err(RuntimeErrorKind::Stdio)
            .and_then(|(streams, drains)| {
                Ok((self.interp.start_program(&program, streams)?, drains))
            });
        let (child, drains) =
            started.map_err(|kind| RuntimeError::new(kind, self.head_span(fiber)))?;
        Ok(self.wait(fiber, async move {
            let (ran, drained) = tokio::join!(wait_for(&name, child), drains.run());
            Completion::Program { ran, drained }
        }))
    }

    pub(crate) fn program_done(
        &self,
        fiber: FiberId,
        ran: Result<(), RuntimeErrorKind>,
        drained: io::Result<()>,
    ) -> Result<(), RuntimeError> {
        drained.map_err(|error| self.error(fiber, RuntimeErrorKind::Write(error)))?;
        ran.map_err(|kind| RuntimeError::new(kind, self.head_span(fiber)))
    }

    fn run_def(
        &mut self,
        fiber: FiberId,
        def: DefId,
        args: Vec<PushedArg>,
        env: &[(OsString, OsString)],
        streams: Streams<'io>,
    ) -> Stepped {
        let DefKind::Cmd { code, .. } = &self.interp.def(def).kind else {
            panic!("a command runs a `cmd`");
        };
        let params = self.compiled.cmd_params(def);
        if let CmdCode::Extern(_) = code {
            params
                .check_count(&args)
                .map_err(|stop| self.call_error(fiber, stop))?;
            let cmd = self.interp.script.builtins().cmd(def);
            return self.run_builtin(fiber, cmd, &args, &streams);
        }
        reject_unsupported(self.code(fiber).body, self.invocation_id(fiber));
        assert!(
            env.is_empty(),
            "variables set for a `cmd` aren't supported yet"
        );
        let bound = self.match_args(fiber, params, args)?;
        let (depth, link) = self
            .call_link(fiber, def)
            .map_err(|kind| self.error(fiber, kind))?;
        let Frame { code, base, .. } = *self.frame(fiber);
        let frame = Frame {
            code: self.compiled.code(def),
            pc: Pc::from_usize(0),
            fiber,
            base: base + code.regs,
            scopes: self.fibers[fiber].scopes.len(),
            depth,
            link,
            ret: Return::Cmd {
                caller: self.fibers[fiber].frame,
            },
            streams: Some(Rc::new(streams)),
        };
        self.enter(fiber, frame, 0);
        self.bind(fiber, def.file, params, bound);
        Ok(Step::Next)
    }

    /// What `args` bind `params` to, those of the `cmd` that `fiber` calls.
    fn match_args(
        &self,
        fiber: FiberId,
        params: &CmdParams,
        args: Vec<PushedArg>,
    ) -> Result<Bound<Value>, RuntimeError> {
        let call_error = |stop| self.call_error(fiber, stop);
        let matched = if args.iter().all(|arg| arg.written == Written::Value) {
            Matched {
                flags: Vec::new(),
                spread: Vec::new(),
                positionals: args,
            }
        } else {
            let mut matcher = Matcher::new(params);
            for arg in args {
                let origin = arg.origin;
                let arg = arg
                    .read()
                    .map_err(|kind| RuntimeError::new(kind, self.code(fiber).span(origin)))?;
                match arg {
                    ReadArg::One(arg) => matcher.read(arg).map_err(call_error)?,
                    ReadArg::EmptyFlagSpread { flag, arg } => {
                        let read = matcher.read_flag_spread(&flag, &arg, SpreadList::Empty);
                        read.map_err(call_error)?;
                    }
                }
            }
            matcher.finish().map_err(call_error)?
        };
        if let Some(null) = matched.positionals.iter().find(|arg| arg.is_null()) {
            let span = self.code(fiber).span(null.origin);
            return Err(RuntimeError::new(
                RuntimeErrorKind::ArgKind(ValueKind::Null),
                span,
            ));
        }
        params.bind(matched).map_err(call_error)
    }

    /// The error in the call `fiber` is making that `stop` stopped at.
    fn call_error(&self, fiber: FiberId, stop: Stop<Origin>) -> RuntimeError {
        let Misuse { mistake, at } = match stop {
            Stop::Misuse(misuse) => misuse,
            Stop::Subcommand => todo!("a subcommand"),
        };
        let code = self.code(fiber);
        let (span, related) = match at {
            MisuseAt::Arg(arg) => (code.span(arg), None),
            MisuseAt::Args { first, last } => {
                let mut span = code.span(first);
                span.range.end = code.span(last).range.end;
                (span, None)
            }
            MisuseAt::Repeat { arg, earlier } => (code.span(arg), Some(code.span(earlier))),
            MisuseAt::Call { missing: _ } => (self.origin_span(fiber), None),
        };
        let error = RuntimeError::new(RuntimeErrorKind::CmdCall(mistake), span);
        RuntimeError { related, ..error }
    }

    /// Puts `bound` in the registers of `params`, those of the `cmd` whose frame `fiber` has just
    /// entered.
    fn bind(&mut self, fiber: FiberId, file: FileId, params: &CmdParams, bound: Bound<Value>) {
        let singles = params.before.iter().zip(bound.before);
        for (param, value) in singles.chain(params.after.iter().zip(bound.after)) {
            let reg = self.compiled.var(file, param.name.binding);
            self.put(fiber, reg, value);
        }
        if let Some(rest) = params.rest {
            let reg = self.compiled.var(file, rest.name.binding);
            self.put(fiber, reg, Value::List(bound.rest.into()));
        }
        for (flag, bound) in params.flags.iter().zip(bound.flags) {
            let reg = self.compiled.var(file, flag.name.binding);
            *self.slot(fiber, reg) = flag_slot(flag, bound);
        }
    }

    fn run_builtin(
        &mut self,
        fiber: FiberId,
        cmd: BuiltinCmd,
        args: &[PushedArg],
        streams: &Streams<'io>,
    ) -> Stepped {
        match cmd {
            BuiltinCmd::Echo => {
                let words = args.iter().map(|arg| arg.text.as_os_str());
                let line = builtin::echo_line(words).map_err(|kind| self.error(fiber, kind))?;
                Ok(self.write(fiber, &streams.stdout, line, WrittenBy::Cmd))
            }
            BuiltinCmd::Cd => todo!("the builtin `cd`"),
            BuiltinCmd::Exit => todo!("the builtin `exit`"),
            BuiltinCmd::Fail => todo!("the builtin `fail`"),
        }
    }
}
