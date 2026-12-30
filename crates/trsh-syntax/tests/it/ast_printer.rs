//! A printer of the typed views, which walks only their accessors, never raw children. It is
//! the readable form of the table: each view's kind, then its parts, one per line, named by
//! their accessors.
//!
//! - A `Required` piece that is missing prints as `Missing`, with the diagnostic it stands for.
//! - A `None` part, and a list with no pieces, print nothing.
//! - A view whose only part is a list prints the list's pieces right under it, unnamed.
//! - A view whose only part is one piece prints it on its own line, after its kind:
//!   `name: Name "x"`, `head: InvocationHead Word`.
//! - A token prints as its text; a token read as a kind, as the kind and the text.
//!
//! The printer also counts what it visits, for the coverage property.

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::fmt::Write as _;

use trsh_syntax::ast::{self, AstNode, Required};
use trsh_syntax::{Diagnostic, ErrorCause, NodeKind, SyntaxNode, SyntaxToken, SyntaxTree};

/// What a walk visited, and how many times.
#[derive(Default)]
pub struct Visits<'t> {
    pub nodes: HashMap<SyntaxNode<'t>, usize>,
    pub tokens: HashMap<SyntaxToken<'t>, usize>,
    /// The `Missing` nodes reached as `Required::Missing`.
    pub missing: HashMap<SyntaxNode<'t>, usize>,
}

/// The views of `tree`, printed.
pub fn print(tree: &SyntaxTree) -> String {
    let mut printer = Printer::new(tree);
    printer.walk();
    printer.out
}

/// Walks the views of `tree`, counting what it visits.
pub fn visit(tree: &SyntaxTree) -> Visits<'_> {
    let mut printer = Printer::new(tree);
    printer.walk();
    printer.visits
}

/// The view of `node`, printed, if it has one: `None` for an `Error` or `Missing` node.
pub fn print_node<'t>(tree: &'t SyntaxTree, node: SyntaxNode<'t>) -> Option<String> {
    let mut printer = Printer::new(tree);
    printer.any_node(node)?;
    assert!(printer.prefix.is_empty(), "every line is written");
    Some(printer.out)
}

struct Printer<'t> {
    tree: &'t SyntaxTree,
    out: String,
    depth: usize,
    /// What the next line starts with: a part's name, and the kinds of views printed inline.
    prefix: String,
    visits: Visits<'t>,
    /// The diagnostics printed with the `Missing` node or invalid token that stands for them.
    shown: HashSet<ErrorCause>,
}

impl<'t> Printer<'t> {
    fn new(tree: &'t SyntaxTree) -> Printer<'t> {
        Printer {
            tree,
            out: String::new(),
            depth: 0,
            prefix: String::new(),
            visits: Visits::default(),
            shown: HashSet::new(),
        }
    }

    fn walk(&mut self) {
        let root = ast::SourceFile::cast(self.tree.root()).expect("the root is a SourceFile");
        self.source_file(root);
        assert!(self.prefix.is_empty(), "every line is written");
        let rest: Vec<String> = self
            .tree
            .diagnostics()
            .into_iter()
            .filter(|diagnostic| !self.shown.contains(&diagnostic.id()))
            .map(describe)
            .collect();
        if !rest.is_empty() {
            self.line("diagnostics:");
            self.indented(|p| {
                for diagnostic in &rest {
                    p.line(diagnostic);
                }
            });
        }
    }

    /// Prints the view of `node`, whatever its kind.
    fn any_node(&mut self, node: SyntaxNode<'t>) -> Option<()> {
        fn view<'t, T: AstNode<'t>>(node: SyntaxNode<'t>) -> T {
            T::cast(node).expect("a node of a view's kind casts to it")
        }
        match node.kind() {
            NodeKind::Error | NodeKind::Missing => return None,
            NodeKind::SourceFile => self.source_file(view(node)),
            NodeKind::SourceCommand => self.source_command(view(node)),
            NodeKind::Block => self.block(view(node)),
            NodeKind::LetCommand
            | NodeKind::SetCommand
            | NodeKind::RunCommand
            | NodeKind::IfCommand
            | NodeKind::ForCommand
            | NodeKind::WhileCommand
            | NodeKind::ReturnCommand
            | NodeKind::BreakCommand
            | NodeKind::ContinueCommand
            | NodeKind::CmdDef
            | NodeKind::FnDef
            | NodeKind::DefaultBlock
            | NodeKind::ExternCmd
            | NodeKind::ExternFn
            | NodeKind::ExternLet => self.command(view(node)),
            NodeKind::LetStmt
            | NodeKind::AssignStmt
            | NodeKind::ForStmt
            | NodeKind::WhileStmt
            | NodeKind::BreakStmt
            | NodeKind::ContinueStmt => {
                self.stmt(view(node));
            }
            NodeKind::ExprLine => self.expr_line(view(node)),
            NodeKind::ElifBlock => self.elif_block(view(node)),
            NodeKind::ElseBlock => self.else_block(view(node)),
            NodeKind::ElifClause => self.elif_clause(view(node)),
            NodeKind::ElseClause => self.else_clause(view(node)),
            NodeKind::Name => self.name(view(node)),
            NodeKind::CmdName => self.cmd_name(view(node)),
            NodeKind::Signature => self.signature(view(node)),
            NodeKind::PositionalParam
            | NodeKind::RestParam
            | NodeKind::SwitchParam
            | NodeKind::OptionParam => self.sig_param(view(node)),
            NodeKind::ParamType => self.param_type(view(node)),
            NodeKind::ParamList => self.param_list(view(node)),
            NodeKind::Param => self.param(view(node)),
            NodeKind::FallbackChain => self.fallback_chain(view(node)),
            NodeKind::Pipeline => self.pipeline(view(node)),
            NodeKind::Invocation => self.invocation(view(node)),
            NodeKind::InvocationHead => self.invocation_head(view(node)),
            NodeKind::EnvAssign => self.env_assign(view(node)),
            NodeKind::Word => self.word(view(node)),
            NodeKind::WordParts => self.word_parts(view(node)),
            NodeKind::ExprArg => self.expr_arg(view(node)),
            NodeKind::Spread => self.spread(view(node)),
            NodeKind::FlagSpread => self.flag_spread(view(node)),
            NodeKind::Redirect => self.redirect(view(node)),
            NodeKind::CommandSubst => self.command_subst(view(node)),
            NodeKind::Interp => self.interp(view(node)),
            NodeKind::DqString
            | NodeKind::SqString
            | NodeKind::Literal
            | NodeKind::NameRef
            | NodeKind::VarRef
            | NodeKind::ParenExpr
            | NodeKind::ListExpr
            | NodeKind::ListComp
            | NodeKind::MapExpr
            | NodeKind::BinaryExpr
            | NodeKind::PrefixExpr
            | NodeKind::FallbackExpr
            | NodeKind::FieldExpr
            | NodeKind::IndexExpr
            | NodeKind::SliceExpr
            | NodeKind::CallExpr
            | NodeKind::IfExpr
            | NodeKind::BlockExpr
            | NodeKind::IfBlockExpr
            | NodeKind::ReturnExpr => self.expr(view(node)),
            NodeKind::CompFor | NodeKind::CompIf => self.comp_clause(view(node)),
            NodeKind::MapEntry => self.map_entry(view(node)),
            NodeKind::MapKey => self.map_key(view(node)),
            NodeKind::ArgList => self.arg_list(view(node)),
            NodeKind::NamedArg => self.call_arg(view(node)),
            NodeKind::ParamRef => self.param_ref(view(node)),
            NodeKind::ThenBranch => self.then_branch(view(node)),
            NodeKind::ElseBranch => self.else_branch(view(node)),
            NodeKind::SliceEnd => self.slice_end(view(node)),
        }
        Some(())
    }

    // Lines.

    fn line(&mut self, text: &str) {
        let prefix = std::mem::take(&mut self.prefix);
        let line = format!("{prefix}{text}");
        writeln!(self.out, "{}{}", "  ".repeat(self.depth), line.trim_end()).unwrap();
    }

    fn indented(&mut self, body: impl FnOnce(&mut Self)) {
        self.depth += 1;
        body(self);
        self.depth -= 1;
    }

    fn visit_node(&mut self, node: SyntaxNode<'t>) {
        *self.visits.nodes.entry(node).or_default() += 1;
    }

    fn visit_token(&mut self, token: SyntaxToken<'t>) {
        *self.visits.tokens.entry(token).or_default() += 1;
    }

    // Views.

    /// A view: its kind on a line, then its parts under it.
    fn node(&mut self, view: impl AstNode<'t>, kind: &str, parts: impl FnOnce(&mut Self)) {
        self.visit_node(view.syntax());
        self.line(kind);
        self.indented(parts);
    }

    /// A view with one part: its kind, then the part on the same line.
    fn inline(&mut self, view: impl AstNode<'t>, kind: &str, part: impl FnOnce(&mut Self)) {
        self.visit_node(view.syntax());
        let before = self.prefix.len();
        write!(self.prefix, "{kind} ").unwrap();
        part(self);
        if self.prefix.len() > before {
            self.line("");
        }
    }

    // Parts.

    fn part<T>(&mut self, name: &str, piece: T, print: impl FnOnce(&mut Self, T)) {
        write!(self.prefix, "{name}: ").unwrap();
        print(self, piece);
    }

    fn required<T>(
        &mut self,
        name: &str,
        piece: Required<'t, T>,
        print: impl FnOnce(&mut Self, T),
    ) {
        write!(self.prefix, "{name}: ").unwrap();
        self.required_piece(piece, print);
    }

    fn required_piece<T>(&mut self, piece: Required<'t, T>, print: impl FnOnce(&mut Self, T)) {
        match piece {
            Required::Present(piece) => print(self, piece),
            Required::Missing(missing) => {
                self.visit_node(missing.node());
                *self.visits.missing.entry(missing.node()).or_default() += 1;
                self.shown.insert(missing.cause());
                let diagnostic = describe(self.tree.diagnostic(missing.cause()));
                self.line(&format!("Missing <- {diagnostic}"));
            }
        }
    }

    fn optional<T>(&mut self, name: &str, piece: Option<T>, print: impl FnOnce(&mut Self, T)) {
        if let Some(piece) = piece {
            self.part(name, piece, print);
        }
    }

    fn optional_required<T>(
        &mut self,
        name: &str,
        piece: Option<Required<'t, T>>,
        print: impl FnOnce(&mut Self, T),
    ) {
        if let Some(piece) = piece {
            self.required(name, piece, print);
        }
    }

    fn many<T>(
        &mut self,
        name: &str,
        pieces: impl Iterator<Item = T>,
        print: impl Fn(&mut Self, T),
    ) {
        let mut pieces = pieces.peekable();
        if pieces.peek().is_none() {
            return;
        }
        self.line(&format!("{name}:"));
        self.indented(|p| pieces.for_each(|piece| print(p, piece)));
    }

    /// The pieces of a view's only part, a list, right under it.
    fn items<T>(&mut self, pieces: impl Iterator<Item = T>, print: impl Fn(&mut Self, T)) {
        pieces.for_each(|piece| print(self, piece));
    }

    fn token(&mut self, token: SyntaxToken<'t>) {
        self.visit_token(token);
        self.line(&format!("{:?}", token.text()));
    }

    /// A token piece read as a kind.
    fn token_of<K: ast::Classify + Debug>(&mut self, token: ast::Token<'t, K>) {
        self.visit_token(token.syntax());
        self.line(&format!("{:?} {:?}", token.kind(), token.text()));
    }

    /// A token in an enum's variant, named by it.
    fn variant_token(&mut self, variant: &str, token: SyntaxToken<'t>) {
        write!(self.prefix, "{variant} ").unwrap();
        self.token(token);
    }

    /// An invalid token, with the diagnostic it stands for.
    fn invalid(&mut self, invalid: ast::InvalidToken<'t>) {
        self.visit_token(invalid.syntax());
        self.shown.insert(invalid.cause());
        let diagnostic = describe(self.tree.diagnostic(invalid.cause()));
        self.line(&format!(
            "Invalid {:?} <- {diagnostic}",
            invalid.syntax().text()
        ));
    }

    // Files, blocks and commands.

    fn source_file(&mut self, file: ast::SourceFile<'t>) {
        self.node(file, "SourceFile", |p| {
            p.items(file.items(), Self::item);
        });
    }

    fn item(&mut self, item: ast::Item<'t>) {
        match item {
            ast::Item::Source(command) => self.source_command(command),
            ast::Item::Definition(definition) => self.definition(definition),
        }
    }

    fn definition(&mut self, definition: ast::Definition<'t>) {
        match definition {
            ast::Definition::Cmd(def) => self.cmd_def(def),
            ast::Definition::Fn(def) => self.fn_def(def),
            ast::Definition::ExternCmd(decl) => self.extern_cmd(decl),
            ast::Definition::ExternFn(decl) => self.extern_fn(decl),
            ast::Definition::ExternLet(decl) => self.extern_let(decl),
        }
    }

    fn source_command(&mut self, command: ast::SourceCommand<'t>) {
        self.node(command, "SourceCommand", |p| {
            p.required("path", command.path(), Self::word);
        });
    }

    fn block(&mut self, block: ast::Block<'t>) {
        self.node(block, "Block", |p| p.items(block.commands(), Self::command));
    }

    fn command(&mut self, command: ast::Command<'t>) {
        match command {
            ast::Command::Let(command) => self.node(command, "LetCommand", |p| {
                p.required("name", command.name(), Self::name);
                p.required("value", command.value(), Self::expr);
            }),
            ast::Command::Set(command) => self.node(command, "SetCommand", |p| {
                p.required("target", command.target(), Self::expr);
                p.required("value", command.value(), Self::expr);
            }),
            ast::Command::Run(command) => self.inline(command, "RunCommand", |p| {
                p.part("chain", command.chain(), Self::fallback_chain);
            }),
            ast::Command::If(command) => self.if_command(command),
            ast::Command::For(command) => self.node(command, "ForCommand", |p| {
                p.required("name", command.name(), Self::name);
                p.required("iterable", command.iterable(), Self::expr);
                p.required("block", command.block(), Self::block);
            }),
            ast::Command::While(command) => self.node(command, "WhileCommand", |p| {
                p.required("condition", command.condition(), Self::expr);
                p.required("block", command.block(), Self::block);
            }),
            ast::Command::Return(command) => self.inline(command, "ReturnCommand", |p| {
                p.optional_required("value", command.value(), Self::expr);
            }),
            ast::Command::Break(command) => self.inline(command, "BreakCommand", |_| {}),
            ast::Command::Continue(command) => self.inline(command, "ContinueCommand", |_| {}),
            ast::Command::Cmd(def) => self.cmd_def(def),
            ast::Command::Fn(def) => self.fn_def(def),
            ast::Command::Default(default) => self.inline(default, "DefaultBlock", |p| {
                p.required("block", default.block(), Self::block);
            }),
            ast::Command::ExternCmd(decl) => self.extern_cmd(decl),
            ast::Command::ExternFn(decl) => self.extern_fn(decl),
            ast::Command::ExternLet(decl) => self.extern_let(decl),
        }
    }

    fn if_command(&mut self, command: ast::IfCommand<'t>) {
        self.node(command, "IfCommand", |p| {
            p.required("condition", command.condition(), Self::expr);
            p.required("block", command.block(), Self::block);
            p.many("elif_clauses", command.elif_clauses(), Self::elif_clause);
            p.optional("else_clause", command.else_clause(), Self::else_clause);
        });
    }

    fn elif_clause(&mut self, clause: ast::ElifClause<'t>) {
        self.node(clause, "ElifClause", |p| {
            p.required("condition", clause.condition(), Self::expr);
            p.required("block", clause.block(), Self::block);
        });
    }

    fn else_clause(&mut self, clause: ast::ElseClause<'t>) {
        self.inline(clause, "ElseClause", |p| {
            p.required("block", clause.block(), Self::block);
        });
    }

    fn name(&mut self, name: ast::Name<'t>) {
        self.inline(name, "Name", |p| p.token(name.name()));
    }

    // Definitions.

    fn cmd_def(&mut self, def: ast::CmdDef<'t>) {
        self.node(def, "CmdDef", |p| {
            p.required("name", def.name(), Self::cmd_name);
            p.part("signature", def.signature(), Self::signature);
            p.required("block", def.block(), Self::block);
        });
    }

    fn cmd_name(&mut self, name: ast::CmdName<'t>) {
        self.inline(name, "CmdName", |p| p.token(name.name()));
    }

    fn fn_def(&mut self, def: ast::FnDef<'t>) {
        self.node(def, "FnDef", |p| {
            p.required("name", def.name(), Self::name);
            p.required("params", def.params(), Self::param_list);
            p.required("body", def.body(), Self::expr);
        });
    }

    fn extern_cmd(&mut self, decl: ast::ExternCmd<'t>) {
        self.node(decl, "ExternCmd", |p| {
            p.optional("abi", decl.abi(), Self::abi);
            p.required("name", decl.name(), Self::cmd_name);
            p.part("signature", decl.signature(), Self::signature);
        });
    }

    fn extern_fn(&mut self, decl: ast::ExternFn<'t>) {
        self.node(decl, "ExternFn", |p| {
            p.optional("abi", decl.abi(), Self::abi);
            p.required("name", decl.name(), Self::name);
            p.required("params", decl.params(), Self::param_list);
        });
    }

    fn extern_let(&mut self, decl: ast::ExternLet<'t>) {
        self.node(decl, "ExternLet", |p| {
            p.optional("abi", decl.abi(), Self::abi);
            p.required("name", decl.name(), Self::name);
        });
    }

    fn abi(&mut self, abi: ast::Abi<'t>) {
        match abi {
            ast::Abi::DqString(string) => self.dq_string(string),
            ast::Abi::SqString(string) => self.sq_string(string),
        }
    }

    fn param_list(&mut self, params: ast::ParamList<'t>) {
        self.node(params, "ParamList", |p| {
            p.items(params.params(), Self::param);
        });
    }

    fn param(&mut self, param: ast::Param<'t>) {
        self.node(param, "Param", |p| {
            p.required("name", param.name(), Self::name);
            p.optional_required("default", param.default(), Self::expr);
        });
    }

    fn signature(&mut self, signature: ast::Signature<'t>) {
        self.node(signature, "Signature", |p| {
            p.items(signature.params(), Self::sig_param);
        });
    }

    fn sig_param(&mut self, param: ast::SigParam<'t>) {
        match param {
            ast::SigParam::Positional(param) => {
                self.inline(param, "PositionalParam", |p| p.token(param.name()));
                self.indented(|p| {
                    p.optional("question", param.question(), Self::token);
                    p.optional("ty", param.ty(), Self::param_type);
                });
            }
            ast::SigParam::Rest(param) => {
                self.inline(param, "RestParam", |p| {
                    p.required("name", param.name(), Self::token);
                });
                self.indented(|p| {
                    p.optional("question", param.question(), Self::token);
                    p.optional("ty", param.ty(), Self::param_type);
                });
            }
            ast::SigParam::Switch(param) => self.node(param, "SwitchParam", |p| {
                p.optional("short", param.short(), Self::token);
                p.required("long", param.long(), Self::token);
                p.optional("question", param.question(), Self::token);
            }),
            ast::SigParam::Valued(param) => self.node(param, "OptionParam", |p| {
                p.optional("short", param.short(), Self::token);
                p.required("long", param.long(), Self::token);
                p.optional("question", param.question(), Self::token);
                p.optional("ty", param.ty(), Self::param_type);
                p.optional("eq", param.eq(), Self::token);
                p.optional("default", param.default(), Self::word_parts);
            }),
        }
    }

    fn param_type(&mut self, ty: ast::ParamType<'t>) {
        self.node(ty, "ParamType", |p| {
            p.optional("bracket", ty.bracket(), Self::token);
            p.part("name", ty.name(), Self::token);
        });
    }

    // Fallback chains and invocations.

    fn fallback_chain(&mut self, chain: ast::FallbackChain<'t>) {
        self.node(chain, "FallbackChain", |p| {
            p.items(chain.pipelines(), Self::pipeline);
        });
    }

    fn pipeline(&mut self, pipeline: ast::Pipeline<'t>) {
        self.node(pipeline, "Pipeline", |p| {
            p.items(pipeline.invocations(), Self::invocation);
            p.many("pipes", pipeline.pipes(), Self::token_of);
        });
    }

    fn invocation(&mut self, invocation: ast::Invocation<'t>) {
        self.node(invocation, "Invocation", |p| {
            p.many("env_assigns", invocation.env_assigns(), Self::env_assign);
            p.many(
                "misplaced_redirects",
                invocation.misplaced_redirects(),
                Self::redirect,
            );
            p.required("head", invocation.head(), Self::invocation_head);
            p.many("args", invocation.args(), |p, arg| match arg {
                ast::InvocationArg::Word(word) => p.word(word),
                ast::InvocationArg::Expr(arg) => p.expr_arg(arg),
                ast::InvocationArg::Spread(spread) => p.spread(spread),
                ast::InvocationArg::FlagSpread(spread) => p.flag_spread(spread),
                ast::InvocationArg::Redirect(redirect) => p.redirect(redirect),
            });
        });
    }

    fn env_assign(&mut self, assign: ast::EnvAssign<'t>) {
        self.node(assign, "EnvAssign", |p| {
            p.part("name", assign.name(), Self::token);
            p.optional("value", assign.value(), Self::word_parts);
        });
    }

    fn invocation_head(&mut self, head: ast::InvocationHead<'t>) {
        self.inline(head, "InvocationHead", |p| {
            p.part("arg", head.arg(), |p, arg| match arg {
                ast::HeadArg::Word(word) => p.word(word),
                ast::HeadArg::Expr(arg) => p.expr_arg(arg),
                ast::HeadArg::Spread(spread) => p.spread(spread),
            });
        });
    }

    fn word(&mut self, word: ast::Word<'t>) {
        self.node(word, "Word", |p| p.items(word.parts(), Self::word_part));
    }

    fn word_parts(&mut self, parts: ast::WordParts<'t>) {
        self.node(parts, "WordParts", |p| {
            p.items(parts.parts(), Self::word_part);
        });
    }

    fn word_part(&mut self, part: ast::WordPart<'t>) {
        match part {
            ast::WordPart::Text(text) => self.variant_token("Text", text),
            ast::WordPart::Var(var) => self.variant_token("Var", var),
            ast::WordPart::DqString(string) => self.dq_string(string),
            ast::WordPart::SqString(string) => self.sq_string(string),
            ast::WordPart::Subst(subst) => self.command_subst(subst),
            ast::WordPart::Interp(interp) => self.interp(interp),
            ast::WordPart::Invalid(invalid) => self.invalid(invalid),
        }
    }

    fn expr_arg(&mut self, arg: ast::ExprArg<'t>) {
        self.inline(arg, "ExprArg", |p| {
            p.part("paren", arg.paren(), Self::paren_expr);
        });
    }

    fn spread(&mut self, spread: ast::Spread<'t>) {
        self.inline(spread, "Spread", |p| {
            p.part("operand", spread.operand(), Self::spread_operand);
        });
    }

    fn flag_spread(&mut self, spread: ast::FlagSpread<'t>) {
        self.node(spread, "FlagSpread", |p| {
            p.part("name", spread.name(), Self::token);
            p.part("operand", spread.operand(), Self::spread_operand);
        });
    }

    fn spread_operand(&mut self, operand: ast::SpreadOperand<'t>) {
        match operand {
            ast::SpreadOperand::Parts(parts) => self.word_parts(parts),
            ast::SpreadOperand::Paren(paren) => self.paren_expr(paren),
        }
    }

    fn redirect(&mut self, redirect: ast::Redirect<'t>) {
        self.node(redirect, "Redirect", |p| {
            p.part("op", redirect.op(), Self::token_of);
            p.optional_required("target", redirect.target(), |p, target| match target {
                ast::RedirectTarget::Word(word) => p.word(word),
                ast::RedirectTarget::Expr(arg) => p.expr_arg(arg),
            });
        });
    }

    fn command_subst(&mut self, subst: ast::CommandSubst<'t>) {
        self.inline(subst, "CommandSubst", |p| {
            p.required("chain", subst.chain(), Self::fallback_chain);
        });
    }

    fn interp(&mut self, interp: ast::Interp<'t>) {
        self.inline(interp, "Interp", |p| {
            p.required("expr", interp.expr(), Self::expr);
        });
    }

    fn dq_string(&mut self, string: ast::DqString<'t>) {
        self.node(string, "DqString", |p| {
            p.items(string.parts(), |p, part| match part {
                ast::StringPart::Text(text) => p.variant_token("Text", text),
                ast::StringPart::Escape(escape) => p.variant_token("Escape", escape),
                ast::StringPart::Var(var) => p.variant_token("Var", var),
                ast::StringPart::Subst(subst) => p.command_subst(subst),
                ast::StringPart::Interp(interp) => p.interp(interp),
                ast::StringPart::Invalid(invalid) => p.invalid(invalid),
            });
        });
    }

    fn sq_string(&mut self, string: ast::SqString<'t>) {
        self.inline(string, "SqString", |p| {
            p.optional("text", string.text(), Self::token);
        });
    }

    // Expressions.

    fn expr(&mut self, expr: ast::Expr<'t>) {
        match expr {
            ast::Expr::Literal(literal) => {
                self.inline(literal, "Literal", |p| p.token_of(literal.token()));
            }
            ast::Expr::Name(name) => self.name_ref(name),
            ast::Expr::Var(var) => self.var_ref(var),
            ast::Expr::DqString(string) => self.dq_string(string),
            ast::Expr::SqString(string) => self.sq_string(string),
            ast::Expr::Subst(subst) => self.command_subst(subst),
            ast::Expr::Paren(paren) => self.paren_expr(paren),
            ast::Expr::List(list) => self.node(list, "ListExpr", |p| {
                p.items(list.elements(), |p, element| {
                    p.required_piece(element, Self::expr);
                });
            }),
            ast::Expr::ListComp(comp) => self.list_comp(comp),
            ast::Expr::Map(map) => self.map_expr(map),
            ast::Expr::If(expr) => self.if_expr(expr),
            ast::Expr::Block(block) => self.block_expr(block),
            ast::Expr::IfBlock(expr) => self.if_block_expr(expr),
            ast::Expr::Prefix(expr) => self.node(expr, "PrefixExpr", |p| {
                p.part("op", expr.op(), Self::token_of);
                p.required("operand", expr.operand(), Self::expr);
            }),
            ast::Expr::Binary(expr) => self.node(expr, "BinaryExpr", |p| {
                p.part("lhs", expr.lhs(), Self::expr);
                p.part("op", expr.op(), Self::token_of);
                p.required("rhs", expr.rhs(), Self::expr);
            }),
            ast::Expr::Fallback(expr) => self.node(expr, "FallbackExpr", |p| {
                p.part("value", expr.value(), Self::expr);
                p.required("fallback", expr.fallback(), Self::expr);
            }),
            ast::Expr::Field(expr) => self.field_expr(expr),
            ast::Expr::Index(expr) => self.index_expr(expr),
            ast::Expr::Slice(expr) => self.slice_expr(expr),
            ast::Expr::Call(expr) => self.call_expr(expr),
            ast::Expr::Return(expr) => self.inline(expr, "ReturnExpr", |p| {
                p.optional_required("value", expr.value(), Self::expr);
            }),
        }
    }

    fn name_ref(&mut self, name: ast::NameRef<'t>) {
        self.inline(name, "NameRef", |p| p.token(name.name()));
    }

    fn var_ref(&mut self, var: ast::VarRef<'t>) {
        self.inline(var, "VarRef", |p| p.token(var.name()));
    }

    fn paren_expr(&mut self, paren: ast::ParenExpr<'t>) {
        self.inline(paren, "ParenExpr", |p| {
            p.required("expr", paren.expr(), Self::expr);
        });
    }

    fn list_comp(&mut self, comp: ast::ListComp<'t>) {
        self.node(comp, "ListComp", |p| {
            p.required("element", comp.element(), Self::expr);
            p.many("clauses", comp.clauses(), Self::comp_clause);
        });
    }

    fn comp_clause(&mut self, clause: ast::CompClause<'t>) {
        match clause {
            ast::CompClause::For(clause) => self.node(clause, "CompFor", |p| {
                p.required("name", clause.name(), Self::name);
                p.required("iterable", clause.iterable(), Self::expr);
            }),
            ast::CompClause::If(clause) => self.inline(clause, "CompIf", |p| {
                p.required("condition", clause.condition(), Self::expr);
            }),
        }
    }

    fn map_expr(&mut self, map: ast::MapExpr<'t>) {
        self.node(map, "MapExpr", |p| p.items(map.entries(), Self::map_entry));
    }

    fn map_entry(&mut self, entry: ast::MapEntry<'t>) {
        self.node(entry, "MapEntry", |p| {
            p.required("key", entry.key(), Self::map_key);
            p.required("value", entry.value(), Self::expr);
        });
    }

    fn map_key(&mut self, key: ast::MapKey<'t>) {
        self.inline(key, "MapKey", |p| {
            p.part("kind", key.kind(), |p, kind| match kind {
                ast::MapKeyKind::Bare(name) => p.variant_token("Bare", name),
                ast::MapKeyKind::DqString(string) => p.dq_string(string),
                ast::MapKeyKind::SqString(string) => p.sq_string(string),
            });
        });
    }

    fn if_expr(&mut self, expr: ast::IfExpr<'t>) {
        self.node(expr, "IfExpr", |p| {
            p.required("condition", expr.condition(), Self::expr);
            p.part("then_branch", expr.then_branch(), Self::then_branch);
            p.required("else_branch", expr.else_branch(), Self::else_branch);
        });
    }

    fn block_expr(&mut self, block: ast::BlockExpr<'t>) {
        self.node(block, "BlockExpr", |p| {
            p.many("statements", block.statements(), Self::stmt);
        });
    }

    fn stmt(&mut self, stmt: ast::Stmt<'t>) {
        match stmt {
            ast::Stmt::Let(stmt) => self.node(stmt, "LetStmt", |p| {
                p.required("name", stmt.name(), Self::name);
                p.required("value", stmt.value(), Self::expr);
            }),
            ast::Stmt::Assign(stmt) => self.node(stmt, "AssignStmt", |p| {
                p.part("target", stmt.target(), Self::expr);
                p.required("value", stmt.value(), Self::expr);
            }),
            ast::Stmt::For(stmt) => self.node(stmt, "ForStmt", |p| {
                p.required("name", stmt.name(), Self::name);
                p.required("iterable", stmt.iterable(), Self::expr);
                p.required("block", stmt.block(), Self::block_expr);
            }),
            ast::Stmt::While(stmt) => self.node(stmt, "WhileStmt", |p| {
                p.required("condition", stmt.condition(), Self::expr);
                p.required("block", stmt.block(), Self::block_expr);
            }),
            ast::Stmt::Break(stmt) => self.inline(stmt, "BreakStmt", |_| {}),
            ast::Stmt::Continue(stmt) => self.inline(stmt, "ContinueStmt", |_| {}),
            ast::Stmt::Expr(line) => self.expr_line(line),
        }
    }

    fn expr_line(&mut self, line: ast::ExprLine<'t>) {
        self.inline(line, "ExprLine", |p| {
            p.part("expr", line.expr(), Self::expr);
        });
    }

    fn if_block_expr(&mut self, expr: ast::IfBlockExpr<'t>) {
        self.node(expr, "IfBlockExpr", |p| {
            p.required("condition", expr.condition(), Self::expr);
            p.required("block", expr.block(), Self::block_expr);
            p.many("elif_blocks", expr.elif_blocks(), Self::elif_block);
            p.optional("else_block", expr.else_block(), Self::else_block);
        });
    }

    fn elif_block(&mut self, block: ast::ElifBlock<'t>) {
        self.node(block, "ElifBlock", |p| {
            p.required("condition", block.condition(), Self::expr);
            p.required("block", block.block(), Self::block_expr);
        });
    }

    fn else_block(&mut self, block: ast::ElseBlock<'t>) {
        self.inline(block, "ElseBlock", |p| {
            p.required("block", block.block(), Self::block_expr);
        });
    }

    fn then_branch(&mut self, branch: ast::ThenBranch<'t>) {
        self.inline(branch, "ThenBranch", |p| {
            p.required("value", branch.value(), Self::expr);
        });
    }

    fn else_branch(&mut self, branch: ast::ElseBranch<'t>) {
        self.inline(branch, "ElseBranch", |p| {
            p.required("value", branch.value(), Self::expr);
        });
    }

    fn field_expr(&mut self, expr: ast::FieldExpr<'t>) {
        self.node(expr, "FieldExpr", |p| {
            p.part("base", expr.base(), Self::expr);
            p.required("field", expr.field(), Self::token);
        });
    }

    fn index_expr(&mut self, expr: ast::IndexExpr<'t>) {
        self.node(expr, "IndexExpr", |p| {
            p.part("base", expr.base(), Self::expr);
            p.required("index", expr.index(), Self::expr);
        });
    }

    fn slice_expr(&mut self, expr: ast::SliceExpr<'t>) {
        self.node(expr, "SliceExpr", |p| {
            p.part("base", expr.base(), Self::expr);
            p.optional("start", expr.start(), Self::expr);
            p.optional("end", expr.end(), Self::slice_end);
        });
    }

    fn slice_end(&mut self, end: ast::SliceEnd<'t>) {
        self.inline(end, "SliceEnd", |p| {
            p.required("value", end.value(), Self::expr);
        });
    }

    fn call_expr(&mut self, expr: ast::CallExpr<'t>) {
        self.node(expr, "CallExpr", |p| {
            p.part("callee", expr.callee(), Self::expr);
            p.part("args", expr.args(), Self::arg_list);
        });
    }

    fn arg_list(&mut self, args: ast::ArgList<'t>) {
        self.node(args, "ArgList", |p| {
            p.items(args.args(), |p, arg| p.required_piece(arg, Self::call_arg));
        });
    }

    fn call_arg(&mut self, arg: ast::CallArg<'t>) {
        match arg {
            ast::CallArg::Named(arg) => self.node(arg, "NamedArg", |p| {
                p.part("name", arg.name(), Self::param_ref);
                p.required("value", arg.value(), Self::expr);
            }),
            ast::CallArg::Positional(expr) => self.expr(expr),
        }
    }

    fn param_ref(&mut self, name: ast::ParamRef<'t>) {
        self.inline(name, "ParamRef", |p| p.token(name.name()));
    }
}

/// A diagnostic as [`SyntaxTree::debug_diagnostics`] prints it, without related spans.
pub fn describe(diagnostic: Diagnostic<'_>) -> String {
    let range = diagnostic.range();
    match diagnostic {
        Diagnostic::Parse { error, .. } => format!("error {}..{}: {error}", range.start, range.end),
        Diagnostic::Lex { error, .. } => {
            format!("lex error {}..{}: {error}", range.start, range.end)
        }
    }
}
