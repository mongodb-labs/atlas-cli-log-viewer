# Contributing

## Prerequisites

- Rust stable toolchain (`rustup install stable`)

## Build

```sh
cargo build
```

## Test

```sh
cargo test
```

### Snapshot tests

This project uses [insta](https://insta.rs) for snapshot testing of TUI rendering. Snapshots live in `src/logviewer/snapshots/`.

When adding or changing TUI components, run the tests and review any snapshot changes:

```sh
cargo insta review
```

Commit updated `.snap` files alongside the code change.

## Code style

Before pushing, make sure formatting and lints pass:

```sh
cargo fmt
cargo clippy
```

CI enforces both.

## Pull requests

- One logical change per PR.
- Ensure `cargo test` and `cargo clippy` pass before opening.
- Commit updated snapshots when TUI rendering changes.
