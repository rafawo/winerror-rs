# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/).

## [0.1.0] - Unreleased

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
- Licensed under MIT OR Apache-2.0 (previously MIT only).

[0.1.0]: https://github.com/rafawo/winerror-rs/releases/tag/v0.1.0
