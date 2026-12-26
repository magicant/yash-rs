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

//! Operators of conditional expressions
//!
//! This module defines the operators of the primary expressions used in the
//! `test` built-in and the `[[ ... ]]` compound command, and functions that
//! evaluate them. A primary expression is a single operation such as `-f file`
//! or `a -eq b`; combining primary expressions with `!`, `-a`, `&&`, etc. is
//! left to the user of this module.
//!
//! [`UnaryOperator`] and [`BinaryOperator`] represent the operators.
//! They implement [`FromStr`] to parse an operator from its spelling. The operators
//! are grouped by the kind of their operands, and each group has its own
//! evaluation function that takes only what it needs:
//!
//! - [`FileUnaryOperator::eval`] and [`FileBinaryOperator::eval`] examine files.
//! - [`StringUnaryOperator::eval`] and [`StringBinaryOperator::eval`] examine
//!   strings.
//! - [`Comparison::eval`] compares integers (or any other ordered values), and
//!   [`compare_versions`] compares version numbers.
//! - [`is_terminal`], [`is_option_enabled`], [`is_variable_set`], and
//!   [`regex_match`] implement the `-t`, `-o`, and `-v` operators and the `=~`
//!   operator, respectively.
//!
//! [`evaluate_unary`] and [`evaluate_binary`] dispatch an operator to the
//! function for its group. Integer comparison is the exception: since the
//! `test` built-in and the `[[ ... ]]` compound command convert integer
//! operands differently, [`BinaryOperator`] separates integer comparison
//! ([`BinaryOperator::Integer`]) from the other binary operators
//! ([`NonIntegerBinaryOperator`]), and the caller converts the operands and calls
//! [`Comparison::eval`] directly.

mod file;
mod version;

pub use self::file::{FileBinaryOperator, FileUnaryOperator};
pub use self::version::compare_versions;
use crate::Env;
use crate::io::Fd;
use crate::option::{OptionSet, canonicalize, parse_long};
use crate::system::regex;
use crate::system::{Access, Fstat, GetUid, Isatty};
use crate::variable::VariableSet;
use std::cmp::Ordering;
use std::ffi::CString;
use std::str::FromStr;
use thiserror::Error;

/// Unary operator that examines a string
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum StringUnaryOperator {
    /// `-n`: The string is not empty.
    NonEmpty,
    /// `-z`: The string is empty.
    Empty,
}

impl StringUnaryOperator {
    /// Evaluates the operator.
    #[must_use]
    pub fn eval(self, operand: &str) -> bool {
        match self {
            Self::NonEmpty => !operand.is_empty(),
            Self::Empty => operand.is_empty(),
        }
    }
}

/// Unary operator
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UnaryOperator {
    /// Operator that examines a file
    File(FileUnaryOperator),
    /// Operator that examines a string
    String(StringUnaryOperator),
    /// `-t`: The operand is a file descriptor associated with a terminal.
    Terminal,
    /// `-o`: The operand names a shell option that is enabled, or the operand
    /// is `?` followed by a valid shell option name.
    Option,
    /// `-v`: The operand names a variable that is set.
    Variable,
}

/// Error returned when parsing a string that is not an operator
#[derive(Clone, Copy, Debug, Eq, Error, Hash, PartialEq)]
#[error("not an operator")]
pub struct NotAnOperator;

impl FromStr for UnaryOperator {
    type Err = NotAnOperator;

    /// Parses a unary operator.
    ///
    /// Note that `-h` and `-L` both result in [`FileUnaryOperator::Symlink`].
    fn from_str(s: &str) -> Result<Self, NotAnOperator> {
        use FileUnaryOperator::*;
        use UnaryOperator::*;
        Ok(match s {
            "-b" => File(BlockDevice),
            "-c" => File(CharacterDevice),
            "-d" => File(Directory),
            "-e" => File(Exists),
            "-f" => File(Regular),
            "-G" => File(OwnedByEffectiveGroup),
            "-g" => File(SetGroupId),
            "-h" | "-L" => File(Symlink),
            "-k" => File(Sticky),
            "-N" => File(ModifiedSinceAccessed),
            "-O" => File(OwnedByEffectiveUser),
            "-p" => File(Fifo),
            "-r" => File(Readable),
            "-S" => File(Socket),
            "-s" => File(NonEmpty),
            "-u" => File(SetUserId),
            "-w" => File(Writable),
            "-x" => File(Executable),
            "-n" => String(StringUnaryOperator::NonEmpty),
            "-z" => String(StringUnaryOperator::Empty),
            "-t" => Terminal,
            "-o" => Option,
            "-v" => Variable,
            _ => return Err(NotAnOperator),
        })
    }
}

impl UnaryOperator {
    /// Returns the spelling of the operator.
    ///
    /// For [`FileUnaryOperator::Symlink`], this returns `"-L"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        use FileUnaryOperator as F;
        use StringUnaryOperator as S;
        use UnaryOperator::*;
        match self {
            File(F::BlockDevice) => "-b",
            File(F::CharacterDevice) => "-c",
            File(F::Directory) => "-d",
            File(F::Exists) => "-e",
            File(F::Regular) => "-f",
            File(F::OwnedByEffectiveGroup) => "-G",
            File(F::SetGroupId) => "-g",
            File(F::Symlink) => "-L",
            File(F::Sticky) => "-k",
            File(F::ModifiedSinceAccessed) => "-N",
            File(F::OwnedByEffectiveUser) => "-O",
            File(F::Fifo) => "-p",
            File(F::Readable) => "-r",
            File(F::Socket) => "-S",
            File(F::NonEmpty) => "-s",
            File(F::SetUserId) => "-u",
            File(F::Writable) => "-w",
            File(F::Executable) => "-x",
            String(S::NonEmpty) => "-n",
            String(S::Empty) => "-z",
            Terminal => "-t",
            Option => "-o",
            Variable => "-v",
        }
    }
}

impl std::fmt::Display for UnaryOperator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Binary operator that compares two strings
///
/// The `=`, `!=`, `===`, and `!==` operators test equality, and the others
/// compare the order of the strings. The order should be the collating sequence
/// of the current locale, but the current implementation compares the strings
/// in the order of Unicode code points. For the same reason, `===` and `!==`
/// currently produce the same results as `=` and `!=`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum StringBinaryOperator {
    /// `=` or `==`: The strings are identical.
    Equal,
    /// `!=`: The strings are not identical.
    NotEqual,
    /// `===`: The strings are equal in the collating sequence.
    CollateEqual,
    /// `!==`: The strings are not equal in the collating sequence.
    CollateNotEqual,
    /// `<`: The left string sorts before the right.
    Less,
    /// `<=`: The left string sorts before the right or they are equal.
    LessEqual,
    /// `>`: The left string sorts after the right.
    Greater,
    /// `>=`: The left string sorts after the right or they are equal.
    GreaterEqual,
}

impl StringBinaryOperator {
    /// Evaluates the operator.
    #[must_use]
    pub fn eval(self, lhs: &str, rhs: &str) -> bool {
        use StringBinaryOperator::*;
        // TODO Use the collating sequence of the current locale
        let ordering = lhs.cmp(rhs);
        match self {
            Equal | CollateEqual => ordering.is_eq(),
            NotEqual | CollateNotEqual => ordering.is_ne(),
            Less => ordering.is_lt(),
            LessEqual => ordering.is_le(),
            Greater => ordering.is_gt(),
            GreaterEqual => ordering.is_ge(),
        }
    }
}

/// Relation tested by integer and version number comparison operators
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Comparison {
    /// The left operand is equal to the right.
    Equal,
    /// The left operand is not equal to the right.
    NotEqual,
    /// The left operand is less than the right.
    Less,
    /// The left operand is less than or equal to the right.
    LessEqual,
    /// The left operand is greater than the right.
    Greater,
    /// The left operand is greater than or equal to the right.
    GreaterEqual,
}

impl Comparison {
    /// Tests whether the ordering of the left operand to the right satisfies the
    /// relation.
    #[must_use]
    pub fn matches(self, ordering: Ordering) -> bool {
        use Comparison::*;
        match self {
            Equal => ordering.is_eq(),
            NotEqual => ordering.is_ne(),
            Less => ordering.is_lt(),
            LessEqual => ordering.is_le(),
            Greater => ordering.is_gt(),
            GreaterEqual => ordering.is_ge(),
        }
    }

    /// Tests whether the operands satisfy the relation.
    ///
    /// This function is generic so that the caller can choose the type of
    /// the operands. If `lhs.partial_cmp(rhs)` returns `None`, only
    /// [`NotEqual`](Self::NotEqual) returns `true`.
    #[must_use]
    pub fn eval<T: PartialOrd + ?Sized>(self, lhs: &T, rhs: &T) -> bool {
        match lhs.partial_cmp(rhs) {
            Some(ordering) => self.matches(ordering),
            None => self == Self::NotEqual,
        }
    }
}

/// Binary operator other than integer comparison
///
/// Integer comparison operators are not included because their operands are
/// converted differently by the `test` built-in and the `[[ ... ]]` compound
/// command. See [`BinaryOperator`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum NonIntegerBinaryOperator {
    /// Operator that examines two files
    File(FileBinaryOperator),
    /// Operator that compares two strings
    String(StringBinaryOperator),
    /// Operator that compares two version numbers (`-veq`, `-vne`, `-vlt`,
    /// `-vle`, `-vgt`, `-vge`)
    Version(Comparison),
    /// `=~`: The left operand matches the extended regular expression of the
    /// right operand.
    Regex,
}

impl FromStr for NonIntegerBinaryOperator {
    type Err = NotAnOperator;

    /// Parses a binary operator.
    ///
    /// Note that `=` and `==` both result in [`StringBinaryOperator::Equal`].
    fn from_str(s: &str) -> Result<Self, NotAnOperator> {
        use Comparison as C;
        use NonIntegerBinaryOperator::*;
        use StringBinaryOperator as S;
        Ok(match s {
            "-nt" => File(FileBinaryOperator::NewerThan),
            "-ot" => File(FileBinaryOperator::OlderThan),
            "-ef" => File(FileBinaryOperator::SameFile),
            "=" | "==" => String(S::Equal),
            "!=" => String(S::NotEqual),
            "===" => String(S::CollateEqual),
            "!==" => String(S::CollateNotEqual),
            "<" => String(S::Less),
            "<=" => String(S::LessEqual),
            ">" => String(S::Greater),
            ">=" => String(S::GreaterEqual),
            "-veq" => Version(C::Equal),
            "-vne" => Version(C::NotEqual),
            "-vlt" => Version(C::Less),
            "-vle" => Version(C::LessEqual),
            "-vgt" => Version(C::Greater),
            "-vge" => Version(C::GreaterEqual),
            "=~" => Regex,
            _ => return Err(NotAnOperator),
        })
    }
}

/// Binary operator, including integer comparison
///
/// This enum is the result of parsing a binary operator. It separates integer
/// comparison from the other binary operators, which [`evaluate_binary`] can
/// evaluate.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BinaryOperator {
    /// Operator that compares two integers (`-eq`, `-ne`, `-lt`, `-le`, `-gt`,
    /// `-ge`)
    Integer(Comparison),
    /// Other binary operator
    Other(NonIntegerBinaryOperator),
}

impl FromStr for BinaryOperator {
    type Err = NotAnOperator;

    /// Parses a binary operator.
    fn from_str(s: &str) -> Result<Self, NotAnOperator> {
        use BinaryOperator::*;
        use Comparison as C;
        Ok(match s {
            "-eq" => Integer(C::Equal),
            "-ne" => Integer(C::NotEqual),
            "-lt" => Integer(C::Less),
            "-le" => Integer(C::LessEqual),
            "-gt" => Integer(C::Greater),
            "-ge" => Integer(C::GreaterEqual),
            _ => Other(s.parse()?),
        })
    }
}

impl NonIntegerBinaryOperator {
    /// Returns the spelling of the operator.
    ///
    /// For [`StringBinaryOperator::Equal`], this returns `"="`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        use Comparison as C;
        use FileBinaryOperator as F;
        use NonIntegerBinaryOperator::*;
        use StringBinaryOperator as S;
        match self {
            File(F::NewerThan) => "-nt",
            File(F::OlderThan) => "-ot",
            File(F::SameFile) => "-ef",
            String(S::Equal) => "=",
            String(S::NotEqual) => "!=",
            String(S::CollateEqual) => "===",
            String(S::CollateNotEqual) => "!==",
            String(S::Less) => "<",
            String(S::LessEqual) => "<=",
            String(S::Greater) => ">",
            String(S::GreaterEqual) => ">=",
            Version(C::Equal) => "-veq",
            Version(C::NotEqual) => "-vne",
            Version(C::Less) => "-vlt",
            Version(C::LessEqual) => "-vle",
            Version(C::Greater) => "-vgt",
            Version(C::GreaterEqual) => "-vge",
            Regex => "=~",
        }
    }
}

impl std::fmt::Display for NonIntegerBinaryOperator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl BinaryOperator {
    /// Returns the spelling of the operator.
    ///
    /// For [`StringBinaryOperator::Equal`], this returns `"="`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        use BinaryOperator::*;
        use Comparison as C;
        match self {
            Integer(C::Equal) => "-eq",
            Integer(C::NotEqual) => "-ne",
            Integer(C::Less) => "-lt",
            Integer(C::LessEqual) => "-le",
            Integer(C::Greater) => "-gt",
            Integer(C::GreaterEqual) => "-ge",
            Other(op) => op.as_str(),
        }
    }
}

impl std::fmt::Display for BinaryOperator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Implements the `-t` operator.
///
/// Returns whether the file descriptor is associated with a terminal.
#[must_use]
pub fn is_terminal<S: Isatty>(system: &S, fd: Fd) -> bool {
    system.isatty(fd)
}

/// Implements the `-o` operator.
///
/// If the operand starts with `?`, this function returns whether the rest of
/// the operand is a valid shell option name. Otherwise, it returns whether the
/// operand names a shell option that is enabled. In both cases, the option name
/// is interpreted as in the `set` built-in: it is [canonicalized](canonicalize)
/// and [parsed](parse_long), so an unambiguous abbreviation and the `no` prefix
/// are accepted. An invalid or ambiguous option name makes the result false.
#[must_use]
pub fn is_option_enabled(options: &OptionSet, operand: &str) -> bool {
    if let Some(name) = operand.strip_prefix('?') {
        return parse_long(&canonicalize(name)).is_ok();
    }
    match parse_long(&canonicalize(operand)) {
        Ok((option, state)) => options.get(option) == state,
        Err(_) => false,
    }
}

/// Error returned by [`is_variable_set`] for a name with an array subscript
#[derive(Clone, Copy, Debug, Eq, Error, Hash, PartialEq)]
#[error("array subscripts are not supported")]
pub struct SubscriptNotSupported;

/// Implements the `-v` operator.
///
/// Returns whether the variable set contains a variable with the given name
/// and the variable has a value. A variable declared without a value is not
/// considered set, while an empty array is. This function does not interpret
/// the name as a positional or special parameter.
///
/// A name that ends with an array subscript, such as `a[1]`, is rejected with
/// an error, since referencing individual array elements is not supported yet.
pub fn is_variable_set(variables: &VariableSet, name: &str) -> Result<bool, SubscriptNotSupported> {
    // Rejecting subscripts now allows supporting them later without changing
    // the result for any name that is accepted now.
    if name.contains('[') && name.ends_with(']') {
        return Err(SubscriptNotSupported);
    }
    Ok(variables.get(name).is_some_and(|v| v.value.is_some()))
}

/// Error that may occur in [`regex_match`]
#[derive(Clone, Debug, Eq, Error, Hash, PartialEq)]
pub enum RegexOperatorError {
    /// An operand contains a null character, which the regular expression
    /// library cannot handle.
    #[error("an operand of `=~` contains a null character")]
    NullCharacter,
    /// The regular expression library reported an error.
    #[error(transparent)]
    Failed(#[from] regex::Error),
    /// The system does not support regular expressions.
    #[error("regular expressions are not supported on this system")]
    Unsupported,
}

impl From<regex::MatchError> for RegexOperatorError {
    fn from(error: regex::MatchError) -> Self {
        match error {
            regex::MatchError::Failed(error) => Self::Failed(error),
            regex::MatchError::Unsupported => Self::Unsupported,
        }
    }
}

/// Implements the `=~` operator.
///
/// Returns whether the string matches the regular expression, which is
/// interpreted as a POSIX extended regular expression. The match is not
/// anchored.
pub fn regex_match<S: regex::Match>(
    system: &S,
    string: &str,
    regex: &str,
) -> Result<bool, RegexOperatorError> {
    let string = CString::new(string).map_err(|_| RegexOperatorError::NullCharacter)?;
    let regex = CString::new(regex).map_err(|_| RegexOperatorError::NullCharacter)?;
    Ok(system.regex_match(&regex, &string)?)
}

/// Error that may occur in [`evaluate_unary`] and [`evaluate_binary`]
#[derive(Clone, Debug, Eq, Error, Hash, PartialEq)]
pub enum Error {
    /// Error in the `-v` operator
    #[error(transparent)]
    Variable(#[from] SubscriptNotSupported),
    /// Error in the `=~` operator
    #[error(transparent)]
    Regex(#[from] RegexOperatorError),
}

/// Evaluates a unary operator.
///
/// This function dispatches the operator to the evaluation function for its
/// kind. For the `-t` operator, the operand is parsed as a decimal integer; if
/// it is not a valid file descriptor number, the result is false.
pub fn evaluate_unary<S>(
    env: &Env<S>,
    operator: UnaryOperator,
    operand: &str,
) -> Result<bool, Error>
where
    S: Access + Fstat + GetUid + Isatty,
{
    Ok(match operator {
        UnaryOperator::File(operator) => operator.eval(&env.system, operand),
        UnaryOperator::String(operator) => operator.eval(operand),
        UnaryOperator::Terminal => operand
            .parse()
            .is_ok_and(|fd| is_terminal(&env.system, Fd(fd))),
        UnaryOperator::Option => is_option_enabled(&env.options, operand),
        UnaryOperator::Variable => is_variable_set(&env.variables, operand)?,
    })
}

/// Evaluates a binary operator.
///
/// This function dispatches the operator to the evaluation function for its
/// kind.
pub fn evaluate_binary<S>(
    env: &Env<S>,
    lhs: &str,
    operator: NonIntegerBinaryOperator,
    rhs: &str,
) -> Result<bool, Error>
where
    S: Fstat + regex::Match,
{
    Ok(match operator {
        NonIntegerBinaryOperator::File(operator) => operator.eval(&env.system, lhs, rhs),
        NonIntegerBinaryOperator::String(operator) => operator.eval(lhs, rhs),
        NonIntegerBinaryOperator::Version(comparison) => {
            comparison.matches(compare_versions(lhs, rhs))
        }
        NonIntegerBinaryOperator::Regex => regex_match(&env.system, lhs, rhs)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::option::Option::{Clobber, ErrExit, Interactive};
    use crate::option::State::{Off, On};
    use crate::system::r#virtual::{FileBody, RegexMatcher, VirtualSystem};
    use crate::variable::{Scope, Value};
    use std::ffi::CStr;
    use std::rc::Rc;

    #[test]
    fn unary_operator_from_str() {
        assert_eq!(
            "-f".parse(),
            Ok(UnaryOperator::File(FileUnaryOperator::Regular))
        );
        assert_eq!(
            "-h".parse(),
            Ok(UnaryOperator::File(FileUnaryOperator::Symlink))
        );
        assert_eq!(
            "-L".parse(),
            Ok(UnaryOperator::File(FileUnaryOperator::Symlink))
        );
        assert_eq!(
            "-z".parse(),
            Ok(UnaryOperator::String(StringUnaryOperator::Empty))
        );
        assert_eq!("-t".parse(), Ok(UnaryOperator::Terminal));
        assert_eq!("-o".parse(), Ok(UnaryOperator::Option));
        assert_eq!("-v".parse(), Ok(UnaryOperator::Variable));
    }

    #[test]
    fn unary_operator_from_str_rejects_non_operators() {
        assert_eq!("-a".parse::<UnaryOperator>(), Err(NotAnOperator));
        assert_eq!("f".parse::<UnaryOperator>(), Err(NotAnOperator));
        assert_eq!("-ff".parse::<UnaryOperator>(), Err(NotAnOperator));
        assert_eq!("".parse::<UnaryOperator>(), Err(NotAnOperator));
    }

    #[test]
    fn string_unary_operator_eval() {
        assert!(StringUnaryOperator::NonEmpty.eval("x"));
        assert!(!StringUnaryOperator::NonEmpty.eval(""));
        assert!(StringUnaryOperator::Empty.eval(""));
        assert!(!StringUnaryOperator::Empty.eval("x"));
    }

    #[test]
    fn binary_operator_from_str() {
        assert_eq!(
            "-nt".parse(),
            Ok(NonIntegerBinaryOperator::File(
                FileBinaryOperator::NewerThan
            ))
        );
        assert_eq!(
            "=".parse(),
            Ok(NonIntegerBinaryOperator::String(
                StringBinaryOperator::Equal
            ))
        );
        assert_eq!(
            "==".parse(),
            Ok(NonIntegerBinaryOperator::String(
                StringBinaryOperator::Equal
            ))
        );
        assert_eq!(
            "!==".parse(),
            Ok(NonIntegerBinaryOperator::String(
                StringBinaryOperator::CollateNotEqual
            ))
        );
        assert_eq!(
            "-vgt".parse(),
            Ok(NonIntegerBinaryOperator::Version(Comparison::Greater))
        );
        assert_eq!("=~".parse(), Ok(NonIntegerBinaryOperator::Regex));
    }

    #[test]
    fn binary_operator_from_str_rejects_non_operators() {
        assert_eq!("-a".parse::<NonIntegerBinaryOperator>(), Err(NotAnOperator));
        assert_eq!("-o".parse::<NonIntegerBinaryOperator>(), Err(NotAnOperator));
        assert_eq!("-f".parse::<NonIntegerBinaryOperator>(), Err(NotAnOperator));
        assert_eq!(
            "====".parse::<NonIntegerBinaryOperator>(),
            Err(NotAnOperator)
        );
        assert_eq!(
            "-eq".parse::<NonIntegerBinaryOperator>(),
            Err(NotAnOperator)
        );
    }

    #[test]
    fn parsed_binary_operator_from_str() {
        assert_eq!(
            "-le".parse(),
            Ok(BinaryOperator::Integer(Comparison::LessEqual))
        );
        assert_eq!(
            "-ge".parse(),
            Ok(BinaryOperator::Integer(Comparison::GreaterEqual))
        );
        assert_eq!(
            "=".parse(),
            Ok(BinaryOperator::Other(NonIntegerBinaryOperator::String(
                StringBinaryOperator::Equal
            )))
        );
        assert_eq!(
            "-vle".parse(),
            Ok(BinaryOperator::Other(NonIntegerBinaryOperator::Version(
                Comparison::LessEqual
            )))
        );
        assert_eq!("-a".parse::<BinaryOperator>(), Err(NotAnOperator));
    }

    #[test]
    fn string_binary_operator_eval_equality() {
        use StringBinaryOperator::*;
        assert!(Equal.eval("a", "a"));
        assert!(!Equal.eval("a", "b"));
        assert!(NotEqual.eval("a", "b"));
        assert!(!NotEqual.eval("a", "a"));
        assert!(CollateEqual.eval("a", "a"));
        assert!(CollateNotEqual.eval("a", "b"));
    }

    #[test]
    fn string_binary_operator_eval_order() {
        use StringBinaryOperator::*;
        assert!(Less.eval("a", "b"));
        assert!(!Less.eval("b", "b"));
        assert!(LessEqual.eval("b", "b"));
        assert!(Greater.eval("ab", "a"));
        assert!(!Greater.eval("a", "a"));
        assert!(GreaterEqual.eval("a", "a"));
        assert!(Less.eval("Z", "a"));
        assert!(Less.eval("z", "あ"));
    }

    #[test]
    fn comparison_eval() {
        use Comparison::*;
        assert!(Equal.eval(&1, &1));
        assert!(NotEqual.eval(&1, &2));
        assert!(Less.eval(&-1, &0));
        assert!(!Less.eval(&0, &0));
        assert!(LessEqual.eval(&0, &0));
        assert!(Greater.eval(&10, &9));
        assert!(!Greater.eval(&9, &9));
        assert!(GreaterEqual.eval(&9, &9));
    }

    #[test]
    fn comparison_eval_unordered() {
        use Comparison::*;
        assert!(!Equal.eval(&f64::NAN, &f64::NAN));
        assert!(NotEqual.eval(&f64::NAN, &f64::NAN));
        assert!(!Less.eval(&f64::NAN, &1.0));
        assert!(!LessEqual.eval(&f64::NAN, &1.0));
        assert!(!Greater.eval(&f64::NAN, &1.0));
        assert!(!GreaterEqual.eval(&f64::NAN, &1.0));
    }

    #[test]
    fn is_option_enabled_with_option_name() {
        let mut options = OptionSet::default();
        options.set(ErrExit, On);
        options.set(Clobber, Off);
        assert!(is_option_enabled(&options, "errexit"));
        assert!(!is_option_enabled(&options, "clobber"));
        assert!(!is_option_enabled(&options, "interactive"));
    }

    #[test]
    fn is_option_enabled_canonicalizes_and_parses_name() {
        let mut options = OptionSet::default();
        options.set(ErrExit, On);
        options.set(Clobber, Off);
        options.set(Interactive, Off);
        assert!(is_option_enabled(&options, "Err-Exit"));
        assert!(is_option_enabled(&options, "errex"));
        assert!(is_option_enabled(&options, "noclobber"));
        assert!(is_option_enabled(&options, "nointeractive"));
    }

    #[test]
    fn is_option_enabled_with_invalid_option_name() {
        let options = OptionSet::default();
        assert!(!is_option_enabled(&options, "no_such_option"));
        assert!(!is_option_enabled(&options, ""));
        // ambiguous abbreviation
        assert!(!is_option_enabled(&options, "e"));
    }

    #[test]
    fn is_option_enabled_with_question_mark() {
        let options = OptionSet::default();
        assert!(is_option_enabled(&options, "?errexit"));
        assert!(is_option_enabled(&options, "?no-clobber"));
        assert!(!is_option_enabled(&options, "?no_such_option"));
        assert!(!is_option_enabled(&options, "?e"));
        assert!(!is_option_enabled(&options, "?"));
    }

    #[test]
    fn is_variable_set_with_scalar() {
        let mut variables = VariableSet::new();
        let mut var = variables.get_or_new("x", Scope::Global);
        var.assign("", None).unwrap();
        assert_eq!(is_variable_set(&variables, "x"), Ok(true));
        assert_eq!(is_variable_set(&variables, "y"), Ok(false));
    }

    #[test]
    fn is_variable_set_with_variable_without_value() {
        let mut variables = VariableSet::new();
        variables.get_or_new("x", Scope::Global);
        assert_eq!(is_variable_set(&variables, "x"), Ok(false));
    }

    #[test]
    fn is_variable_set_with_empty_array() {
        let mut variables = VariableSet::new();
        let mut var = variables.get_or_new("a", Scope::Global);
        var.assign(Value::Array(vec![]), None).unwrap();
        assert_eq!(is_variable_set(&variables, "a"), Ok(true));
    }

    #[test]
    fn is_variable_set_does_not_interpret_special_names() {
        let variables = VariableSet::new();
        assert_eq!(is_variable_set(&variables, "1"), Ok(false));
        assert_eq!(is_variable_set(&variables, "#"), Ok(false));
        assert_eq!(is_variable_set(&variables, "1abc"), Ok(false));
        assert_eq!(is_variable_set(&variables, "a["), Ok(false));
    }

    #[test]
    fn is_variable_set_rejects_subscript() {
        let variables = VariableSet::new();
        assert_eq!(
            is_variable_set(&variables, "a[0]"),
            Err(SubscriptNotSupported)
        );
        assert_eq!(
            is_variable_set(&variables, "a[@]"),
            Err(SubscriptNotSupported)
        );
    }

    #[derive(Debug)]
    struct EqualityMatcher;

    impl RegexMatcher for EqualityMatcher {
        fn regex_match(&self, regex: &CStr, string: &CStr) -> Result<bool, regex::MatchError> {
            if regex.is_empty() {
                Err(regex::Error {
                    message: "empty regex".to_string(),
                }
                .into())
            } else {
                Ok(regex == string)
            }
        }
    }

    fn system_with_equality_matcher() -> VirtualSystem {
        let system = VirtualSystem::new();
        system.state.borrow_mut().regex_matcher = Some(Rc::new(EqualityMatcher));
        system
    }

    #[test]
    fn regex_match_passes_operands_to_system() {
        let system = system_with_equality_matcher();
        assert_eq!(regex_match(&system, "abc", "abc"), Ok(true));
        assert_eq!(regex_match(&system, "abc", "abd"), Ok(false));
    }

    #[test]
    fn regex_match_returns_error_from_system() {
        let system = system_with_equality_matcher();
        let error = regex::Error {
            message: "empty regex".to_string(),
        };
        assert_eq!(
            regex_match(&system, "abc", ""),
            Err(RegexOperatorError::Failed(error))
        );

        let system = VirtualSystem::new();
        assert_eq!(
            regex_match(&system, "abc", "abc"),
            Err(RegexOperatorError::Unsupported)
        );
    }

    #[test]
    fn regex_match_rejects_null_character() {
        let system = system_with_equality_matcher();
        assert_eq!(
            regex_match(&system, "a\0b", "a"),
            Err(RegexOperatorError::NullCharacter)
        );
        assert_eq!(
            regex_match(&system, "a", "a\0"),
            Err(RegexOperatorError::NullCharacter)
        );
    }

    #[test]
    fn evaluate_unary_dispatches_operators() {
        let mut env = Env::with_system(VirtualSystem::new());
        env.options.set(ErrExit, On);
        env.get_or_create_variable("x", Scope::Global)
            .assign("1", None)
            .unwrap();

        let file = UnaryOperator::File(FileUnaryOperator::Directory);
        assert_eq!(evaluate_unary(&env, file, "/tmp"), Ok(true));
        let string = UnaryOperator::String(StringUnaryOperator::NonEmpty);
        assert_eq!(evaluate_unary(&env, string, ""), Ok(false));
        let option = UnaryOperator::Option;
        assert_eq!(evaluate_unary(&env, option, "errexit"), Ok(true));
        let variable = UnaryOperator::Variable;
        assert_eq!(evaluate_unary(&env, variable, "x"), Ok(true));
        assert_eq!(
            evaluate_unary(&env, variable, "x[1]"),
            Err(Error::Variable(SubscriptNotSupported))
        );
    }

    #[test]
    fn evaluate_unary_terminal_parses_file_descriptor() {
        let system = VirtualSystem::new();
        // Make the standard input a terminal.
        let stdin = system.state.borrow().file_system.get("/dev/stdin").unwrap();
        stdin.borrow_mut().body = FileBody::Terminal { content: vec![] };
        let env = Env::with_system(system);
        assert_eq!(evaluate_unary(&env, UnaryOperator::Terminal, "0"), Ok(true));
        assert_eq!(
            evaluate_unary(&env, UnaryOperator::Terminal, "1"),
            Ok(false)
        );
        assert_eq!(
            evaluate_unary(&env, UnaryOperator::Terminal, "x"),
            Ok(false)
        );
        assert_eq!(
            evaluate_unary(&env, UnaryOperator::Terminal, "99999999999"),
            Ok(false)
        );
    }

    #[test]
    fn evaluate_binary_dispatches_operators() {
        let env = Env::with_system(system_with_equality_matcher());

        let file = NonIntegerBinaryOperator::File(FileBinaryOperator::SameFile);
        assert_eq!(evaluate_binary(&env, "/tmp", file, "/tmp/."), Ok(true));
        let string = NonIntegerBinaryOperator::String(StringBinaryOperator::Less);
        assert_eq!(evaluate_binary(&env, "a", string, "b"), Ok(true));
        let version = NonIntegerBinaryOperator::Version(Comparison::Less);
        assert_eq!(evaluate_binary(&env, "0.2.1", version, "0.10.0"), Ok(true));
        let regex = NonIntegerBinaryOperator::Regex;
        assert_eq!(evaluate_binary(&env, "a", regex, "a"), Ok(true));
        assert_eq!(
            evaluate_binary(&env, "a", regex, "a\0"),
            Err(Error::Regex(RegexOperatorError::NullCharacter))
        );
    }
}
