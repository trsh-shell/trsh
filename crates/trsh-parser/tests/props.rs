use std::ops::Range;

use proptest::prelude::*;
use trsh_lexer::{Token, TokenKind};

use trsh_parser::{NodeKind, Sink, parse, replay};

/// Every token kind. Keep in step with `TokenKind`.
const ALL_KINDS: &[TokenKind] = &[
    TokenKind::Whitespace,
    TokenKind::Comment,
    TokenKind::LineContinuation,
    TokenKind::TriviaNewline,
    TokenKind::Newline,
    TokenKind::Indent,
    TokenKind::Dedent,
    TokenKind::LetKw,
    TokenKind::SetKw,
    TokenKind::UnsetKw,
    TokenKind::IfKw,
    TokenKind::ElifKw,
    TokenKind::ElseKw,
    TokenKind::ThenKw,
    TokenKind::ForKw,
    TokenKind::InKw,
    TokenKind::WhileKw,
    TokenKind::CmdKw,
    TokenKind::FnKw,
    TokenKind::ReturnKw,
    TokenKind::MatchKw,
    TokenKind::TryKw,
    TokenKind::WithKw,
    TokenKind::FinallyKw,
    TokenKind::DefaultKw,
    TokenKind::ArgsKw,
    TokenKind::AndKw,
    TokenKind::OrKw,
    TokenKind::NotKw,
    TokenKind::TrueKw,
    TokenKind::FalseKw,
    TokenKind::NullKw,
    TokenKind::OkKw,
    TokenKind::ExitKw,
    TokenKind::SignalKw,
    TokenKind::ErrorKw,
    TokenKind::NotFoundKw,
    TokenKind::Ident,
    TokenKind::Underscore,
    TokenKind::Int,
    TokenKind::Float,
    TokenKind::Var,
    TokenKind::Plus,
    TokenKind::Minus,
    TokenKind::Star,
    TokenKind::Slash,
    TokenKind::SlashSlash,
    TokenKind::Percent,
    TokenKind::EqEq,
    TokenKind::BangEq,
    TokenKind::Lt,
    TokenKind::LtEq,
    TokenKind::Gt,
    TokenKind::GtEq,
    TokenKind::Eq,
    TokenKind::Dot,
    TokenKind::DotDot,
    TokenKind::DotDotDot,
    TokenKind::Comma,
    TokenKind::Colon,
    TokenKind::Arrow,
    TokenKind::LParen,
    TokenKind::RParen,
    TokenKind::LBracket,
    TokenKind::RBracket,
    TokenKind::LBrace,
    TokenKind::RBrace,
    TokenKind::DollarParen,
    TokenKind::DollarBrace,
    TokenKind::DoubleQuote,
    TokenKind::StrText,
    TokenKind::Escape,
    TokenKind::SqString,
    TokenKind::WordText,
    TokenKind::EnvName,
    TokenKind::Pipe,
    TokenKind::RedirectOut,
    TokenKind::RedirectAppend,
    TokenKind::RedirectIn,
    TokenKind::HereString,
    TokenKind::RedirectAll,
    TokenKind::FdRedirectOut,
    TokenKind::FdRedirectAppend,
    TokenKind::FdDup,
    TokenKind::LongFlag,
    TokenKind::ShortFlag,
    TokenKind::Error,
];

/// Records what a replay produces.
#[derive(Default)]
struct Recorder {
    ranges: Vec<Range<u32>>,
    depth: i64,
    opens: usize,
}

impl Sink for Recorder {
    fn open(&mut self, _kind: NodeKind) {
        self.depth += 1;
        self.opens += 1;
    }

    fn token(&mut self, _kind: TokenKind, range: Range<u32>) {
        assert!(self.depth > 0, "a token must be inside the root");
        self.ranges.push(range);
    }

    fn close(&mut self) {
        self.depth -= 1;
        assert!(self.depth >= 0, "more closes than opens");
    }
}

fn token_strategy() -> impl Strategy<Value = Token> {
    (prop::sample::select(ALL_KINDS), 1u32..4).prop_map(|(kind, len)| {
        let len = if matches!(kind, TokenKind::Indent | TokenKind::Dedent) {
            0
        } else {
            len
        };
        Token { kind, len }
    })
}

fn check_covers(tokens: &[Token]) {
    let parsed = parse(tokens);
    let mut recorder = Recorder::default();
    replay(&parsed.events, tokens, &mut recorder);
    assert_eq!(recorder.depth, 0);
    assert!(recorder.opens > 0, "there must be a root node");
    let mut offset = 0;
    let expected: Vec<Range<u32>> = tokens
        .iter()
        .map(|token| {
            let range = offset..offset + token.len;
            offset += token.len;
            range
        })
        .collect();
    assert_eq!(recorder.ranges, expected);
}

/// Tokens that open a nested construct, to drive the parser deep.
const OPENERS: &[TokenKind] = &[
    TokenKind::LParen,
    TokenKind::LBracket,
    TokenKind::LBrace,
    TokenKind::DollarParen,
    TokenKind::DollarBrace,
    TokenKind::DoubleQuote,
    TokenKind::Minus,
    TokenKind::NotKw,
    TokenKind::IfKw,
    TokenKind::MatchKw,
    TokenKind::TryKw,
    TokenKind::OkKw,
    TokenKind::Indent,
];

fn nested_strategy() -> impl Strategy<Value = Vec<Token>> {
    let prefix = prop::collection::vec(token_strategy(), 0..4);
    let openers = prop::collection::vec(prop::sample::select(OPENERS), 0..3000);
    let tail = prop::collection::vec(token_strategy(), 0..8);
    (prefix, openers, tail).prop_map(|(mut tokens, openers, tail)| {
        tokens.extend(openers.into_iter().map(|kind| Token {
            kind,
            len: u32::from(kind != TokenKind::Indent),
        }));
        tokens.extend(tail);
        tokens
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn parse_covers_every_token_once(tokens in prop::collection::vec(token_strategy(), 0..96)) {
        check_covers(&tokens);
    }

    #[test]
    fn deep_nesting_doesnt_overflow(tokens in nested_strategy()) {
        check_covers(&tokens);
    }

    #[test]
    fn parse_covers_lexed_source(src in "[ a-z0-9$(){}\\[\\]\"'=.,:|<>&+*/%!\n-]{0,80}") {
        let lexed = trsh_lexer::lex(&src);
        check_covers(&lexed.tokens);
    }
}
