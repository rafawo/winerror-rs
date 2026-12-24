// Copyright (c) 2020-2026 Rafael Alcaraz Mercado. All rights reserved.
// Licensed under the Apache License, Version 2.0
// <LICENSE-APACHE or http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your option.
// All files in the project carrying such notice may not be copied, modified, or distributed
// except according to those terms.
// THE SOURCE CODE IS AVAILABLE UNDER THE ABOVE CHOSEN LICENSE "AS IS", WITH NO WARRANTIES.

//! A shared error type for Rust wrappers of Windows APIs, such as hcs-rs and virtdisk-rs.
//!
//! Windows APIs report failure as an `HRESULT` or as a Win32 error code. This
//! crate gives both one representation, [`HResult`], and one error type,
//! [`Error`], that keeps the exact code, optionally carries extra detail (such
//! as the JSON result document that the Host Compute Service returns with a
//! failed operation), and implements [`std::error::Error`].
//!
//! Errors are matched against named constants rather than enum variants, so
//! codes added by newer Windows releases never need a new version of this
//! crate to be represented:
//!
//! ```
//! use winerror_rs::{codes, Error, HResult};
//!
//! fn start() -> winerror_rs::Result<()> {
//!     Err(Error::new(codes::HCS_E_INVALID_STATE))
//! }
//!
//! match start() {
//!     Err(e) if e.code() == codes::HCS_E_INVALID_STATE => { /* already running */ }
//!     other => other.unwrap(),
//! }
//!
//! // Win32 error codes become HRESULTs with `HRESULT_FROM_WIN32` semantics.
//! assert_eq!(HResult::from_win32(2), codes::ERROR_FILE_NOT_FOUND);
//! assert_eq!(codes::ERROR_FILE_NOT_FOUND.to_win32(), Some(2));
//! ```
//!
//! The crate builds on every platform. Looking up the system message text for
//! a code (used by `Display`) only happens on Windows; elsewhere the message is
//! empty and `Display` prints the code alone.
//!
//! # HRESULT layout
//!
//! <pre>
//!  3 3 2 2 2 2 2 2 2 2 2 2 1 1 1 1 1 1 1 1 1 1
//!  1 0 9 8 7 6 5 4 3 2 1 0 9 8 7 6 5 4 3 2 1 0 9 8 7 6 5 4 3 2 1 0
//! +-+-+-+-+-+---------------------+-------------------------------+
//! |S|R|C|N|r|    Facility         |               Code            |
//! +-+-+-+-+-+---------------------+-------------------------------+
//! </pre>
//!
//! `S` is the severity (1 means failure) and `N` marks a mapped `NTSTATUS`.
//! Win32 error codes map to facility 7 (`FACILITY_WIN32`).

#![warn(missing_docs)]

pub mod codes;

use std::fmt;

/// Facility of HRESULTs that wrap a Win32 error code.
const FACILITY_WIN32: u32 = 7;

/// Bit that marks an HRESULT mapped from an `NTSTATUS`.
const FACILITY_NT_BIT: u32 = 0x1000_0000;

/// A Windows `HRESULT`: a 32-bit status code, negative on failure.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[repr(transparent)]
pub struct HResult(pub i32);

impl HResult {
    /// The success code `S_OK`.
    pub const S_OK: HResult = HResult(0);

    /// Converts a Win32 error code, with the semantics of `HRESULT_FROM_WIN32`.
    ///
    /// Values that already have the failure bit set (some headers define
    /// HRESULT-shaped codes as Win32 errors) and zero are returned unchanged.
    pub const fn from_win32(code: u32) -> Self {
        if code as i32 <= 0 {
            HResult(code as i32)
        } else {
            HResult(((code & 0xFFFF) | (FACILITY_WIN32 << 16) | 0x8000_0000) as i32)
        }
    }

    /// Converts an `NTSTATUS`, with the semantics of `HRESULT_FROM_NT`.
    pub const fn from_nt(status: i32) -> Self {
        HResult(status | FACILITY_NT_BIT as i32)
    }

    /// Returns `true` for success codes (`S_OK`, `S_FALSE` and the like).
    pub const fn is_ok(self) -> bool {
        self.0 >= 0
    }

    /// Returns `true` for failure codes.
    pub const fn is_err(self) -> bool {
        self.0 < 0
    }

    /// The facility field.
    pub const fn facility(self) -> u16 {
        ((self.0 as u32 >> 16) & 0x1FFF) as u16
    }

    /// The code field: the low 16 bits.
    pub const fn code(self) -> u16 {
        (self.0 as u32 & 0xFFFF) as u16
    }

    /// The raw value as an unsigned 32-bit number, as it is usually written.
    pub const fn as_u32(self) -> u32 {
        self.0 as u32
    }

    /// The Win32 error code, if this is a failure in `FACILITY_WIN32`.
    pub const fn to_win32(self) -> Option<u32> {
        if self.is_err() && self.facility() as u32 == FACILITY_WIN32 {
            Some(self.code() as u32)
        } else {
            None
        }
    }

    /// `Ok(())` for a success code, otherwise the code as an [`Error`].
    pub fn ok(self) -> Result<()> {
        if self.is_ok() {
            Ok(())
        } else {
            Err(Error::new(self))
        }
    }

    /// The system message text for this code, without trailing whitespace.
    ///
    /// Always empty on platforms other than Windows, and empty on Windows when
    /// the system has no message for the code.
    pub fn message(self) -> String {
        sys::message(self)
    }
}

impl fmt::Debug for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HResult({:#010X})", self.as_u32())
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#010X}", self.as_u32())
    }
}

impl fmt::LowerHex for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(&self.as_u32(), f)
    }
}

impl fmt::UpperHex for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::UpperHex::fmt(&self.as_u32(), f)
    }
}

impl From<i32> for HResult {
    fn from(value: i32) -> Self {
        HResult(value)
    }
}

impl From<HResult> for i32 {
    fn from(value: HResult) -> Self {
        value.0
    }
}

/// An error from a Windows API: the exact [`HResult`], plus optional detail.
///
/// `Display` prints the system message and the code, for example
/// `The operation is not valid in the current state. (0x80370105)`. The
/// alternate form (`{:#}`) also prints the detail, which can be long: for the
/// Host Compute Service it is the operation's JSON result document.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Error {
    code: HResult,
    detail: Option<Box<str>>,
}

impl Error {
    /// An error with the given code and no detail.
    pub const fn new(code: HResult) -> Self {
        Error { code, detail: None }
    }

    /// An error with the given code and detail text.
    pub fn with_detail(code: HResult, detail: impl Into<String>) -> Self {
        Error {
            code,
            detail: Some(detail.into().into_boxed_str()),
        }
    }

    /// An error from a Win32 error code (see [`HResult::from_win32`]).
    pub const fn from_win32(code: u32) -> Self {
        Error::new(HResult::from_win32(code))
    }

    /// The error from the calling thread's last Win32 error (`GetLastError`).
    ///
    /// On platforms other than Windows this returns `E_FAIL`.
    pub fn from_last_error() -> Self {
        Error::from_win32(sys::last_error())
    }

    /// The code.
    pub const fn code(&self) -> HResult {
        self.code
    }

    /// The detail text, if any.
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }

    /// Returns the error with its detail replaced.
    pub fn set_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into().into_boxed_str());
        self
    }

    /// The system message text for the code (see [`HResult::message`]).
    pub fn message(&self) -> String {
        self.code.message()
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("Error");
        d.field("code", &self.code);
        let message = self.message();
        if !message.is_empty() {
            d.field("message", &message);
        }
        if let Some(detail) = &self.detail {
            d.field("detail", detail);
        }
        d.finish()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = self.message();
        if message.is_empty() {
            write!(f, "HRESULT {}", self.code)?;
        } else {
            write!(f, "{message} ({})", self.code)?;
        }
        if f.alternate() {
            if let Some(detail) = &self.detail {
                write!(f, "\n{detail}")?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

impl From<HResult> for Error {
    fn from(code: HResult) -> Self {
        Error::new(code)
    }
}

impl From<std::io::Error> for Error {
    /// Keeps the OS error code when there is one; otherwise `E_FAIL`, with the
    /// I/O error's text as detail.
    fn from(error: std::io::Error) -> Self {
        match error.raw_os_error() {
            Some(code) => Error::from_win32(code as u32),
            None => Error::with_detail(codes::E_FAIL, error.to_string()),
        }
    }
}

impl From<Error> for std::io::Error {
    /// Win32 errors become OS errors (so `ErrorKind` works); anything else is
    /// wrapped with `std::io::Error::other`.
    fn from(error: Error) -> Self {
        match error.code.to_win32() {
            Some(code) if error.detail.is_none() => std::io::Error::from_raw_os_error(code as i32),
            _ => std::io::Error::other(error),
        }
    }
}

/// `Result` with [`Error`] as the default error type.
pub type Result<T, E = Error> = core::result::Result<T, E>;

#[cfg(windows)]
mod sys {
    use super::HResult;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Diagnostics::Debug::{
        FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS, FormatMessageW,
    };

    pub(crate) fn message(code: HResult) -> String {
        let mut buffer = [0u16; 2048];
        // SAFETY: the buffer pointer and its length in u16 units describe a
        // valid writable buffer; no source module or insert arguments are used.
        let len = unsafe {
            FormatMessageW(
                FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
                core::ptr::null(),
                code.as_u32(),
                0,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                core::ptr::null(),
            )
        };
        let text = String::from_utf16_lossy(&buffer[..len as usize]);
        text.trim_end().to_owned()
    }

    pub(crate) fn last_error() -> u32 {
        // SAFETY: GetLastError has no preconditions.
        unsafe { GetLastError() }
    }
}

#[cfg(not(windows))]
mod sys {
    use super::HResult;

    pub(crate) fn message(_code: HResult) -> String {
        String::new()
    }

    pub(crate) fn last_error() -> u32 {
        super::codes::E_FAIL.as_u32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_win32_matches_the_macro() {
        assert_eq!(HResult::from_win32(0), HResult::S_OK);
        assert_eq!(HResult::from_win32(2).as_u32(), 0x8007_0002);
        assert_eq!(HResult::from_win32(5).as_u32(), 0x8007_0005);
        // Already HRESULT-shaped values pass through unchanged.
        assert_eq!(HResult::from_win32(0xC037_0100).as_u32(), 0xC037_0100);
    }

    #[test]
    fn from_nt_sets_the_nt_bit() {
        assert_eq!(
            HResult::from_nt(0xC035_0002_u32 as i32).as_u32(),
            0xD035_0002
        );
    }

    #[test]
    fn fields() {
        let hr = codes::HCS_E_INVALID_STATE;
        assert_eq!(hr.as_u32(), 0x8037_0105);
        assert!(hr.is_err());
        assert!(!hr.is_ok());
        assert_eq!(hr.facility(), 0x37);
        assert_eq!(hr.code(), 0x0105);
        assert_eq!(hr.to_win32(), None);
        assert_eq!(codes::ERROR_ACCESS_DENIED.to_win32(), Some(5));
        assert!(HResult(1).is_ok());
    }

    #[test]
    fn ok_maps_success_and_failure() {
        assert_eq!(HResult::S_OK.ok(), Ok(()));
        assert_eq!(HResult(1).ok(), Ok(()));
        assert_eq!(codes::E_FAIL.ok(), Err(Error::new(codes::E_FAIL)));
    }

    #[test]
    fn constants_work_as_patterns() {
        let describe = |hr: HResult| match hr {
            codes::HCS_E_SYSTEM_NOT_FOUND => "not found",
            codes::HCS_E_INVALID_STATE => "invalid state",
            _ => "other",
        };
        assert_eq!(describe(HResult(0x8037_010E_u32 as i32)), "not found");
        assert_eq!(describe(HResult(0x8037_0105_u32 as i32)), "invalid state");
        assert_eq!(describe(codes::E_FAIL), "other");
    }

    #[test]
    fn generated_constants_match_known_values() {
        assert_eq!(codes::E_FAIL.as_u32(), 0x8000_4005);
        assert_eq!(codes::E_INVALIDARG.as_u32(), 0x8007_0057);
        assert_eq!(codes::ERROR_FILE_NOT_FOUND.as_u32(), 0x8007_0002);
        assert_eq!(
            codes::ERROR_VMCOMPUTE_TERMINATED_DURING_START.as_u32(),
            0xC037_0100
        );
        assert_eq!(codes::ERROR_HV_INVALID_HYPERCALL_CODE.as_u32(), 0xC035_0002);
    }

    #[test]
    fn display_and_debug() {
        let e = Error::with_detail(codes::HCS_E_INVALID_STATE, r#"{"Error":-2143878907}"#);
        let shown = e.to_string();
        assert!(shown.contains("0x80370105"), "{shown}");
        assert!(
            !shown.contains("Error\":"),
            "detail only in alternate form: {shown}"
        );
        let alternate = format!("{e:#}");
        assert!(
            alternate.ends_with(r#"{"Error":-2143878907}"#),
            "{alternate}"
        );
        let debug = format!("{e:?}");
        assert!(
            debug.contains("HResult(0x80370105)") && debug.contains("detail"),
            "{debug}"
        );
        assert_eq!(format!("{:x}", codes::E_FAIL), "80004005");
        assert_eq!(codes::E_FAIL.to_string(), "0x80004005");
    }

    #[cfg(not(windows))]
    #[test]
    fn display_without_message_shows_the_code() {
        assert_eq!(Error::new(codes::E_FAIL).to_string(), "HRESULT 0x80004005");
    }

    #[cfg(windows)]
    #[test]
    fn display_includes_the_system_message() {
        let e = Error::new(codes::ERROR_FILE_NOT_FOUND);
        assert!(!e.message().is_empty());
        assert!(e.to_string().ends_with("(0x80070002)"));
    }

    #[test]
    fn io_error_round_trip() {
        let io = std::io::Error::from_raw_os_error(5);
        let e = Error::from(io);
        assert_eq!(e.code(), codes::ERROR_ACCESS_DENIED);
        let back = std::io::Error::from(e);
        assert_eq!(back.raw_os_error(), Some(5));

        let other = std::io::Error::other("boom");
        let e = Error::from(other);
        assert_eq!(e.code(), codes::E_FAIL);
        assert_eq!(e.detail(), Some("boom"));
        let back = std::io::Error::from(Error::new(codes::HCS_E_INVALID_STATE));
        assert_eq!(back.raw_os_error(), None);
    }

    #[test]
    fn error_is_send_sync_and_static() {
        fn check<T: Send + Sync + 'static + std::error::Error>() {}
        check::<Error>();
    }

    #[test]
    fn question_mark_into_box_dyn_error() {
        fn inner() -> Result<()> {
            Err(codes::HCS_E_SYSTEM_NOT_FOUND.into())
        }
        fn outer() -> core::result::Result<(), Box<dyn std::error::Error>> {
            inner()?;
            Ok(())
        }
        assert!(outer().is_err());
    }
}
