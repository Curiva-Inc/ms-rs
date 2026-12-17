# ms-rs: a Rust port of `ms`

A Rust (napi-rs) port of [vercel/ms](https://github.com/vercel/ms) (MIT, commit `4ff48cec099f0514c3e9bbca18706c9c21122bfb`), made by Curiva as the first run of its Rust-port process. The original TypeScript is kept unchanged in `src/`, because the behaviour checks compare the port against it. Upstream's CI and release workflows are not included.

The port is `rust/index-rs/src/port.rs`. Everything else under `rust/index-rs/` is generated bridge code.

## Status (13 Dec 2026)

- Behaviour: 853 of 853 recorded cases match, including the exact text of the 66 thrown errors. 9,774 fresh fuzz cases (seed 7) match. The recording was made inside rust-anything's Linux `--sandbox`.
- `rust-anything gate`: passed (build, tests, clippy, fmt, held-out inputs, no unexplained loosenings). One `// INFALLIBLE:` marker, on the constant regex.
- Not done: no independent critic review (five were started and stopped before any verdict), `cargo deny` and `cargo audit` were not confirmed, and the wasm bridge was not built.
- Tests in the crate: `cargo test` in `rust/index-rs` replays the 853 recorded cases against `port.rs` directly, without Node or the napi bridge, plus four hand-written checks (`tests/recorded_cases.rs`, added 17 Dec 2026).
- Example: `cargo run --release --example basic` in `rust/index-rs` calls `parse`, `ms` and `format` from Rust and checks the results.
- Speed: called from Node, the port is about 4.3x slower overall than the original (geometric mean). The napi crossing dominates for these tiny string functions, and `parse` and `parseStrict` are also slower in the port itself. Do not use this port for speed. It is an exercise of the process, not a replacement for `ms`.

## Reproduce

```sh
cargo install rust-anything --version 5.3.1 --locked   # Node 22.6+ is needed for TypeScript units
rust-anything bridge . src/index.ts --kind napi        # already done; the crate is in rust/index-rs
rust-anything record rust/index-rs --sandbox --messages
rust-anything build rust/index-rs
rust-anything diff rust/index-rs
rust-anything gate rust/index-rs
```

Licence: MIT, unchanged from the original (`LICENSE`, Copyright (c) 2025 Vercel, Inc.).
