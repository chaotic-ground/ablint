# ablint

A linter for [Amber](https://amber-lang.com).

ablint looks for what the Amber compiler does not warn about, mainly functions that are hard to follow.
It reads the syntax only, so it runs without Amber installed.

Use at your own risk.

## Installation

Download the archive for your platform from the [releases](https://github.com/chaotic-ground/ablint/releases)
(Linux and macOS, x86_64 and arm64) and put `ablint` on your `PATH`, or build it with
`cargo install --git https://github.com/chaotic-ground/ablint`.

## Usage

```sh
ablint          # every .ab file here that git does not ignore
ablint src x.ab # only these
ablint --report # the measurements of every function, the most complex first
```

It exits with 1 when something breaks a rule, and with 2 when a file cannot be checked.

## Rules

| Rule | Reports a function or `main` with |
| --- | --- |
| `cognitive-complexity` | a [cognitive complexity](#cognitive-complexity) over 15 |
| `nesting-depth` | code more than 4 levels deep |
| `function-lines` | more than 50 lines |
| `parameter-count` | more than 6 parameters |

`test` blocks are not measured. The other rules look for one mistake each:

| Rule | Reports |
| --- | --- |
| `mutable-global` | a `let` outside every function; `const` is fine |
| `unchecked-assert` | an `assert` or `assert_eq` of `std/test` without `?` in a `test` block, where its failure is ignored unless it runs last |
| `duplicate-import` | a file that one program imports under two paths, such as `x.ab` and `./x.ab`: Amber compiles it twice, each copy with its own global variables |

`duplicate-import` follows imports only into the files being linted.

### Turning rules off

Every rule is on by default. `ablint.toml`, in the directory ablint runs in, turns rules off one by one
or changes their limits:

```toml
[rules]
mutable-global = false
cognitive-complexity = 20
```

A comment right above a function, `main`, variable, assertion or import exempts only that one:

```ab
// ablint: allow mutable-global
let moved_lock = ""
```

List several rules with commas. A misspelled rule, in either place, is an error.

### Cognitive complexity

The score follows [cognitive complexity] as other linters count it: what breaks the straight flow of the
code costs a point, and more the deeper it is nested.

| Syntax | Cost |
| --- | --- |
| `if`, `then … else`, `for`, `while`, `loop` | 1 + nesting |
| `failed`, `succeeded` and `exited` blocks | 1 + nesting |
| `else` | 1; an `if` alone in it adds nothing |
| if-chain | 1 for each branch and the `else`, + nesting once |
| `and`, `or` | 1 for each run of the same operator |
| `?`, `trust` | 0 |
| shell code in `$ … $` | 0 |

[cognitive complexity]: https://clang.llvm.org/extra/clang-tidy/checks/readability/function-cognitive-complexity.html

## Development

Run `lefthook install` once to format on commit, and run Clippy and the tests on push.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
