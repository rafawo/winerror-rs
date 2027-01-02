# winerror-rs

[![CI](https://github.com/rafawo/winerror-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/rafawo/winerror-rs/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/winerror-rs.svg)](https://crates.io/crates/winerror-rs)
[![docs.rs](https://img.shields.io/docsrs/winerror-rs)](https://docs.rs/winerror-rs)

One error type for Windows APIs: `HRESULT` and Win32 error codes in a single
`Error` that implements `std::error::Error`, with named constants for the
virtualization APIs (Host Compute Service, Host Compute Network, Hyper-V,
VirtDisk and the VM saved state dump provider).

It is the shared error type of the
[hcs-rs](https://github.com/rafawo/hcs-rs),
[virtdisk-rs](https://github.com/rafawo/virtdisk-rs),
[vmsavedstatetodump-rs](https://github.com/rafawo/vmsavedstatetodump-rs) and
[winutils-rs](https://github.com/rafawo/winutils-rs) crates, and is useful on
its own for any code that calls Windows APIs.

```rust
use winerror_rs::{codes, Error, HResult, Result};

fn start() -> Result<()> {
    Err(Error::with_detail(codes::HCS_E_INVALID_STATE, r#"{"Error":-2143878907}"#))
}

fn main() -> Result<()> {
    match start() {
        Err(e) if e.code() == codes::HCS_E_INVALID_STATE => println!("already running: {e}"),
        other => other?,
    }
    assert_eq!(HResult::from_win32(2), codes::ERROR_FILE_NOT_FOUND);
    Ok(())
}
```

## Design

- **`HResult`** is a `#[repr(transparent)]` newtype over the raw `i32`. Every
  code is kept as is, including ones newer than this crate.
- **`Error`** carries the `HResult` plus optional detail text. The Host Compute
  Service returns a JSON result document with a failed operation; it travels
  with the error instead of beside it. `context` puts what failed before the
  detail. `Display` prints the system message and the code; `{:#}` adds the
  detail. It is also the error's `source`, so `anyhow` and others that print
  the causes of an error show it.
- **Constants, not an enum.** `codes` holds about 330 named constants. They work
  as `match` patterns, and new Windows error codes never need a new release to
  be represented. Their values come from
  [windows-sys](https://crates.io/crates/windows-sys) at compile time. Only 16
  that its `Win32::Foundation` doesn't have are written out.
- **Win32 codes become HRESULTs** with `HRESULT_FROM_WIN32` semantics, so one
  type covers APIs that return either.
- **Portable.** The crate builds and tests on every platform. Message lookup
  (`FormatMessageW`) only happens on Windows.

No `windows-sys` type appears in the public API, so `windows-sys` releases
never force a breaking release of this crate.

## Changelog

The same entries are kept in [CHANGELOG.md](CHANGELOG.md).

### 0.1.0 - Unreleased

First release.

- `HResult`: newtype over the raw `HRESULT`, with `from_win32`, `from_nt`,
  field accessors, `to_win32`, `ok` and system message lookup.
- `Error`: the code plus optional detail, to which `context` adds; implements
  `std::error::Error`, whose `source` is the detail, and converts to and from
  `std::io::Error`. That keeps the code, and the `ErrorKind` where Windows has a
  code for it.
- `Result<T, E = Error>`.
- `codes`: about 330 named constants for COM, common Win32, sockets, HCS, HCN,
  GCN, VMCOMPUTE, Hyper-V, WHV, VirtDisk, VSMB and saved state dump errors,
  generated from windows-sys 0.101 by `tools/gen_codes.py`.
- Licensed under MIT OR Apache-2.0.

## Minimum supported Rust version

1.85.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
