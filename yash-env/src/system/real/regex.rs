// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2026 WATANABE Yuki
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Implementation of [`regex::Match`](Match) for [`RealSystem`]

use super::super::regex::{Match, MatchError};
use super::RealSystem;
use std::ffi::CStr;

// The libc crate declares `regcomp` and its friends only on these platforms.
#[cfg(all(
    not(target_env = "newlib"),
    any(
        target_os = "aix",
        target_os = "android",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "haiku",
        target_os = "l4re",
        target_os = "linux",
        target_os = "netbsd",
        target_os = "nto",
        target_os = "openbsd",
        target_vendor = "apple",
    )
))]
mod imp {
    use super::super::super::regex::{Error, MatchError};
    use std::ffi::{CStr, c_int};
    use std::mem::MaybeUninit;
    use std::ptr::null_mut;

    #[cfg(not(target_os = "haiku"))]
    use libc::{REG_EXTENDED, REG_NOMATCH, REG_NOSUB};

    // The libc crate does not define these constants for Haiku. The values are
    // taken from Haiku's <regex.h>.
    #[cfg(target_os = "haiku")]
    const REG_EXTENDED: c_int = 1;
    #[cfg(target_os = "haiku")]
    const REG_NOSUB: c_int = 1 << 3;
    #[cfg(target_os = "haiku")]
    const REG_NOMATCH: c_int = 1;

    /// Compiled regular expression that is freed on drop
    ///
    /// The `regex_t` is kept in `MaybeUninit` because `regcomp` may leave some
    /// of its fields uninitialized.
    struct Regex(MaybeUninit<libc::regex_t>);

    impl Drop for Regex {
        fn drop(&mut self) {
            unsafe { libc::regfree(self.0.as_mut_ptr()) }
        }
    }

    /// Returns the error message for the error code.
    ///
    /// `regex` must be the argument that was passed to the `regcomp` or
    /// `regexec` call that returned `code`.
    fn error_message(code: c_int, regex: *const libc::regex_t) -> String {
        let size = unsafe { libc::regerror(code, regex, null_mut(), 0) };
        let mut buffer = vec![0u8; size];
        unsafe { libc::regerror(code, regex, buffer.as_mut_ptr().cast(), size) };
        let message = CStr::from_bytes_until_nul(&buffer).unwrap_or_default();
        message.to_string_lossy().into_owned()
    }

    pub fn regex_match(regex: &CStr, string: &CStr) -> Result<bool, MatchError> {
        let mut raw = MaybeUninit::<libc::regex_t>::uninit();
        let flags = REG_EXTENDED | REG_NOSUB;
        let code = unsafe { libc::regcomp(raw.as_mut_ptr(), regex.as_ptr(), flags) };
        if code != 0 {
            let message = error_message(code, raw.as_ptr());
            return Err(Error { message }.into());
        }
        let regex = Regex(raw);

        let code = unsafe { libc::regexec(regex.0.as_ptr(), string.as_ptr(), 0, null_mut(), 0) };
        match code {
            0 => Ok(true),
            REG_NOMATCH => Ok(false),
            _ => Err(Error {
                message: error_message(code, regex.0.as_ptr()),
            }
            .into()),
        }
    }
}

#[cfg(not(all(
    not(target_env = "newlib"),
    any(
        target_os = "aix",
        target_os = "android",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "haiku",
        target_os = "l4re",
        target_os = "linux",
        target_os = "netbsd",
        target_os = "nto",
        target_os = "openbsd",
        target_vendor = "apple",
    )
)))]
mod imp {
    use super::super::super::regex::MatchError;
    use std::ffi::CStr;

    pub fn regex_match(_regex: &CStr, _string: &CStr) -> Result<bool, MatchError> {
        Err(MatchError::Unsupported)
    }
}

/// Matches the string against the regular expression by using the
/// [`regcomp`](https://pubs.opengroup.org/onlinepubs/9799919799/functions/regcomp.html)
/// and `regexec` functions of the C library.
///
/// On platforms where the `libc` crate does not provide these functions, this
/// implementation always returns `Err(MatchError::Unsupported)`.
impl Match for RealSystem {
    fn regex_match(&self, regex: &CStr, string: &CStr) -> Result<bool, MatchError> {
        imp::regex_match(regex, string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::regex::Error;

    #[cfg(target_os = "linux")]
    #[test]
    fn matching_string() {
        let system = unsafe { RealSystem::new() };
        assert_eq!(system.regex_match(c"b+[[:digit:]]$", c"abb1"), Ok(true));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn non_matching_string() {
        let system = unsafe { RealSystem::new() };
        assert_eq!(system.regex_match(c"^b", c"abc"), Ok(false));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn invalid_regex() {
        let system = unsafe { RealSystem::new() };
        let result = system.regex_match(c"a(", c"a(");
        assert_matches::assert_matches!(result, Err(MatchError::Failed(Error { message })) => {
            assert!(!message.is_empty());
        });
    }
}
