# AGENTS.md

trsh is a scripting shell in Rust: commands and pipes look like a shell, values are structured, and every failure points at its source. Cargo workspace, Rust beta toolchain (`rust-toolchain.toml`). The language design is the Claude Doc "trsh language design" (https://claude.ai/artifact/J38aqUgvQeGG9su8YHSCKV).

## Build and test

- `cargo nextest run --workspace` (always nextest, not `cargo test`), `cargo fmt --all`, and `cargo clippy --workspace --all-targets -- -D warnings`. Run all three before committing.
- `cargo bench -p trsh-eval` times running scripts, with divan.
- A test must finish within 10 s: `.config/nextest.toml` stops it then. Make a slow test faster; don't raise the limit.
- Lints are configured in the root `Cargo.toml`. Silence one locally with `#[expect(clippy::..., reason = "...")]`, not `#[allow]`.
- Snapshot tests use `expect-test`. Update them with `UPDATE_EXPECT=1 cargo test -p <crate>`, not nextest: nextest runs each test in its own process, and processes updating one file clobber each other's edits. Then review every changed snapshot by eye before committing.

## Architecture

```
text -> lexer (modes + layout) -> parser (events) -> CST (syntree) -> AST views -> HIR -> checker / bytecode -> VM
```

- The lexer and the parser don't share state, and the parser never looks at columns. The lexer picks each line's mode (command, expression, signature) lexically and owns layout: it emits `Newline`, `Indent`, `Dedent` and `WordEnd`, and applies the offside rule inside brackets. The token contract is documented in `crates/trsh-lexer/src/token.rs`.
- `trsh-hir` lowers the AST views to HIR and resolves names in the same walk, with a lexical scope stack whose outermost scope is the prelude (`crates/trsh-hir/src/prelude.rs`); each body keeps its own arenas, and a source map points every id back to the tree.
- The parser emits events and knows nothing about the tree library. `trsh-syntax` builds the CST from them: `SyntaxTree::parse` runs the lexer and the parser and replays the events into a syntree tree (`replay` decides where trivia goes), keeping the text and both phases' diagnostics. The CST is lossless: printing it gives back the source byte for byte. Every `Error`, `Missing` and `VarRef` node, and every `Error`, `Cut` and `CutBlock` token, carries the id of the diagnostic it stands for; only the recovery nodes, `Error` and `Missing`, end a line in an error. syntree stays behind `SyntaxNode`, `SyntaxToken` and `SyntaxElement`.
- The parser's snapshot tests are in `trsh-syntax` and print the CST; the parser's own tests are properties of its events.
- AST types are typed views over CST nodes; accessors return `Option` or iterators, so broken code never panics.
- Front-end phases (lexer, layout, parser, lowering, checker) are pure: they take values and return a result plus diagnostics, and never panic on bad user input. Only the driver and the runtime do I/O.
- `trsh-eval` compiles the HIR to bytecode and runs it on fibers. `docs/vm.md` describes how; keep it up to date with `crates/trsh-eval/src/vm`.
- `trsh` is the driver: its library takes a script through every phase and renders errors, and the `trsh` binary is a command line around it. Its tests run the binary.
- Keep the LSP in mind: every phase must work on broken code and keep spans back to the source.

## Code

- Don't identify things by strings. A definition is an id, compared by id; names are interned (`ustr`) and kept for printing. Strings are for text shown to people.
- An index into a collection of entities is a typed index (`index_vec::define_index_type!`) into an `IndexVec`, never a bare `usize`/`u32`. Give each one `MAX_INDEX = u32::MAX as usize;`: the default expands to a deprecated call that fails `-D warnings`.
- Match on our own enums exhaustively, without a `_ =>` arm, so a new variant is a compile error wherever it needs a decision. FIRST and recovery sets over token kinds are the exception.
- Use a `bool` only for something with exactly two states. A bare `true` at a call site is often ambiguous: prefer a two-variant enum.
- For sequences, prefer `&[T]` to `Box<[T]>` to `Vec<T>`: own a `Vec` only if it still grows. Shared immutable data is `Arc<[T]>` / `Arc<str>`, except in the interpreter's runtime values, which are single-threaded and use `Rc`. Short owned strings are `CompactString`.
- In a string literal nothing follows a `\n` escape: a multi-line string is written with real newlines, as a raw string or with `indoc!` in indented code; an input with a line ending in `\` keeps its escapes, since rustfmt can re-indent such a line inside a string, changing its value.
- Prefer typed errors to string errors: an error whose variants say what went wrong, keeping the source error rather than its message. Diagnostics carry a message for people; results callers branch on are enums.
- Represent "absent" with `Option` or a variant, never a sentinel (`""`, a zero span, `-1`).
- An error token, node or value is built only from an `ErrorEmitted`, which only emitting a diagnostic produces, and a phase hands every diagnostic it emitted on in its result (dropping a collector with diagnostics in it panics). So every error in a phase's output has a diagnostic in that output, and code that finds an error already in place reports nothing more. A phase's result carries `tainted_by_errors`, set by the first diagnostic emitted, so a later phase learns whether there was any error from that, not from counting diagnostics or walking the output.
- The never type `!` is stable: write `ControlFlow<!>` or `Result<T, !>`, not `Infallible`.
- Don't access tuple fields as `.0`, `.1`: destructure. Name results with structs, not tuples of three or more.
- Don't decide control flow by counting diagnostics; have the step return a variant.
- An internal invariant violation panics. Never fall back to a default silently.
- Assert aggressively. State every invariant you rely on as an assert: token lengths adding up, a stack being non-empty, ranges being ordered and on char boundaries, nodes being balanced. Use `debug_assert!` for checks on hot paths or checks that cost real time (walking a list, rescanning text), so release builds stay fast and tests still catch the bug where it happens. Use `assert!` where the check is cheap and a violation would corrupt later results.
- Log through `tracing`, never `println!`/`eprintln!`: what happened as the message, what it's about as fields. A script's own output and rendered diagnostics aren't logs.
- Put code needed by more than one crate in a shared crate rather than copying it.

## Structure

- **Avoid special cases.** Don't make one builtin, command or construct behave differently by checking for its name. A special case hides a missing general mechanism, and the next feature has to know about it too. If there's no general rule that covers it, stop and ask: the answer is a language decision.
- One level of abstraction per function. A function that dispatches on a variant keeps each arm to a line or two; anything longer calls a helper named after the construct (`lex_word`, `parse_if`, `lower_match`). An inner closure longer than a few lines gets a top-level name.
- The second time some logic is written, factor it out. Each diagnostic message is built in one named helper, so the same mistake reads the same everywhere.
- Mutable state changes only inside a scoped helper (`with_mode(Mode::Expr, |p| ...)`), never by setting and resetting by hand.

## Tests

- Prefer integration tests in a crate's `tests/` directory, which can only use its public API, to unit tests in `src/`. Tests then pin down behaviour rather than internals, and refactors don't break them. A unit test is for a private helper that can't be reached through the API.
- Each crate has one integration test binary, `tests/it/main.rs`, with the test files as its modules, so shared helpers compile and the library links once. Test helpers or data shared between crates live in the dev-only `trsh-test-support` crate, never in another crate's `tests/` via `#[path]`. Tests driven by files have a binary of their own, since datatest-stable brings its own harness: `crates/trsh-eval/tests/bytecode.rs` checks each `tests/bytecode/**/*.trsh` against the `.bytecode` next to it.
- Avoid stubs and mocks: test against the real thing (real processes, real pipes). A test that stubs what it's about only shows the code does what the stub assumes.
- Test helpers print every diagnostic from every phase they run, so an empty snapshot means there were none.
- Each feature gets tests, and so does every diagnostic. For every program a feature should accept there are many it should reject: list the ways it can be misused and write a case for each, checking the error reads well.
- Diagnostics get a short label on the span and, where it helps, a note or a related span. A message that states a rule says "must".

## Process

- Language decisions belong to the user. Ask, with options, rather than picking one silently, and record the answer in the design doc.
- Report anything in the implementation that doesn't feel clean: a state flag threaded through many functions, a rule that needs lookahead or a second pass, a limit raised to make a test pass, a token or node kind stretched to cover a second meaning. A clean design leads to a clean implementation, so awkward code is often a sign of a design problem. Say where it is and what design change might remove it, rather than working around it quietly.
- Commit as you go, one change per commit. Don't sweep unrelated files into a commit.
- Each git worktree needs its own `CARGO_TARGET_DIR`, or builds overwrite each other and tests run another worktree's code.
