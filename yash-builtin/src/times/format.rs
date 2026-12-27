// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2024 WATANABE Yuki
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

//! Formatting the result of the times built-in

use std::time::Duration;
use yash_env::system::CpuTimes;

/// Formats a single time.
fn format_one_time<W>(duration: Duration, result: &mut W) -> std::fmt::Result
where
    W: std::fmt::Write,
{
    // Round to the nearest microsecond so that e.g. 59.9999999s formats as
    // "1m0.000000s" rather than "0m60.000000s".
    let rounded = duration.saturating_add(Duration::from_nanos(500));
    let total_secs = rounded.as_secs();
    let minutes = total_secs / 60;
    let secs = total_secs % 60;
    let micros = rounded.subsec_micros();
    write!(result, "{minutes}m{secs}.{micros:06}s")
}

/// Formats the result of the times built-in.
///
/// This function takes a `CpuTimes` structure and returns a string that is to be
/// printed to the standard output. See the
/// [parent module documentation](crate::times) for the format.
pub fn format(times: &CpuTimes) -> String {
    let mut result = String::with_capacity(64);

    // The Write impl for String never returns an error, so unwrap is safe here.
    format_one_time(times.self_user, &mut result).unwrap();
    result.push(' ');
    format_one_time(times.self_system, &mut result).unwrap();
    result.push('\n');
    format_one_time(times.children_user, &mut result).unwrap();
    result.push(' ');
    format_one_time(times.children_system, &mut result).unwrap();
    result.push('\n');

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_one_time_zero() {
        let mut result = String::new();
        format_one_time(Duration::ZERO, &mut result).unwrap();
        assert_eq!(result, "0m0.000000s");
    }

    #[test]
    fn format_one_time_less_than_one_second() {
        let mut result = String::new();
        format_one_time(Duration::from_millis(500), &mut result).unwrap();
        assert_eq!(result, "0m0.500000s");
    }

    #[test]
    fn format_one_time_one_second() {
        let mut result = String::new();
        format_one_time(Duration::from_secs(1), &mut result).unwrap();
        assert_eq!(result, "0m1.000000s");
    }

    #[test]
    fn format_one_time_more_than_one_second() {
        let mut result = String::new();
        format_one_time(Duration::from_millis(12_250), &mut result).unwrap();
        assert_eq!(result, "0m12.250000s");
    }

    #[test]
    fn format_one_time_more_than_one_minute() {
        let mut result = String::new();
        format_one_time(Duration::from_millis(1_234_500), &mut result).unwrap();
        assert_eq!(result, "20m34.500000s");
    }

    #[test]
    fn format_one_time_almost_one_minute() {
        let mut result = String::new();
        format_one_time(Duration::new(59, 999_999_499), &mut result).unwrap();
        assert_eq!(result, "0m59.999999s");

        let mut result = String::new();
        format_one_time(Duration::new(59, 999_999_500), &mut result).unwrap();
        assert_eq!(result, "1m0.000000s");
    }

    #[test]
    fn format_times() {
        let times = CpuTimes {
            self_user: Duration::from_millis(12_500),
            self_system: Duration::from_millis(65_250),
            children_user: Duration::from_millis(24_750),
            children_system: Duration::from_secs(600),
        };
        let result = format(&times);
        assert_eq!(
            result,
            "0m12.500000s 1m5.250000s\n0m24.750000s 10m0.000000s\n"
        );
    }
}
