// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2025 WATANABE Yuki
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

//! Items about time

use super::Result;
use std::rc::Rc;
use std::time::Instant;

/// Trait for getting the current time
pub trait Clock {
    /// Returns the current time.
    #[must_use]
    fn now(&self) -> Instant;
}

/// Delegates the `Clock` trait to the contained instance of `S`
impl<S: Clock> Clock for Rc<S> {
    #[inline]
    fn now(&self) -> Instant {
        (self as &S).now()
    }
}

/// Point in time, represented as seconds and nanoseconds since the Unix epoch
///
/// This type represents file timestamps returned by [`Stat::atime`] and
/// [`Stat::mtime`]. The value is always normalized so that the nanoseconds part
/// is less than one billion, which makes the derived ordering consistent with
/// the chronological order.
///
/// [`Stat::atime`]: super::Stat::atime
/// [`Stat::mtime`]: super::Stat::mtime
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Timespec {
    // The field order matters for the derived ordering.
    sec: i64,
    nsec: u32,
}

impl Timespec {
    /// Creates a new `Timespec` from seconds and nanoseconds.
    ///
    /// If `nsec` is one billion or more, the excess is carried over to the
    /// seconds part, as in [`Duration::new`](std::time::Duration::new).
    ///
    /// # Panics
    ///
    /// This function panics if the seconds part overflows as a result of the
    /// carry.
    #[must_use]
    pub const fn new(sec: i64, nsec: u32) -> Self {
        const NANOS_PER_SEC: u32 = 1_000_000_000;
        let carry = (nsec / NANOS_PER_SEC) as i64;
        let Some(sec) = sec.checked_add(carry) else {
            panic!("overflow in Timespec::new");
        };
        let nsec = nsec % NANOS_PER_SEC;
        Timespec { sec, nsec }
    }

    /// Returns the seconds part.
    ///
    /// A negative value represents a time before the Unix epoch.
    #[inline]
    #[must_use]
    pub const fn sec(&self) -> i64 {
        self.sec
    }

    /// Returns the nanoseconds part.
    ///
    /// The value is always less than one billion.
    #[inline]
    #[must_use]
    pub const fn nsec(&self) -> u32 {
        self.nsec
    }
}

/// Set of consumed CPU time statistics
///
/// This structure contains four CPU time values, all in seconds.
///
/// This structure is returned by [`Times::times`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CpuTimes {
    /// User CPU time consumed by the current process
    pub self_user: f64,
    /// System CPU time consumed by the current process
    pub self_system: f64,
    /// User CPU time consumed by the children of the current process
    pub children_user: f64,
    /// System CPU time consumed by the children of the current process
    pub children_system: f64,
}

/// Trait for getting consumed CPU time statistics
pub trait Times {
    /// Returns the consumed CPU time statistics.
    ///
    /// This function abstracts the behavior of the
    /// [`times` system call](https://pubs.opengroup.org/onlinepubs/9799919799/functions/times.html).
    fn times(&self) -> Result<CpuTimes>;
}

/// Delegates the `Times` trait to the contained instance of `S`
impl<S: Times> Times for Rc<S> {
    #[inline]
    fn times(&self) -> Result<CpuTimes> {
        (self as &S).times()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timespec_new_keeps_normalized_value() {
        let t = Timespec::new(10, 999_999_999);
        assert_eq!(t.sec(), 10);
        assert_eq!(t.nsec(), 999_999_999);
    }

    #[test]
    fn timespec_new_carries_excess_nanoseconds() {
        let t = Timespec::new(-1, 2_500_000_000);
        assert_eq!(t.sec(), 1);
        assert_eq!(t.nsec(), 500_000_000);
    }

    #[test]
    #[should_panic(expected = "overflow")]
    fn timespec_new_panics_on_overflow() {
        _ = Timespec::new(i64::MAX, 1_000_000_000);
    }

    #[test]
    fn timespec_ordering_is_chronological() {
        assert!(Timespec::new(0, 999_999_999) < Timespec::new(1, 0));
        assert!(Timespec::new(-1, 500_000_000) < Timespec::new(0, 0));
        assert!(Timespec::new(1, 1) > Timespec::new(1, 0));
    }
}
