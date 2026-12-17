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

//! Items about regular expressions
//!
//! The [`Match`] trait declares the `regex_match` method for matching strings
//! against regular expressions.

use std::ffi::CStr;
use std::rc::Rc;
use thiserror::Error;

/// Error reported by the regular expression library
///
/// This error typically occurs when the regular expression is invalid. The
/// message is the one returned by the [`regerror`
/// function](https://pubs.opengroup.org/onlinepubs/9799919799/functions/regerror.html)
/// of the underlying system.
#[derive(Clone, Debug, Eq, Error, Hash, PartialEq)]
#[error("{message}")]
pub struct Error {
    /// Error message describing the error
    pub message: String,
}

/// Error that may occur in [`Match::regex_match`]
#[derive(Clone, Debug, Eq, Error, Hash, PartialEq)]
pub enum MatchError {
    /// The regular expression library reported an error.
    #[error(transparent)]
    Failed(#[from] Error),

    /// The system does not support regular expressions.
    #[error("regular expressions are not supported on this system")]
    Unsupported,
}

/// Trait for matching strings against regular expressions
pub trait Match {
    /// Tests whether the string matches the regular expression.
    ///
    /// The regular expression is interpreted as a POSIX extended regular
    /// expression. As in the [`regexec`
    /// function](https://pubs.opengroup.org/onlinepubs/9799919799/functions/regexec.html),
    /// the match is not anchored: the method returns `Ok(true)` if any part of
    /// the string matches the regular expression.
    fn regex_match(&self, regex: &CStr, string: &CStr) -> Result<bool, MatchError>;
}

/// Delegates the `Match` trait to the contained instance of `S`
impl<S: Match> Match for Rc<S> {
    #[inline]
    fn regex_match(&self, regex: &CStr, string: &CStr) -> Result<bool, MatchError> {
        (self as &S).regex_match(regex, string)
    }
}
