# The VM

A script runs as bytecode. `crates/trsh-eval/src/vm` has the compiler, which turns the HIR into instructions, and the machine, which runs them. This describes how the parts fit. What each instruction does is on `Op` in `code.rs`.

Two things shaped it:

- **Calls are cheap.** A call is a frame in an arena, not a native call or a future, so recursion uses little memory and waking a deep call costs the same as a shallow one.
- **Waiting is in one place.** Instructions run in a plain synchronous loop. Only the scheduler awaits.

## An example

```
fn fact(n) = if n < 2 then 1 else n * fact(n - 1)

cmd main
    echo "${fact(5)}"
```

```
fact:  ; 6 regs
   0  const       r3, 2
   1  lt          r2, r0, r3
   2  junless     r2, 5
   3  const       r1, 1
   4  jmp         10
   5  mov         r2, r0
   6  const       r5, 1
   7  sub         r4, r0, r5
   8  call        r3, fact, r4
   9  mul         r1, r2, r3
  10  ret         r1

main:  ; 3 regs
   0  begin.cmd   echo
   1  const       r2, 5
   2  call        r1, fact, r2
   3  text        r1
   4  concat      r0, r1:1
   5  push        r0
   6  run
   7  exitok
```

`tests/bytecode` has more of these: each `.trsh` script and the `.bytecode` it compiles to.

## Code

A definition is compiled when it is first called (`Compiled::code`), to a `Code`. Each invocation of a pipeline of two or more in it also gets one, listed as `main/0`, `main/1` and so on.

A `Code` has its instructions, how many registers it needs, and two tables:

- `origins`: for each instruction, the expression, argument, invocation or pipeline it came from. An error looks up its span there, so instructions don't carry spans.
- `catches`: the ranges a `||` covers.

An instruction is small and `Copy`. Constants, names, assignment paths and the like are in the code's `Tables`, and the instruction has an id.

## Registers

A code's variables come first, then temporaries. A temporary is free again once the expression that needed it is done, so later ones reuse it.

A fiber keeps the registers of all its frames in one `Vec`. A `fn`'s frame starts at its first argument, so passing arguments copies nothing:

```
slot       0   1   2   3   4   5   6   7
main       r0  r1  r2
fact(5)            r0  r1  r2  r3  r4  r5
fact(4)                            r0  r1  ...
```

A `cmd`'s frame starts after its caller's registers. What its arguments bind is put in its parameters' registers as it is called (see [Commands](#commands)).

A binary operation can read a variable's own register. If evaluating the right side might set that variable, as in `x + $(bump)`, the left side is copied first (`operands` in `compile.rs`).

In debug builds, `check.rs` checks each code as it is compiled: whichever way an instruction is reached, each register it reads was written.

## Variables of outer definitions

Each frame has a link to the frame of the definition around it. `getup r1, r0^2` reads `r0` two links up, and `set r0^2, r1` assigns it. The compiler knows how many links to follow.

The link isn't the caller: a `cmd` can be called from deeper than where it is defined. `call_link` finds the right frame at each call.

A pipeline invocation's code links to the code the pipeline is in, so its variables are one link up.

A `cmd` can be run above its definition, but not before the variables it reads are declared. Lowering checks that, except for a head known only when it runs, as `$c`: `check_needs` looks whether those variables' registers hold anything yet. So a variable that a definition reads or sets gets its value from a temporary, once the value is complete.

## Fibers

A fiber is a line of execution: registers, open scopes and an innermost frame. A script starts with one. A pipeline of two or more invocations starts one for each, and parks its own until they all end. Nothing else makes fibers: calls, captures and a lone invocation stay in the fiber they are in.

```
echo $(ls | wc -l)

fiber 0   begin.cmd echo ── cap.begin ── pipe ┄┄┄┄ parked ┄┄┄┄ cap.end ── push ── run
fiber 1                                   └─ ls     ┄┄┄ end ─┐    │
fiber 2                                   └─ wc -l  ┄┄┄┄┄┄┄ end ──┘
```

## Waiting

An instruction that has to wait parks its fiber and gives the scheduler a future. The future owns everything it needs, and its result (`Completion`) says how the fiber goes on. These wait:

| | |
|---|---|
| `run` of a program | until it exits and its output is drained |
| `echo`, `print` | until the write is done, unless it is to a capture |
| `redir` | until the file is open |
| `pipe` | until every invocation ends |
| `join`, or an error leaving an invocation | until its here-strings are fed |

The scheduler (`Machine::run`) repeats:

1. Run each ready fiber until it parks, ends or runs out of fuel.
2. If `cmd main` has ended, stop.
3. If no fiber is ready, wait for a future. If some are, only let the runtime check on the outside.
4. Handle every future that is done, which makes fibers ready.

`jmp`, `call` and `run` use fuel. A fiber gets 10,000 for a turn, so a loop in one invocation can't stop the others.

## Streams

A frame has a stdin, stdout and stderr, each one of:

- `Script`: a descriptor of the script's own.
- `Owned`: a file or a pipe's read end that trsh opened. It closes when the last holder lets go.
- `Pipe`: the write end of a pipe to a pipeline's next invocation. It closes the same way.
- `Buffer`: a capture's stdout. Builtins append to it directly.
- `Writer`: a writer the caller of `run` gave.

A program needs real descriptors, so for a `Buffer` or a `Writer` it gets a pipe, which is drained while it runs.

A pipe's reader sees the end only once every write end is closed. So the last invocation of a pipeline's code (`run.tail`) takes the frame's streams instead of sharing them.

Whether a pipe blocks is shared by everything that holds its end, and programs expect it to block. So a `Pipe` is non-blocking until a program first gets it, and blocking from then on (`pipe_end.rs`). Until then a builtin's write to it is async. After that, as to a file or the script's own output, it runs on one of tokio's blocking threads, and holds it until the pipe is read. There are 512 of those: with that many such writes blocked at once, the next one waits for a thread, and the script can hang.

## Commands

An invocation is built up, then run:

```
cat <<< $xs

   3  begin.prog  "cat"       start it
   4  mov         r1, r0
   5  redir       <<< r1      open a pipe for its stdin
   6  run                     start feeding the pipe, run the program, wait for it
   7  join                    wait for the feeding to end
```

Each `push` turns its value into text at once, so a bad argument is reported before the ones after it are evaluated. Null has no text. After a flag in a call of a `cmd`, as in `--tag $tag`, it is kept until `run`, since there it can leave out an option. A number is kept beside its text, since a `num` parameter takes it as it is: `0.00001` has the text `1e-5`, which isn't written as a number.

An argument also keeps how it was written, since a `cmd` reads `--dry` as a flag, but not `'--dry'`, or a `$x` that holds it. A word is written as a flag if it starts with `--`, or with `-` and a letter, so `-1` isn't one:

```
deploy prod --region=$r $x ...$xs

   1  begin.cmd   deploy
   2  const       r3, "prod"
   3  push        r3                a value, never a flag
   4  mov         r3, r0
   5  push.flag   --region=r3       a flag, whose name is known
   6  mov         r3, r1
   7  push        r3
   8  mov         r3, r2
   9  push.all    r3                each item is a flag if it is written as one
  10  run
```

`--exclude=...$xs` is `push.flag --exclude=...r3`, which passes `--exclude=item` for each item of the list, whatever the command is. For a `cmd` with a block, an empty list still leaves an argument, which passes nothing: in `--region --exclude=...$xs eu` the `eu` isn't `--region`'s value, however long the list is. An item with no text, as null or a list, is an error for a program or a builtin; a `cmd` gets it as `--exclude=$item` passes it.

Programs and builtins get the text of every argument as it is. For a `cmd` with a block, `run` matches the arguments to its parameters before it makes the frame, so a mistake is an error in the caller:

1. `CmdParams` (in `trsh-hir`) is a `cmd`'s parameters as a table: positionals, flags by name, and types. It is made from the signature once, at the first call.
2. `Matcher` reads the arguments from left to right, and gives the positionals and the flags passed. Lowering uses the same code for the calls it can check, so the rules and messages are the same. A call with no argument written as a flag skips this step.
3. `CmdParams::bind` reads each argument's text as its parameter's type, unless it was a number for a `num`, and the VM puts what that gives in the parameter's register: text, a number, a bool or a list.

An option that isn't passed and has a default is left out (`Omitted`), and the `cmd`'s code starts by filling it in, as a `fn`'s does:

```
cmd build name --tag=latest --jobs:num=4 --limit:num=$jobs

   0  jset        r1, 2
   1  const       r1, "latest"
   2  jset        r2, 4
   3  const       r2, 4
   4  jset        r3, 7
   5  mov         r3, r2
   6  default     r3, --limit:num   make it what an argument with its text would be
```

The half-built invocation is a scope on the fiber, since evaluating an argument can run other commands. An open capture and here-strings being fed are the other two kinds of scope.

## Errors

An error in an instruction unwinds its fiber (`unwind`):

1. If here-strings of the invocation this frame is running are still being fed, park until they are, then go on. Those of the caller's wait until this frame is left, since it holds the end they are read from.
2. If a program or `cmd` failed and a `||` covers the instruction, close the scopes opened since, and go on at the `||`'s right side.
3. Otherwise leave the frame, add the call to the error's call chain, and repeat in the caller.

An error that leaves a fiber's last frame ends the fiber. When the last fiber of a pipeline ends, `pipeline_outcome` decides whether the pipeline failed. If so, the error goes on from the fiber that waited for it. `go_on` is a loop, so hundreds of nested pipelines don't recurse.

```
let tag = $(git describe) || 'none'

   0  cap.begin
   1  begin.prog  "git"
   2  const       r1, "describe"
   3  push        r1
   4  run
   5  cap.end     r0
   6  jmp         8
   7  const       r0, "none"
   8  exitok
      .catch      0..7 -> 7, scopes 0
```

If `git` fails, 4 is in `0..7`, so the capture is closed (`scopes 0`) and 7 runs. A type error isn't caught.

## Limits

- Calls nest 1,000 deep. The next is an error.
- The machine runs on a 64 MB stack of its own. It doesn't recurse, but dropping, comparing and formatting a value do, as deep as the value nests.

## Adding an instruction

1. Add it to `Op`, with a description that starts with how it is listed.
2. Emit it in `compile.rs`, with an origin if it can fail.
3. Run it in `run_frame`. If it can wait, return what `wait` gives, and add a `Completion`.
4. List it in `listing.rs`, and add a script to `tests/bytecode`.
