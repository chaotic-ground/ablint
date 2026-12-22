# ablint

A linter for [Amber](https://amber-lang.com).

ablint looks for what the Amber compiler does not warn about, mainly functions that are hard to follow.
It reads the syntax only, so it runs without Amber installed.

Under construction: so far it only finds the files and reports syntax errors.

Use at your own risk.

## Installation

```sh
cargo install --git https://github.com/chaotic-ground/ablint
```

## Usage

```sh
ablint          # every .ab file here that git does not ignore
ablint src x.ab # only these
```

## Development

Run `lefthook install` once to format on commit, and run Clippy and the tests on push.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
