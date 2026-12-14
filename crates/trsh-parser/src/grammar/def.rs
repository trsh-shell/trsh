use trsh_lexer::TokenKind;

use super::command::{self, WORD_PART};
use super::{Stmt, block_after_header, comma_list, expr, name, simple_stmt_end};
use crate::parser::{Parser, Progress};
use crate::token_set::TokenSet;
use crate::{ErrorCause, Expected, Node, NodeKind, ParseErrorKind};

/// `cmd name signature` block
pub(super) fn cmd_def(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    if p.at(TokenKind::SigName) {
        let m = p.start();
        p.bump();
        sig_word_end(p);
        m.complete(p, NodeKind::CmdName);
    } else {
        p.missing_piece(Expected::Name);
    }
    signature(p);
    let outcome = block_after_header(p);
    Stmt::new(p, m, NodeKind::CmdDef, outcome)
}

/// `fn name(params)` block
pub(super) fn fn_def(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    name(p, TokenSet::new(&[TokenKind::LParen]));
    if p.at(TokenKind::LParen) {
        param_list(p);
    } else {
        p.missing_piece(Expected::ParamList);
    }
    let outcome = block_after_header(p);
    Stmt::new(p, m, NodeKind::FnDef, outcome)
}

/// `args signature`: the script's own signature.
pub(super) fn args_decl(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    signature(p);
    simple_stmt_end(p, m, NodeKind::ArgsDecl)
}

/// `default` block, run when no subcommand is given.
pub(super) fn default_block(p: &mut Parser) -> Stmt {
    let m = p.start();
    p.bump();
    let outcome = block_after_header(p);
    Stmt::new(p, m, NodeKind::DefaultBlock, outcome)
}

/// The words of a `cmd` or `args` line, up to its end. May be empty.
fn signature(p: &mut Parser) {
    let m = p.start();
    let mut progress = Progress::default();
    while !p.at_line_end() {
        progress.advanced(p);
        signature_word(p);
    }
    m.complete(p, NodeKind::Signature);
}

/// One parameter. The lexer classifies each word by its first character, and makes a
/// malformed word a single invalid token.
fn signature_word(p: &mut Parser) {
    if p.at(TokenKind::SigName) {
        sig_word(p, Node::new(NodeKind::PositionalParam), Parser::bump);
    } else if p.at(TokenKind::DotDotDot) {
        sig_word(p, Node::new(NodeKind::RestParam), rest_param);
    } else if p.at(TokenKind::LongFlag) || p.at(TokenKind::ShortFlag) {
        flag_param(p);
    } else {
        assert!(
            p.at(TokenKind::Error),
            "the lexer starts a signature word with a name, `...`, a flag or an invalid token"
        );
        let error = p.current_lex_error();
        sig_word(p, Node::error(error), Parser::bump);
    }
}

/// A signature word, as `node`: `parse`, then the word's end.
fn sig_word(p: &mut Parser, node: Node, parse: impl FnOnce(&mut Parser)) {
    let m = p.start();
    parse(p);
    sig_word_end(p);
    m.complete_node(p, node);
}

/// `...name`. The lexer makes anything but a name after `...` an invalid token, which it
/// reports: the name is `Missing` for that error, and the token is the word's malformed rest.
fn rest_param(p: &mut Parser) {
    p.bump();
    if p.eat(TokenKind::SigName) {
        return;
    }
    assert!(
        p.at(TokenKind::Error),
        "the lexer follows `...` in a signature with a name or an invalid token"
    );
    let error = p.current_lex_error();
    p.missing(error);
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
    sig_word_end(p);
    m.complete(p, kind);
}

fn flag_names(p: &mut Parser) {
    if p.eat(TokenKind::LongFlag) {
        return;
    }
    let short = p.current_range();
    p.bump();
    if p.eat(TokenKind::Slash) {
        p.expect_piece(TokenKind::LongFlag, Expected::LongFlag);
    } else {
        let error = p.error(short, ParseErrorKind::ShortFlagWithoutLong);
        p.missing(ErrorCause::Parse(error));
    }
}

/// An option's default: a command word's parts. With none, as in `--sep=`, the default is
/// the empty string.
fn default_value(p: &mut Parser) {
    if p.at_set(WORD_PART) {
        command::parts(p);
    }
}

/// The end of a signature word. The lexer makes a malformed rest of a word one invalid
/// token, and reports it; anything else left over is reported here.
fn sig_word_end(p: &mut Parser) {
    if !p.eat(TokenKind::Error) && !p.at(TokenKind::WordEnd) && !p.at_line_end() {
        p.recover(Expected::WordEnd, TokenSet::new(&[TokenKind::WordEnd]));
    }
    p.eat(TokenKind::WordEnd);
}

/// `(name, name = default)`
fn param_list(p: &mut Parser) {
    let m = p.start();
    p.in_bracket(TokenKind::RParen, |p| {
        p.bump();
        comma_list(p, TokenKind::RParen, param);
        p.close(TokenKind::RParen, Expected::CloseParen);
    });
    m.complete(p, NodeKind::ParamList);
}

fn param(p: &mut Parser) {
    let m = p.start();
    name(
        p,
        TokenSet::new(&[TokenKind::Comma, TokenKind::RParen, TokenKind::Eq]),
    );
    if p.eat(TokenKind::Eq) {
        expr::expr_before(p, TokenSet::new(&[TokenKind::Comma]));
    }
    m.complete(p, NodeKind::Param);
}
