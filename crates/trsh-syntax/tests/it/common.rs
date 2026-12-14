use trsh_syntax::SyntaxTree;

/// Parses `src`, which tests keep small.
pub fn parse(src: &str) -> SyntaxTree {
    SyntaxTree::parse(src).expect("the source fits")
}
