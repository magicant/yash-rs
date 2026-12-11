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

//! Comparison of version numbers

use std::cmp::Ordering;

/// Compares two version numbers.
///
/// This function implements the ordering of the `-veq` and other version
/// number comparison operators. The strings are compared from the beginning,
/// character by character:
///
/// 1. If both strings have a digit at the current position, the sequences of
///    digits starting there are compared as decimal integers of any size.
///    Leading zeros are ignored, so `01` equals `1`.
/// 2. Otherwise, if only one of the strings has a digit, it is greater.
/// 3. Otherwise, if only one of the strings has an ASCII alphanumeric
///    character, it is greater. The end of a string is not alphanumeric, so
///    `1a` is greater than `1`.
/// 4. Otherwise, if the characters differ, the rest of the strings are
///    compared in the order of Unicode code points.
///
/// As a result, `0.1.2-3` equals `00.001.02-3`, and `0.2.1` is less than
/// `0.10.0`.
#[must_use]
pub fn compare_versions(lhs: &str, rhs: &str) -> Ordering {
    // This follows compare_versions in yash 2, except that the collating
    // sequence is the code point order and that digit sequences are compared
    // exactly rather than as uintmax_t. Alphanumerics are limited to ASCII so
    // that the result is the same as yash 2 in the C locale.
    let (mut lhs, mut rhs) = (lhs, rhs);
    loop {
        let l = lhs.chars().next();
        let r = rhs.chars().next();

        let l_digit = l.is_some_and(|c| c.is_ascii_digit());
        let r_digit = r.is_some_and(|c| c.is_ascii_digit());
        match (l_digit, r_digit) {
            (true, true) => {
                let (l_number, l_rest) = split_digits(lhs);
                let (r_number, r_rest) = split_digits(rhs);
                let ordering = compare_digits(l_number, r_number);
                if ordering.is_ne() {
                    return ordering;
                }
                (lhs, rhs) = (l_rest, r_rest);
                continue;
            }
            (true, false) => return Ordering::Greater,
            (false, true) => return Ordering::Less,
            (false, false) => {}
        }

        let l_alnum = l.is_some_and(|c| c.is_ascii_alphanumeric());
        let r_alnum = r.is_some_and(|c| c.is_ascii_alphanumeric());
        match (l_alnum, r_alnum) {
            (true, false) => return Ordering::Greater,
            (false, true) => return Ordering::Less,
            _ => {}
        }

        if l != r {
            return lhs.cmp(rhs);
        }
        let Some(c) = l else {
            return Ordering::Equal;
        };
        lhs = &lhs[c.len_utf8()..];
        rhs = &rhs[c.len_utf8()..];
    }
}

/// Splits the string into the leading digits and the rest.
fn split_digits(s: &str) -> (&str, &str) {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    s.split_at(end)
}

/// Compares two non-empty sequences of decimal digits as integers.
fn compare_digits(lhs: &str, rhs: &str) -> Ordering {
    let lhs = lhs.trim_start_matches('0');
    let rhs = rhs.trim_start_matches('0');
    lhs.len().cmp(&rhs.len()).then_with(|| lhs.cmp(rhs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Ordering::*;

    #[test]
    fn equal_strings() {
        assert_eq!(compare_versions("", ""), Equal);
        assert_eq!(compare_versions("1.2.3", "1.2.3"), Equal);
    }

    #[test]
    fn numbers_are_compared_numerically() {
        assert_eq!(compare_versions("0.2.1", "0.10.0"), Less);
        assert_eq!(compare_versions("10", "9"), Greater);
        assert_eq!(compare_versions("0.1.2-3", "00.001.02-3"), Equal);
    }

    #[test]
    fn numbers_beyond_64_bits_are_compared_exactly() {
        assert_eq!(
            compare_versions("1.18446744073709551616", "1.18446744073709551617"),
            Less
        );
        assert_eq!(
            compare_versions("100000000000000000000000", "99999999999999999999999"),
            Greater
        );
    }

    #[test]
    fn digit_is_greater_than_non_digit() {
        assert_eq!(compare_versions("1.1", "1.a"), Greater);
        assert_eq!(compare_versions("1.", "1.0"), Less);
    }

    #[test]
    fn alphanumeric_is_greater_than_non_alphanumeric() {
        assert_eq!(compare_versions("1a", "1"), Greater);
        assert_eq!(compare_versions("1-", "1a"), Less);
    }

    #[test]
    fn other_characters_are_compared_by_code_point() {
        assert_eq!(compare_versions("1a", "1b"), Less);
        assert_eq!(compare_versions("1b", "1a2"), Greater);
        assert_eq!(compare_versions("1.0", "1"), Greater);
        assert_eq!(compare_versions("1-x", "1.x"), Less);
    }

    #[test]
    fn non_ascii_letters_are_not_alphanumeric() {
        assert_eq!(compare_versions("1é", "1a"), Less);
    }
}
