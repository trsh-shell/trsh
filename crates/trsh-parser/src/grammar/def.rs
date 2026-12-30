use trsh_lexer::TokenKind;

use super::invocation::{self, WORD_PART};
use super::{
    Body, LineEnd, Outcome, ParsedLine, block, block_after_header, comma_list, expr, line_end, name,
};
use crate::parser::{CompletedMarker, Marker, Parser, Placement, Progress};
use crate::token_set::TokenSet;
use crate::{ErrorCause, Expected, Node, NodeKind, ParseErrorKind};

/// `cmd name signature` block
pub(super) fn cmd_def(p: &mut Parser) -> ParsedLine {
    let m = p.start();
    cmd_header(p);
    let outcome = block_after_header(p, Body::Cmd);
    ParsedLine::new(p, m, NodeKind::CmdDef, outcome)
}

/// `cmd name signature`, up to the end of the line.
fn cmd_header(p: &mut Parser) {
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
}

/// `fn name(params)` and its body, in expression world.
pub(super) fn fn_def(p: &mut Parser) -> ParsedLine {
    let m = p.start();
    fn_header(p);
    let outcome = fn_body(p);
    ParsedLine::new(p, m, NodeKind::FnDef, outcome)
}

/// A `fn`'s body: `= expr` on its line, or a block expression under it.
fn fn_body(p: &mut Parser) -> Outcome {
    if !p.eat(TokenKind::Eq) {
        return block_after_header(p, Body::Fn);
    }
    expr::expr(p);
    let line = line_end(p);
    block_under_line(p, line, ParseErrorKind::UnexpectedIndent)
}

/// `fn name(params)`
fn fn_header(p: &mut Parser) {
    p.bump();
    name(p, TokenSet::new(&[TokenKind::LParen]));
    if p.at(TokenKind::LParen) {
        param_list(p);
    } else {
        p.missing_piece(Expected::ParamList);
    }
}

/// `extern "abi"` and a `cmd`, `fn` or `let` header, with no block: it declares something
/// defined elsewhere. The ABI string is optional here; which ABIs there are is for lowering
/// to say. With no `cmd`, `fn` or `let`, the line is skipped, and is an `Error` node.
pub(super) fn extern_decl(p: &mut Parser) -> ParsedLine {
    let m = p.start();
    p.bump();
    let expected = match abi(p) {
        Some(_) => Expected::ExternItem,
        None => Expected::AbiOrExternItem,
    };
    let kind = match p.current() {
        Some(TokenKind::CmdKw) => {
            cmd_header(p);
            NodeKind::ExternCmd
        }
        Some(TokenKind::FnKw) => {
            fn_header(p);
            NodeKind::ExternFn
        }
        Some(TokenKind::LetKw) => {
            extern_let(p);
            NodeKind::ExternLet
        }
        _ => return extern_without_item(p, m, expected),
    };
    let outcome = extern_end(p);
    ParsedLine::new(p, m, kind, outcome)
}

/// An `extern`'s ABI, a string, if there is one.
fn abi(p: &mut Parser) -> Option<CompletedMarker> {
    if p.at(TokenKind::DoubleQuote) {
        Some(invocation::dq_string(p))
    } else if p.at(TokenKind::SingleQuote) {
        Some(invocation::sq_string(p))
    } else {
        None
    }
}

/// `let name`. A value after it is reported and skipped.
fn extern_let(p: &mut Parser) {
    p.bump();
    name(p, TokenSet::new(&[TokenKind::Eq]));
    if p.at(TokenKind::Eq) {
        p.skip_rest_of_line_in_error(|p, range| {
            ErrorCause::Parse(p.error(range, ParseErrorKind::ExternWithValue))
        });
    }
}

/// An `extern` with no `cmd`, `fn` or `let`: the line is skipped, and the whole of it is an
/// `Error` node, which a block under it is part of.
fn extern_without_item(p: &mut Parser, m: Marker, expected: Expected) -> ParsedLine {
    let cause = p.skip_to_line_end(expected);
    p.eat(TokenKind::Newline);
    ParsedLine {
        marker: m.complete_error(p, cause),
        outcome: Outcome::LineError(cause),
    }
}

/// Ends an `extern` declaration's line, and takes a block under it (see [`block_under_line`]).
/// Either way the declaration keeps its name.
fn extern_end(p: &mut Parser) -> Outcome {
    let line = line_end(p);
    block_under_line(p, line, ParseErrorKind::ExternWithBlock)
}

/// After a line that opens no block, as an `extern` declaration's or a one-line `fn`'s, takes
/// a block under it into the line's node, in an `Error` node: part of the error the line ended
/// in, or else reported as `unexpected` at the block's indentation. The lexer lexed the block
/// in the world the line opens, so the line's construct parses it. On a line its block doesn't
/// allow, a block under a clean line is part of the error of the run of such lines, and reports
/// nothing.
fn block_under_line(p: &mut Parser, line: LineEnd, unexpected: ParseErrorKind) -> Outcome {
    if !p.at_block() {
        return line.outcome();
    }
    let cause = match (line, p.placement()) {
        (LineEnd::Clean, Placement::Misplaced(cause)) | (LineEnd::Error(cause), _) => cause,
        (LineEnd::Clean, Placement::Allowed) => {
            let range = p.indentation_before(1);
            ErrorCause::Parse(p.error(range, unexpected))
        }
        (LineEnd::Cut(cut), _) => ErrorCause::Lex(cut),
    };
    let m = p.start();
    block(p, Body::InError(cause));
    m.complete_error(p, cause);
    Outcome::Clean
}

/// `default` block, run when no subcommand is given.
pub(super) fn default_block(p: &mut Parser) -> ParsedLine {
    let m = p.start();
    p.bump();
    let outcome = block_after_header(p, Body::Other);
    ParsedLine::new(p, m, NodeKind::DefaultBlock, outcome)
}

/// The words of a `cmd` line after its name, up to its end. May be empty.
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
        sig_word(p, Node::new(NodeKind::PositionalParam), positional_param);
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

/// `name`, or `name:type`. A `?` after the name is reported by lowering.
fn positional_param(p: &mut Parser) {
    p.bump();
    question_and_type(p);
}

/// `...name`, or `...name:type`. A `?` after the name is reported by lowering. The lexer makes
/// anything but a name after `...` an invalid token, which it reports: the name is `Missing` for
/// that error, and the token is the word's malformed rest.
fn rest_param(p: &mut Parser) {
    p.bump();
    assert!(
        p.at(TokenKind::SigName) || p.at(TokenKind::Error),
        "the lexer follows `...` in a signature with a name or an invalid token"
    );
    p.expect_piece(TokenKind::SigName, Expected::Name);
    question_and_type(p);
}

/// What may follow a parameter's name: `?`, then a type.
fn question_and_type(p: &mut Parser) -> Option<CompletedMarker> {
    p.eat(TokenKind::Question);
    param_type(p)
}

/// `:type` or `:[type]`, if a parameter has one. The lexer gives only whole types.
fn param_type(p: &mut Parser) -> Option<CompletedMarker> {
    if !p.at(TokenKind::Colon) {
        return None;
    }
    let m = p.start();
    p.bump();
    let list = p.eat(TokenKind::LBracket);
    assert!(
        p.eat(TokenKind::Ident) && (!list || p.eat(TokenKind::RBracket)),
        "the lexer follows `:` in a signature with a whole type"
    );
    Some(m.complete(p, NodeKind::ParamType))
}

/// `--name`, `-n/--name`, either with `:type`, `=default` or both, and a `?` after the name.
fn flag_param(p: &mut Parser) {
    let m = p.start();
    flag_names(p);
    let typed = question_and_type(p);
    let kind = if p.eat(TokenKind::Eq) {
        default_value(p);
        NodeKind::OptionParam
    } else {
        match typed {
            Some(_) => NodeKind::OptionParam,
            None => NodeKind::SwitchParam,
        }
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
        invocation::parts(p);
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
