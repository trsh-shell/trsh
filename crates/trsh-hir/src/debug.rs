//! A plain-text dump of a lowered script, for snapshot tests.
//!
//! It reads like the source, with every name resolved: a variable is `name#N`, by its
//! [`BindingId`], where it is bound and where it is read; a definition of the script is
//! `name@dN`, by its [`LocalDefId`](crate::LocalDefId), and one of the prelude `name@prelude`;
//! a program on `PATH` is `name@path`. Every operator is parenthesized, a `$name`, `$(…)` or
//! `${…}` in a word or string prints as `${…}`, quoted text prints in double quotes with Rust's
//! escapes, and an error prints as `<error>`. A definition's header ends with what it captures.

use std::fmt::Write as _;

use trsh_diag::ErrorEmitted;
use trsh_syntax::ast::{BinaryOpKind, PrefixOpKind};
use ustr::Ustr;

use crate::hir::{
    Abi, Access, Arg, Block, Body, BodyKind, CallArg, Code, CommandLine, CommandRes, CompClause,
    Def, DefKind, Expr, Fd, File, FileId, HeadTarget, Literal, Param, Place, PlaceRoot, Redirect,
    RedirectOp, SigName, SigParam, Signature, Spread, Stmt, StringPart, ValueRes, Word, WordPart,
};
use crate::ids::{ArgId, BindingId, BodyId, DefId, ExprId, PlaceId, StmtId};
use crate::{Lowered, Prelude};

impl Lowered {
    /// The script, one statement per line, each block indented four spaces deeper.
    pub fn debug_text(&self, prelude: &Prelude) -> String {
        let mut printer = Printer {
            prelude,
            file: &self.script,
            out: String::new(),
            indent: 0,
            bodies: 0,
        };
        for (local, def) in self.script.defs.iter_enumerated() {
            if def.parent.is_none() {
                printer.def(DefId::script(local));
            }
        }
        assert_eq!(
            printer.bodies,
            self.script.bodies.len(),
            "every body is printed once"
        );
        printer.out
    }
}

struct Printer<'a> {
    prelude: &'a Prelude,
    file: &'a File,
    out: String,
    indent: usize,
    /// How many bodies have been printed.
    bodies: usize,
}

impl<'a> Printer<'a> {
    fn line(&mut self, text: &str) {
        writeln!(self.out, "{}{}", "    ".repeat(self.indent), text).unwrap();
    }

    /// The body `id`, counted as printed.
    fn body(&mut self, id: BodyId) -> &'a Body {
        self.bodies += 1;
        &self.file.bodies[id]
    }

    /// A block's statements, one level deeper.
    fn block(&mut self, body: &'a Body, block: Option<&'a Block>) {
        self.indented(|p| p.statements(body, block));
    }

    /// A block's statements, or `<error>` for a missing block.
    fn statements(&mut self, body: &'a Body, block: Option<&'a Block>) {
        match block {
            Some(block) => {
                for &stmt in &block.stmts {
                    self.stmt(body, stmt);
                }
            }
            None => self.line("<error>"),
        }
    }

    fn indented(&mut self, f: impl FnOnce(&mut Self)) {
        self.indent += 1;
        f(self);
        self.indent -= 1;
    }

    fn stmt(&mut self, body: &'a Body, id: StmtId) {
        let s = Show {
            prelude: self.prelude,
            file: self.file,
            body,
        };
        match &body.stmts[id] {
            Stmt::Let { binding, value } => {
                let line = format!("let {} = {}", s.binding_or_err(*binding), s.expr(*value));
                self.line(&line);
            }
            Stmt::Set { place, value } => {
                let line = format!("set {} = {}", s.place_or_err(*place), s.expr(*value));
                self.line(&line);
            }
            Stmt::Unset { place } => {
                let line = format!("unset {}", s.place_or_err(*place));
                self.line(&line);
            }
            Stmt::Expr(expr) => {
                let line = s.expr(*expr);
                self.line(&line);
            }
            Stmt::Command(line) => {
                let line = s.command_line(line);
                self.line(&line);
            }
            Stmt::If {
                branches,
                else_block,
            } => {
                for (index, branch) in branches.iter().enumerate() {
                    let keyword = if index == 0 { "if" } else { "elif" };
                    let line = format!("{keyword} {}", s.expr(branch.condition));
                    self.line(&line);
                    self.block(body, branch.block.as_ref().ok());
                }
                if let Some(block) = else_block {
                    self.line("else");
                    self.block(body, block.as_ref().ok());
                }
            }
            Stmt::For {
                binding,
                iterable,
                block,
            } => {
                let line = format!(
                    "for {} in {}",
                    s.binding_or_err(*binding),
                    s.expr(*iterable)
                );
                self.line(&line);
                self.block(body, block.as_ref().ok());
            }
            Stmt::While { condition, block } => {
                let line = format!("while {}", s.expr(*condition));
                self.line(&line);
                self.block(body, block.as_ref().ok());
            }
            Stmt::Return(value) => {
                let line = match value {
                    Some(value) => format!("return {}", s.expr(*value)),
                    None => "return".to_owned(),
                };
                self.line(&line);
            }
            Stmt::Def(def) => self.def(*def),
            Stmt::Default(default) => {
                let body = self.body(*default);
                let BodyKind::Default { block, .. } = &body.kind else {
                    panic!("a `default` statement's body is a `default` block");
                };
                self.line("default");
                self.block(body, block.as_ref().ok());
            }
        }
    }

    fn def(&mut self, id: DefId) {
        assert_eq!(
            id.file,
            FileId::Script,
            "a script's statement defines in the script"
        );
        let def = &self.file.defs[id.local];
        let body = self.body(def.body);
        let BodyKind::Def { code, .. } = &body.kind else {
            panic!("a definition's body is a definition's");
        };
        let s = Show {
            prelude: self.prelude,
            file: self.file,
            body,
        };
        let header = match &def.kind {
            DefKind::Cmd(signature) => {
                format!("cmd {}{}", s.def_name(id), s.signature(signature))
            }
            DefKind::Fn(params) => format!("fn {}({})", s.def_name(id), s.params(params)),
            DefKind::Global => format!("let {}", s.def_name(id)),
        };
        let duplicate = def.duplicate.map_or_default(|_| " <duplicate>".to_owned());
        let header = header + &s.captures(def) + &duplicate;
        match code {
            Code::Block(block) => {
                self.line(&header);
                self.block(body, block.as_ref().ok());
            }
            Code::Extern(abi) => {
                let abi = match abi {
                    Ok(Abi::Builtin) => "\"builtin\"",
                    Err(_) => "<error>",
                };
                self.line(&format!("extern {abi} {header}"));
            }
        }
    }
}

/// Prints the parts of one body as text.
#[derive(Clone, Copy)]
struct Show<'a> {
    prelude: &'a Prelude,
    file: &'a File,
    body: &'a Body,
}

impl Show<'_> {
    fn binding(&self, id: BindingId) -> String {
        format!("{}#{}", self.file.bindings[id].name, id.index())
    }

    fn binding_or_err(&self, binding: Result<BindingId, ErrorEmitted>) -> String {
        binding.map_or_else(|_| "<error>".to_owned(), |id| self.binding(id))
    }

    fn def_name(&self, id: DefId) -> String {
        let def = self.def(id);
        let name = def
            .name
            .map_or_else(|_| "<error>".to_owned(), |name| name.to_string());
        match id.file {
            FileId::Script => format!("{name}@d{}", id.local.index()),
            FileId::Prelude => format!("{name}@prelude"),
        }
    }

    fn def(&self, id: DefId) -> &Def {
        match id.file {
            FileId::Script => &self.file.defs[id.local],
            FileId::Prelude => self.prelude.def(id.local),
        }
    }

    fn captures(&self, def: &Def) -> String {
        if def.captures.is_empty() {
            return String::new();
        }
        let captures: Vec<String> = def
            .captures
            .iter()
            .map(|capture| match capture.access {
                Access::Read => self.binding(capture.binding),
                Access::Set => format!("set {}", self.binding(capture.binding)),
            })
            .collect();
        format!("  [captures {}]", captures.join(", "))
    }

    fn value(&self, res: ValueRes) -> String {
        match res {
            ValueRes::Local(binding) => self.binding(binding),
            ValueRes::Def(def) => self.def_name(def),
        }
    }

    // Signatures.

    /// The signature's words, each after a space.
    fn signature(&self, signature: &Signature) -> String {
        let mut out = String::new();
        for param in &signature.params {
            write!(out, " {}", self.sig_param(param)).unwrap();
        }
        out
    }

    fn sig_param(&self, param: &SigParam) -> String {
        match param {
            SigParam::Positional(name) => self.sig_name_or_err(*name),
            SigParam::Rest(name) => format!("...{}", self.sig_name_or_err(*name)),
            SigParam::Switch { short, long } => {
                let short = short_flag(*short);
                format!("{short}{}", self.sig_name_or_err(*long))
            }
            SigParam::Option {
                short,
                long,
                default,
            } => {
                let short = short_flag(*short);
                let default = default.as_ref().map_or_default(|word| self.word(word));
                format!("{short}{}={default}", self.sig_name_or_err(*long))
            }
        }
    }

    /// A signature's name, and the variable it binds if that is spelled otherwise.
    fn sig_name(&self, name: SigName) -> String {
        let binding = self.binding(name.binding);
        if self.file.bindings[name.binding].name == name.spelling {
            binding
        } else {
            format!("{}:{binding}", name.spelling)
        }
    }

    fn sig_name_or_err(&self, name: Result<SigName, ErrorEmitted>) -> String {
        name.map_or_else(|_| "<error>".to_owned(), |name| self.sig_name(name))
    }

    fn params(&self, params: &Result<Box<[Param]>, ErrorEmitted>) -> String {
        let Ok(params) = params else {
            return "<error>".to_owned();
        };
        let params: Vec<String> = params
            .iter()
            .map(|param| {
                let name = self.binding_or_err(param.binding);
                match param.default {
                    Some(default) => format!("{name} = {}", self.expr(default)),
                    None => name,
                }
            })
            .collect();
        params.join(", ")
    }

    // Places.

    fn place_or_err(&self, place: Result<PlaceId, ErrorEmitted>) -> String {
        place.map_or_else(|_| "<error>".to_owned(), |place| self.place(place))
    }

    fn place(&self, id: PlaceId) -> String {
        match self.body.places[id] {
            Place::Root(PlaceRoot::Local(binding)) => self.binding(binding),
            Place::Root(PlaceRoot::Global(def)) => self.def_name(def),
            Place::Root(PlaceRoot::Err(_)) => "<error>".to_owned(),
            Place::Field { base, field } => format!("{}.{}", self.place(base), field_text(field)),
            Place::Index { base, index } => {
                format!("{}[{}]", self.place(base), self.expr(index))
            }
        }
    }

    // Commands.

    fn command_line(&self, line: &CommandLine) -> String {
        let pipelines: Vec<String> = line
            .pipelines
            .iter()
            .map(|pipeline| {
                let commands: Vec<String> = pipeline
                    .commands
                    .iter()
                    .map(|&command| self.command(command))
                    .collect();
                commands.join(" | ")
            })
            .collect();
        pipelines.join(" || ")
    }

    fn command(&self, id: crate::CommandId) -> String {
        let command = &self.body.commands[id];
        let mut words: Vec<String> = command
            .env_assigns
            .iter()
            .map(|assign| {
                let value = assign.value.as_ref().map_or_default(|word| self.word(word));
                format!("{}={value}", assign.name)
            })
            .collect();
        words.push(match command.head {
            Ok(head) => match head.target {
                HeadTarget::Named(CommandRes::Def(def)) => self.def_name(def),
                HeadTarget::Named(CommandRes::External(name)) => format!("{name}@path"),
                HeadTarget::Named(CommandRes::Err(_)) => "<error>".to_owned(),
                HeadTarget::Dynamic => self.arg(head.arg),
            },
            Err(_) => "<error>".to_owned(),
        });
        words.extend(command.args.iter().map(|&arg| self.arg(arg)));
        words.extend(
            command
                .redirects
                .iter()
                .map(|redirect| self.redirect(redirect)),
        );
        words.join(" ")
    }

    fn arg(&self, id: ArgId) -> String {
        match &self.body.args[id] {
            Arg::Word(word) => self.word(word),
            Arg::Expr(expr) => format!("({})", self.expr(*expr)),
            Arg::Spread(Spread::Word(word)) => format!("...{}", self.word(word)),
            Arg::Spread(Spread::Expr(expr)) => format!("...({})", self.expr(*expr)),
        }
    }

    fn redirect(&self, redirect: &Redirect) -> String {
        let op = match redirect.op {
            RedirectOp::Out(fd) => format!("{}>", fd_text(fd)),
            RedirectOp::Append(fd) => format!("{}>>", fd_text(fd)),
            RedirectOp::In => "<".to_owned(),
            RedirectOp::HereString => "<<<".to_owned(),
            RedirectOp::All => "&>".to_owned(),
            RedirectOp::Dup { from, to } => format!("{}>&{}", fd_text(from), fd_text(to)),
        };
        let target = match redirect.target {
            Some(Ok(arg)) => self.arg(arg),
            Some(Err(_)) => "<error>".to_owned(),
            None => String::new(),
        };
        op + &target
    }

    fn word(&self, word: &Word) -> String {
        word.parts
            .iter()
            .map(|part| match part {
                WordPart::Bare(text) => text.to_string(),
                WordPart::Quoted(text) => format!("{text:?}"),
                WordPart::Expr(expr) => format!("${{{}}}", self.expr(*expr)),
                WordPart::Err(_) => "<error>".to_owned(),
            })
            .collect()
    }

    // Expressions.

    fn exprs(&self, exprs: &[ExprId]) -> String {
        let exprs: Vec<String> = exprs.iter().map(|&expr| self.expr(expr)).collect();
        exprs.join(", ")
    }

    fn expr(&self, id: ExprId) -> String {
        match &self.body.exprs[id] {
            Expr::Err(_) => "<error>".to_owned(),
            Expr::Literal(literal) => literal_text(literal),
            Expr::Name(res) => self.value(*res),
            Expr::String(parts) => self.string(parts),
            Expr::Subst(Ok(line)) => format!("$({})", self.command_line(line)),
            Expr::Subst(Err(_)) => "$(<error>)".to_owned(),
            Expr::List(elements) => format!("[{}]", self.exprs(elements)),
            Expr::ListComp { element, clauses } => self.list_comp(*element, clauses),
            Expr::Map(entries) => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|entry| format!("{}: {}", self.expr(entry.key), self.expr(entry.value)))
                    .collect();
                format!("{{{}}}", entries.join(", "))
            }
            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => format!(
                "(if {} then {} else {})",
                self.expr(*condition),
                self.expr(*then_branch),
                self.expr(*else_branch)
            ),
            Expr::Prefix { op, operand } => match op {
                PrefixOpKind::Not => format!("(not {})", self.expr(*operand)),
                PrefixOpKind::Neg => format!("(-{})", self.expr(*operand)),
            },
            Expr::Binary { lhs, op, rhs } => {
                format!(
                    "({} {} {})",
                    self.expr(*lhs),
                    binary_op_text(*op),
                    self.expr(*rhs)
                )
            }
            Expr::Fallback { value, fallback } => {
                format!("({} || {})", self.expr(*value), self.expr(*fallback))
            }
            Expr::Field { base, field } => format!("{}.{}", self.expr(*base), field_text(*field)),
            Expr::Index { base, index } => {
                format!("{}[{}]", self.expr(*base), self.expr(*index))
            }
            Expr::Call { callee, args } => {
                let args: Vec<String> = args.iter().map(|arg| self.call_arg(*arg)).collect();
                format!("{}({})", self.expr(*callee), args.join(", "))
            }
        }
    }

    fn list_comp(&self, element: ExprId, clauses: &[CompClause]) -> String {
        let mut out = format!("[{}", self.expr(element));
        for clause in clauses {
            match *clause {
                CompClause::For { binding, iterable } => {
                    let binding = self.binding_or_err(binding);
                    write!(out, " for {binding} in {}", self.expr(iterable)).unwrap();
                }
                CompClause::If(condition) => write!(out, " if {}", self.expr(condition)).unwrap(),
            }
        }
        out + "]"
    }

    fn call_arg(&self, arg: CallArg) -> String {
        match arg {
            CallArg::Positional(expr) => self.expr(expr),
            CallArg::Named { name, value } => format!("{name} = {}", self.expr(value)),
            CallArg::Err(_) => "<error>".to_owned(),
        }
    }

    fn string(&self, parts: &[StringPart]) -> String {
        let mut out = String::from("\"");
        for part in parts {
            match part {
                StringPart::Text(text) => write!(out, "{}", text.escape_debug()).unwrap(),
                StringPart::Expr(expr) => write!(out, "${{{}}}", self.expr(*expr)).unwrap(),
                StringPart::Err(_) => out.push_str("<error>"),
            }
        }
        out + "\""
    }
}

fn field_text(field: Result<Ustr, ErrorEmitted>) -> String {
    field.map_or_else(|_| "<error>".to_owned(), |field| field.to_string())
}

fn fd_text(fd: Fd) -> String {
    match fd {
        Fd::Number(fd) => fd.to_string(),
        Fd::Err(_) => "<error>".to_owned(),
    }
}

fn literal_text(literal: &Literal) -> String {
    match literal {
        Literal::Int(text) | Literal::Float(text) => text.to_string(),
        Literal::Bool(value) => value.to_string(),
        Literal::Null => "null".to_owned(),
    }
}

fn binary_op_text(op: BinaryOpKind) -> &'static str {
    match op {
        BinaryOpKind::Or => "or",
        BinaryOpKind::And => "and",
        BinaryOpKind::Eq => "==",
        BinaryOpKind::NotEq => "!=",
        BinaryOpKind::Lt => "<",
        BinaryOpKind::LtEq => "<=",
        BinaryOpKind::Gt => ">",
        BinaryOpKind::GtEq => ">=",
        BinaryOpKind::In => "in",
        BinaryOpKind::Add => "+",
        BinaryOpKind::Sub => "-",
        BinaryOpKind::Mul => "*",
        BinaryOpKind::Div => "/",
        BinaryOpKind::FloorDiv => "//",
        BinaryOpKind::Rem => "%",
    }
}

/// A short flag and its slash, or nothing for none.
fn short_flag(short: Option<Result<Ustr, ErrorEmitted>>) -> String {
    match short {
        Some(Ok(short)) => format!("{short}/"),
        Some(Err(_)) => "<error>/".to_owned(),
        None => String::new(),
    }
}
