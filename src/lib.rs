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
use std::io::{self, ErrorKind};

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
    ///
    /// The result isn't the code of the same error from a Win32 function:
    /// [`to_win32`](Self::to_win32) is `None`. Windows' `RtlNtStatusToDosError`
    /// gives that one.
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

    /// The facility, as `HRESULT_FACILITY` gives it: with the bits `N` and `r`
    /// above it. So an `NTSTATUS` is never in the facility of Win32 errors.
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
/// `The system cannot find the file specified. (0x80070002)`. The
/// alternate form (`{:#}`) also prints the detail, which can be long: for the
/// Host Compute Service it is the operation's JSON result document.
///
/// The detail is also the error's [`source`](std::error::Error::source), so
/// whatever prints the causes of an error, as `anyhow` does, prints it too.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Error {
    code: HResult,
    detail: Option<Detail>,
}

/// The detail of an [`Error`], as an error of its own.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Detail(Box<str>);

impl fmt::Debug for Detail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl fmt::Display for Detail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Detail {}

impl Error {
    /// An error with the given code and no detail.
    ///
    /// The code is kept as it is. It should be one of a failure: others make
    /// `error.code().ok()` a success.
    pub const fn new(code: HResult) -> Self {
        Error { code, detail: None }
    }

    /// An error with the given code and detail text.
    pub fn with_detail(code: HResult, detail: impl Into<String>) -> Self {
        Error {
            code,
            detail: Some(Detail(detail.into().into_boxed_str())),
        }
    }

    /// An error from a Win32 error code (see [`HResult::from_win32`]).
    ///
    /// Something failed, so 0, the code for success, only says that the reason
    /// isn't known: it becomes `E_FAIL`.
    pub const fn from_win32(code: u32) -> Self {
        match code {
            0 => Error::new(codes::E_FAIL),
            code => Error::new(HResult::from_win32(code)),
        }
    }

    /// The error from the calling thread's last Win32 error (`GetLastError`).
    ///
    /// Call this right after a function that failed, and only if it sets the last
    /// error. Otherwise this is the error of an earlier call, or `E_FAIL` if there
    /// was none. On platforms other than Windows, it is always `E_FAIL`.
    pub fn from_last_error() -> Self {
        Error::from_win32(sys::last_error())
    }

    /// The code.
    pub const fn code(&self) -> HResult {
        self.code
    }

    /// The detail text, if any.
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_ref().map(|detail| &*detail.0)
    }

    /// Returns the error with `what` before its detail, for example what
    /// failed.
    ///
    /// ```
    /// use winerror_rs::{Error, codes};
    ///
    /// let error = Error::new(codes::ERROR_FILE_NOT_FOUND).context("could not open layer.vhdx");
    /// assert_eq!(error.detail(), Some("could not open layer.vhdx"));
    /// let error = error.context("could not start web");
    /// assert_eq!(
    ///     error.detail(),
    ///     Some("could not start web: could not open layer.vhdx")
    /// );
    /// ```
    #[must_use = "this returns a new error"]
    pub fn context(self, what: impl fmt::Display) -> Self {
        let detail = match &self.detail {
            Some(detail) => format!("{what}: {detail}"),
            None => what.to_string(),
        };
        Error::with_detail(self.code, detail)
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

impl std::error::Error for Error {
    /// The [detail](Error::detail), if any.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.detail.as_ref().map(|detail| detail as _)
    }
}

impl From<HResult> for Error {
    fn from(code: HResult) -> Self {
        Error::new(code)
    }
}

/// The codes for the kinds of I/O errors that have one. If there are several,
/// the first is the one that an error of the kind gets.
const KINDS: &[(ErrorKind, HResult)] = &[
    (ErrorKind::NotFound, codes::ERROR_FILE_NOT_FOUND),
    (ErrorKind::NotFound, codes::ERROR_PATH_NOT_FOUND),
    (ErrorKind::PermissionDenied, codes::ERROR_ACCESS_DENIED),
    (ErrorKind::PermissionDenied, codes::WSAEACCES),
    (ErrorKind::AlreadyExists, codes::ERROR_ALREADY_EXISTS),
    (ErrorKind::AlreadyExists, codes::ERROR_FILE_EXISTS),
    (ErrorKind::NotADirectory, codes::ERROR_DIRECTORY),
    (
        ErrorKind::IsADirectory,
        codes::ERROR_DIRECTORY_NOT_SUPPORTED,
    ),
    (ErrorKind::DirectoryNotEmpty, codes::ERROR_DIR_NOT_EMPTY),
    (ErrorKind::ReadOnlyFilesystem, codes::ERROR_WRITE_PROTECT),
    (ErrorKind::StorageFull, codes::ERROR_DISK_FULL),
    (ErrorKind::QuotaExceeded, codes::ERROR_DISK_QUOTA_EXCEEDED),
    (ErrorKind::FileTooLarge, codes::ERROR_FILE_TOO_LARGE),
    (ErrorKind::NotSeekable, codes::ERROR_SEEK_ON_DEVICE),
    (ErrorKind::CrossesDevices, codes::ERROR_NOT_SAME_DEVICE),
    (ErrorKind::TooManyLinks, codes::ERROR_TOO_MANY_LINKS),
    (ErrorKind::ResourceBusy, codes::ERROR_BUSY),
    (ErrorKind::Deadlock, codes::ERROR_POSSIBLE_DEADLOCK),
    (ErrorKind::BrokenPipe, codes::ERROR_BROKEN_PIPE),
    (ErrorKind::BrokenPipe, codes::ERROR_NO_DATA),
    (ErrorKind::TimedOut, codes::ERROR_TIMEOUT),
    (ErrorKind::TimedOut, codes::WAIT_TIMEOUT),
    (ErrorKind::TimedOut, codes::WSAETIMEDOUT),
    (ErrorKind::InvalidInput, codes::ERROR_INVALID_PARAMETER),
    (ErrorKind::InvalidInput, codes::WSAEINVAL),
    (ErrorKind::InvalidData, codes::ERROR_INVALID_DATA),
    (ErrorKind::UnexpectedEof, codes::ERROR_HANDLE_EOF),
    (ErrorKind::Unsupported, codes::ERROR_NOT_SUPPORTED),
    (ErrorKind::OutOfMemory, codes::ERROR_OUTOFMEMORY),
    (ErrorKind::OutOfMemory, codes::ERROR_NOT_ENOUGH_MEMORY),
    (ErrorKind::Interrupted, codes::WSAEINTR),
    (ErrorKind::WouldBlock, codes::WSAEWOULDBLOCK),
    (ErrorKind::ConnectionRefused, codes::WSAECONNREFUSED),
    (ErrorKind::ConnectionReset, codes::WSAECONNRESET),
    (ErrorKind::ConnectionAborted, codes::WSAECONNABORTED),
    (ErrorKind::NotConnected, codes::WSAENOTCONN),
    (ErrorKind::AddrInUse, codes::WSAEADDRINUSE),
    (ErrorKind::AddrNotAvailable, codes::WSAEADDRNOTAVAIL),
    (ErrorKind::HostUnreachable, codes::WSAEHOSTUNREACH),
    (ErrorKind::HostUnreachable, codes::ERROR_HOST_UNREACHABLE),
    (ErrorKind::NetworkUnreachable, codes::WSAENETUNREACH),
    (
        ErrorKind::NetworkUnreachable,
        codes::ERROR_NETWORK_UNREACHABLE,
    ),
    (ErrorKind::NetworkDown, codes::WSAENETDOWN),
];

/// The kind of I/O error that `code` stands for.
fn kind_of(code: HResult) -> ErrorKind {
    if let Some((kind, _)) = KINDS.iter().find(|(_, known)| *known == code) {
        return *kind;
    }
    match code.to_win32() {
        // The standard library knows more of them.
        Some(code) if cfg!(windows) => io::Error::from_raw_os_error(code as i32).kind(),
        _ => ErrorKind::Other,
    }
}

impl From<io::Error> for Error {
    /// Keeps the error's code: the one of the [`Error`] that it was made from,
    /// or Windows' own. Any other I/O error gets the code for its
    /// [`ErrorKind`], or `E_FAIL` for a kind without one, and its text as
    /// detail.
    fn from(error: io::Error) -> Self {
        // Elsewhere, the number is the platform's own, not a Win32 code.
        if let Some(code) = error.raw_os_error().filter(|_| cfg!(windows)) {
            return Error::from_win32(code as u32);
        }
        if let Some(error) = error.get_ref().and_then(|inner| inner.downcast_ref()) {
            return Error::clone(error);
        }
        let code = KINDS.iter().find(|(kind, _)| *kind == error.kind());
        Error::with_detail(
            code.map_or(codes::E_FAIL, |(_, code)| *code),
            error.to_string(),
        )
    }
}

impl From<Error> for io::Error {
    /// A Win32 code without detail becomes an OS error on Windows. Any other
    /// error is kept whole inside the I/O error, whose [`ErrorKind`] is the
    /// one for its code.
    fn from(error: Error) -> Self {
        match error.code.to_win32() {
            Some(code) if cfg!(windows) && error.detail.is_none() => {
                io::Error::from_raw_os_error(code as i32)
            }
            _ => io::Error::new(kind_of(error.code), error),
        }
    }
}

/// `Result` with [`Error`] as the default error type.
pub type Result<T, E = Error> = core::result::Result<T, E>;

#[cfg(windows)]
mod sys {
    use super::{FACILITY_NT_BIT, HResult};
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Diagnostics::Debug::{
        FORMAT_MESSAGE_FROM_HMODULE, FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS,
        FormatMessageW,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::w;

    pub(crate) fn message(code: HResult) -> String {
        let mut buffer = [0u16; 2048];
        // The system has the texts of Win32 errors, and ntdll.dll those of
        // `NTSTATUS` codes.
        let code = code.as_u32();
        let (source, module, code) = if code & FACILITY_NT_BIT == 0 {
            (FORMAT_MESSAGE_FROM_SYSTEM, core::ptr::null_mut(), code)
        } else {
            // SAFETY: the name is NUL-terminated.
            let ntdll = unsafe { GetModuleHandleW(w!("ntdll.dll")) };
            (FORMAT_MESSAGE_FROM_HMODULE, ntdll, code & !FACILITY_NT_BIT)
        };
        // SAFETY: the buffer pointer and its length in u16 units describe a
        // valid writable buffer. The module is null or ntdll.dll, which every
        // process has until it ends. No insert arguments are used.
        let len = unsafe {
            FormatMessageW(
                source | FORMAT_MESSAGE_IGNORE_INSERTS,
                module.cast_const(),
                code,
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
        // STATUS_ACCESS_DENIED as if it were of Win32's facility.
        let nt = HResult::from_nt(0xC007_0005_u32 as i32);
        assert_eq!((nt.facility(), nt.to_win32()), (0x1007, None));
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
        // Not a failure, and not a Win32 code either, though windows-sys says so.
        assert_eq!(codes::ERROR_HV_PENDING_PAGE_REQUESTS.as_u32(), 0x0035_0059);
        assert_eq!(
            codes::HCS_E_INVALID_PROCESSOR_TOPOLOGY.as_u32(),
            0x8037_0122
        );
        assert_eq!(codes::WSAECONNREFUSED.to_win32(), Some(10061));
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

    #[cfg(windows)]
    #[test]
    fn ntstatus_codes_have_a_message() {
        // STATUS_ACCESS_DENIED.
        let message = HResult::from_nt(0xC000_0022_u32 as i32).message();
        assert!(!message.is_empty());
        assert_eq!(HResult::from_nt(0xCFFF_FFFF_u32 as i32).message(), "");
    }

    #[test]
    fn a_failure_is_never_a_success() {
        #[cfg(windows)]
        // SAFETY: SetLastError has no preconditions.
        unsafe {
            windows_sys::Win32::Foundation::SetLastError(0);
        }
        assert_eq!(Error::from_last_error(), Error::new(codes::E_FAIL));
        assert_eq!(Error::from_win32(0), Error::new(codes::E_FAIL));
        let error = Error::from(io::Error::from_raw_os_error(0));
        assert_eq!(error.code(), codes::E_FAIL);
    }

    #[test]
    fn errors_survive_a_trip_through_io_error() {
        for (error, kind) in [
            (
                Error::new(codes::ERROR_ACCESS_DENIED),
                ErrorKind::PermissionDenied,
            ),
            (
                Error::with_detail(codes::ERROR_FILE_NOT_FOUND, "layer.vhdx"),
                ErrorKind::NotFound,
            ),
            (Error::new(codes::HCS_E_INVALID_STATE), ErrorKind::Other),
            (
                Error::with_detail(codes::HCS_E_INVALID_JSON, "{}"),
                ErrorKind::Other,
            ),
        ] {
            let io = io::Error::from(error.clone());
            assert_eq!(io.kind(), kind, "{error:?}");
            assert_eq!(Error::from(io), error);
        }
    }

    #[test]
    fn io_errors_get_the_code_for_their_kind() {
        for (kind, code) in KINDS {
            let error = Error::from(io::Error::new(*kind, "boom"));
            assert_ne!(error.code(), codes::E_FAIL, "{kind:?}");
            assert_eq!(error.detail(), Some("boom"));
            assert_eq!(io::Error::from(error).kind(), *kind);

            let error = Error::with_detail(*code, "boom");
            assert_eq!(io::Error::from(error).kind(), *kind);
            // Most are also what the standard library says. It has no kind for
            // the others.
            #[cfg(windows)]
            {
                let os = io::Error::from_raw_os_error(code.to_win32().unwrap() as i32).kind();
                let unknown = format!("{os:?}") == "Uncategorized";
                assert!(os == *kind || unknown, "{kind:?} {code} {os:?}");
            }
        }
        let error = Error::from(io::Error::other("boom"));
        assert_eq!(error.code(), codes::E_FAIL);
        assert_eq!(error.detail(), Some("boom"));
    }

    #[test]
    fn os_errors_are_win32_codes_only_on_windows() {
        // 5 is `ERROR_ACCESS_DENIED`, but "input/output error" on Unix.
        let error = Error::from(io::Error::from_raw_os_error(5));
        if cfg!(windows) {
            assert_eq!(error, Error::new(codes::ERROR_ACCESS_DENIED));
            assert_eq!(io::Error::from(error).raw_os_error(), Some(5));
        } else {
            assert_eq!(error.code(), codes::E_FAIL);
            let io = io::Error::from(Error::new(codes::ERROR_ACCESS_DENIED));
            assert_eq!(io.raw_os_error(), None);
        }
    }

    #[test]
    fn context_comes_before_the_detail() {
        let error = Error::new(codes::E_FAIL).context("first");
        assert_eq!(error.detail(), Some("first"));
        let error = error.context(format_args!("second {}", 2));
        assert_eq!(error, Error::with_detail(codes::E_FAIL, "second 2: first"));
    }

    #[test]
    fn the_detail_is_the_source() {
        use std::error::Error as _;

        assert!(Error::new(codes::E_FAIL).source().is_none());
        let error = Error::with_detail(codes::HCS_E_INVALID_JSON, "{}").context("web");
        let source = error.source().unwrap();
        assert_eq!(source.to_string(), "web: {}");
        assert!(source.source().is_none());
        let io = io::Error::from(error);
        assert_eq!(io.source().unwrap().to_string(), "web: {}");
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
