use trsh_lexer::TokenKind;

use super::{block_after_header, comma_list, command, expr, line_end};
use crate::parser::Parser;
use crate::token_set::TokenSet;
use crate::{Expected, NodeKind, ParseErrorKind};

const SIGNATURE_START: TokenSet = TokenSet::new(&[
    TokenKind::Ident,
    TokenKind::DotDotDot,
    TokenKind::LongFlag,
    TokenKind::ShortFlag,
]);

/// `cmd name signature` block
pub(super) fn cmd_def(p: &mut Parser) {
    let m = p.start();
    p.bump();
    p.expect(TokenKind::Ident, Expected::Name);
    signature(p);
    block_after_header(p);
    m.complete(p, NodeKind::CmdDef);
}

/// `fn name(params)` block
pub(super) fn fn_def(p: &mut Parser) {
    let m = p.start();
    p.bump();
    p.expect(TokenKind::Ident, Expected::Name);
    if p.at(TokenKind::LParen) {
        param_list(p);
    } else {
        p.error_missing(Expected::ParamList);
    }
    block_after_header(p);
    m.complete(p, NodeKind::FnDef);
}

/// `args signature`: the script's own signature.
pub(super) fn args_decl(p: &mut Parser) {
    let m = p.start();
    p.bump();
    signature(p);
    line_end(p);
    m.complete(p, NodeKind::ArgsDecl);
}

/// `default` block, run when no subcommand is given.
pub(super) fn default_block(p: &mut Parser) {
    let m = p.start();
    p.bump();
    block_after_header(p);
    m.complete(p, NodeKind::DefaultBlock);
}

/// The parameters of a `cmd` or `args` line. May be empty.
fn signature(p: &mut Parser) {
    let m = p.start();
    while p.at_set(SIGNATURE_START) {
        signature_param(p);
    }
    m.complete(p, NodeKind::Signature);
}

fn signature_param(p: &mut Parser) {
    if p.at(TokenKind::Ident) {
        positional_param(p);
    } else if p.at(TokenKind::DotDotDot) {
        rest_param(p);
    } else {
        flag_param(p);
    }
}

fn positional_param(p: &mut Parser) {
    let m = p.start();
    p.bump();
    m.complete(p, NodeKind::PositionalParam);
}

/// `...name`
fn rest_param(p: &mut Parser) {
    let m = p.start();
    p.bump();
    p.expect(TokenKind::Ident, Expected::Name);
    m.complete(p, NodeKind::RestParam);
}

/// `--name`, `-n/--name`, either with `=default`.
fn flag_param(p: &mut Parser) {
    let m = p.start();
    flag_names(p);
    let kind = if p.eat(TokenKind::Eq) {
        default_value(p);
        NodeKind::OptionParam
    } else {
        NodeKind::SwitchParam
    };
    m.complete(p, kind);
}

fn flag_names(p: &mut Parser) {
    if p.eat(TokenKind::LongFlag) {
        return;
    }
    let short = p.current_range();
    p.bump();
    if p.eat(TokenKind::Slash) {
        p.expect(TokenKind::LongFlag, Expected::LongFlag);
    } else {
        p.error(short, ParseErrorKind::ShortFlagWithoutLong);
    }
}

fn default_value(p: &mut Parser) {
    if p.at_set(command::WORD_START) {
        command::word(p);
    } else {
        p.error_missing(Expected::DefaultValue);
    }
}

/// `(name, name = default)`
fn param_list(p: &mut Parser) {
    let m = p.start();
    p.bump();
    comma_list(p, TokenKind::RParen, param);
    p.expect(TokenKind::RParen, Expected::CloseParen);
    m.complete(p, NodeKind::ParamList);
}

fn param(p: &mut Parser) {
    let m = p.start();
    p.expect(TokenKind::Ident, Expected::Name);
    if p.eat(TokenKind::Eq) {
        expr::expr(p);
    }
    m.complete(p, NodeKind::Param);
}
