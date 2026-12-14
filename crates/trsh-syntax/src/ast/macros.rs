//! The macro that turns the table in `nodes.rs` into views.
//!
//! The table is a list of items, each a `struct` (a view of one node kind, named after it) or
//! an `enum` (a view that is one of several). A struct lists its parts in order, each with the
//! type its accessor returns:
//!
//! ```text
//! struct LetStmt {
//!     /// The variable it declares.
//!     name: Required<Name>,
//!     /// Its value.
//!     value: Required<Expr>,
//! }
//! ```
//!
//! A part's type is `P`, `Required<P>`, `Option<P>`, `Option<Required<P>>`, `Many<P>` or
//! `Many<Required<P>>`, and `Option<Required<P>>` may say which tokens begin it, as in
//! `default: Option<Required<Expr>> begun by Eq`; see [`Part::begun_by`](super::Part::begun_by).
//! A piece `P` is a view, or `token(Ident | Var)` for a [`SyntaxToken`](crate::SyntaxToken) of
//! one of those kinds. An enum lists its variants, each holding a piece.
//!
//! The `@parts` arms are tried in order, but no two of them match the same part, so their order
//! doesn't matter: a piece is a name, then arguments in parentheses for `token`, so
//! `Option<P>` can't match `Option<Required<P>>`, where the `Required` is followed by `<`, not
//! `>` or `(`, and the bare piece arm can't match any wrapper. Reversing them all builds the
//! same views. Each arm turns the piece into one token tree, `(View)` or
//! `(token Ident | Var)`, for the arms after it.
//!
//! For each struct the macro makes the view, its [`AstNode`](super::AstNode) impl, an
//! accessor per part and its `PARTS`; for each enum, the enum and its
//! [`AstNode`](super::AstNode) impl if all its variants are nodes, else a `syntax` method
//! giving an element. At the end it makes [`VIEW_KINDS`](super::VIEW_KINDS) and
//! [`parts`](super::parts), over every node kind.

macro_rules! ast {
    // Items, one at a time, collecting the structs' names for `VIEW_KINDS` and `parts`.
    (@items [$($structs:ident)*]) => {
        /// The node kinds that have a view, in the table's order: all but `Error` and
        /// `Missing`, as [`parts`] says.
        pub const VIEW_KINDS: &[NodeKind] = &[$(NodeKind::$structs),*];

        /// The parts of a node of `kind`, in order, as its view's `PARTS`; `None` for an
        /// `Error` or `Missing` node, which has no view.
        pub fn parts(kind: NodeKind) -> Option<&'static [Part]> {
            match kind {
                $(NodeKind::$structs => Some($structs::PARTS),)*
                NodeKind::Error | NodeKind::Missing => None,
            }
        }
    };
    (@items [$($structs:ident)*]
        $(#[$attr:meta])* struct $name:ident { $($parts:tt)* }
        $($rest:tt)*
    ) => {
        ast!(@struct $(#[$attr])* $name { $($parts)* });
        ast!(@items [$($structs)* $name] $($rest)*);
    };
    (@items [$($structs:ident)*]
        $(#[$attr:meta])* enum $name:ident { $($variants:tt)* }
        $($rest:tt)*
    ) => {
        ast!(@enum $(#[$attr])* $name { $($variants)* });
        ast!(@items [$($structs)*] $($rest)*);
    };

    (@struct $(#[$attr:meta])* $name:ident { $($parts:tt)* }) => {
        $(#[$attr])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name<'a> {
            syntax: SyntaxNode<'a>,
        }

        impl<'a> AstNode<'a> for $name<'a> {
            fn cast(node: SyntaxNode<'a>) -> Option<Self> {
                (node.kind() == NodeKind::$name).then_some($name { syntax: node })
            }

            fn syntax(self) -> SyntaxNode<'a> {
                self.syntax
            }
        }

        impl PieceKinds for $name<'_> {
            fn accepts(kind: SyntaxKind) -> bool {
                kind == SyntaxKind::Node(NodeKind::$name)
            }
        }

        impl<'a> Piece<'a> for $name<'a> {
            fn cast(first: SyntaxElement<'a>) -> Option<Self> {
                support::node_piece(first)
            }
        }

        ast!(@parts $name [0] [] [] $($parts)*);
    };

    // A struct's parts, one at a time, collecting the `Part`s and the accessors.
    (@parts $name:ident [$($index:tt)*] [$($table:tt)*] [$($accessors:tt)*]) => {
        impl $name<'_> {
            /// Its parts, in order.
            pub const PARTS: &'static [Part] = &[$($table)*];
        }

        impl<'a> $name<'a> {
            $($accessors)*
        }
    };
    (@parts $name:ident [$($index:tt)*] [$($table:tt)*] [$($accessors:tt)*]
        $(#[$attr:meta])* $part:ident : Option<Required<$p:ident $(($($args:tt)*))?>> $(begun by $($begun_by:ident)|+)?,
        $($rest:tt)*
    ) => {
        ast!(@part $name [$($index)*] [$($table)*] [$($accessors)*]
            $(#[$attr])* $part OptionalRequired optional_required
            (Option<Required<'a, ast!(@type ($p $($($args)*)?))>>) ($p $($($args)*)?) [$($($begun_by)+)?]
            $($rest)*);
    };
    (@parts $name:ident [$($index:tt)*] [$($table:tt)*] [$($accessors:tt)*]
        $(#[$attr:meta])* $part:ident : Many<Required<$p:ident $(($($args:tt)*))?>>,
        $($rest:tt)*
    ) => {
        ast!(@part $name [$($index)*] [$($table)*] [$($accessors)*]
            $(#[$attr])* $part ManyRequired many
            (Many<'a, Required<'a, ast!(@type ($p $($($args)*)?))>>) ($p $($($args)*)?) []
            $($rest)*);
    };
    (@parts $name:ident [$($index:tt)*] [$($table:tt)*] [$($accessors:tt)*]
        $(#[$attr:meta])* $part:ident : Required<$p:ident $(($($args:tt)*))?>,
        $($rest:tt)*
    ) => {
        ast!(@part $name [$($index)*] [$($table)*] [$($accessors)*]
            $(#[$attr])* $part Required required
            (Required<'a, ast!(@type ($p $($($args)*)?))>) ($p $($($args)*)?) []
            $($rest)*);
    };
    (@parts $name:ident [$($index:tt)*] [$($table:tt)*] [$($accessors:tt)*]
        $(#[$attr:meta])* $part:ident : Option<$p:ident $(($($args:tt)*))?>,
        $($rest:tt)*
    ) => {
        ast!(@part $name [$($index)*] [$($table)*] [$($accessors)*]
            $(#[$attr])* $part Optional optional
            (Option<ast!(@type ($p $($($args)*)?))>) ($p $($($args)*)?) []
            $($rest)*);
    };
    (@parts $name:ident [$($index:tt)*] [$($table:tt)*] [$($accessors:tt)*]
        $(#[$attr:meta])* $part:ident : Many<$p:ident $(($($args:tt)*))?>,
        $($rest:tt)*
    ) => {
        ast!(@part $name [$($index)*] [$($table)*] [$($accessors)*]
            $(#[$attr])* $part Many many
            (Many<'a, ast!(@type ($p $($($args)*)?))>) ($p $($($args)*)?) []
            $($rest)*);
    };
    (@parts $name:ident [$($index:tt)*] [$($table:tt)*] [$($accessors:tt)*]
        $(#[$attr:meta])* $part:ident : $p:ident $(($($args:tt)*))?,
        $($rest:tt)*
    ) => {
        ast!(@part $name [$($index)*] [$($table)*] [$($accessors)*]
            $(#[$attr])* $part Always always
            (ast!(@type ($p $($($args)*)?))) ($p $($($args)*)?) []
            $($rest)*);
    };

    // One part: its `Part`, and its accessor, which calls `support::$find`.
    (@part $name:ident [$($index:tt)*] [$($table:tt)*] [$($accessors:tt)*]
        $(#[$attr:meta])* $part:ident $arity:ident $find:ident ($($ty:tt)*) $piece:tt
        [$($begun_by:ident)*]
        $($rest:tt)*
    ) => {
        ast!(@parts $name [$($index)* + 1]
            [$($table)* Part {
                name: stringify!($part),
                arity: Arity::$arity,
                accepts: ast!(@accepts $piece),
                width: ast!(@width $piece),
                begun_by: &[$(TokenKind::$begun_by),*],
            },]
            [$($accessors)*
                $(#[$attr])*
                pub fn $part(self) -> $($ty)* {
                    support::$find(self.syntax, Self::PARTS, $($index)*)
                }
            ]
            $($rest)*);
    };

    // A piece's type.
    (@type (token $($kind:ident)|+)) => { SyntaxToken<'a> };
    (@type ($view:ident)) => { $view<'a> };

    // Which kinds of child a piece is.
    (@accepts (token $($kind:ident)|+)) => {
        |kind: SyntaxKind| matches!(kind, SyntaxKind::Token($(TokenKind::$kind)|+))
    };
    (@accepts ($view:ident)) => { $view::accepts };

    // How many pieces a piece is: one, but two for `not in`, a `Token<K>`.
    (@width (token $($kind:ident)|+)) => { |_: SyntaxKind| 1 };
    (@width ($view:ident)) => { $view::width };

    // A variant's element.
    (@element (token $($kind:ident)|+) $piece:ident) => { SyntaxElement::Token($piece) };
    (@element ($view:ident) $piece:ident) => { SyntaxElement::from($piece.syntax()) };

    // An enum whose variants are all nodes, which is a node view.
    (@enum $(#[$attr:meta])* $name:ident {
        $($(#[$variant_attr:meta])* $variant:ident($view:ident),)*
    }) => {
        ast!(@enum_common $(#[$attr])* $name { $($(#[$variant_attr])* $variant(($view)),)* });

        impl<'a> AstNode<'a> for $name<'a> {
            fn cast(node: SyntaxNode<'a>) -> Option<Self> {
                <Self as Piece<'a>>::cast(SyntaxElement::Node(node))
            }

            fn syntax(self) -> SyntaxNode<'a> {
                match self {
                    $($name::$variant(view) => view.syntax(),)*
                }
            }
        }
    };
    // An enum with a token variant, whose syntax is an element.
    (@enum $(#[$attr:meta])* $name:ident {
        $($(#[$variant_attr:meta])* $variant:ident($p:ident $(($($args:tt)*))?),)*
    }) => {
        ast!(@enum_common $(#[$attr])* $name {
            $($(#[$variant_attr])* $variant(($p $($($args)*)?)),)*
        });

        impl<'a> $name<'a> {
            pub fn syntax(self) -> SyntaxElement<'a> {
                match self {
                    $($name::$variant(piece) => ast!(@element ($p $($($args)*)?) piece),)*
                }
            }
        }
    };
    (@enum_common $(#[$attr:meta])* $name:ident {
        $($(#[$variant_attr:meta])* $variant:ident($piece:tt),)*
    }) => {
        $(#[$attr])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name<'a> {
            $($(#[$variant_attr])* $variant(ast!(@type $piece)),)*
        }

        impl PieceKinds for $name<'_> {
            fn accepts(kind: SyntaxKind) -> bool {
                $((ast!(@accepts $piece))(kind))||*
            }

            fn width(kind: SyntaxKind) -> usize {
                $(
                    if (ast!(@accepts $piece))(kind) {
                        return (ast!(@width $piece))(kind);
                    }
                )*
                panic!("{kind:?} starts no variant of {}", stringify!($name))
            }
        }

        impl<'a> Piece<'a> for $name<'a> {
            fn cast(first: SyntaxElement<'a>) -> Option<Self> {
                let kind = first.kind();
                $(
                    if (ast!(@accepts $piece))(kind) {
                        return <ast!(@type $piece) as Piece<'a>>::cast(first).map($name::$variant);
                    }
                )*
                None
            }
        }
    };

    (@ $($unmatched:tt)*) => {
        compile_error!(concat!("ast!: can't read ", stringify!($($unmatched)*)));
    };
    ($($items:tt)*) => {
        ast!(@items [] $($items)*);
    };
}

pub(super) use ast;
