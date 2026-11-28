//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The i/o a read needs, as one contract over the operating system.

use core::ffi::CStr;

use notko::{Maybe, Outcome};

use crate::BadRead;

/// The i/o reading a manifest needs, over one operating system.
///
/// Implemented by a marker type per target family; nothing on it is `self`. A
/// path is a NUL-terminated string the caller holds, so no call allocates.
pub trait Host {
    /// Reads the whole file at `path` into `into` and answers how many bytes
    /// it holds. The size is known before a byte is read, so a file that does
    /// not fit is refused with [`BadRead::Room`] and nothing is read; a file
    /// that grows past what it said while it is read is refused the same. It
    /// is opened without blocking, and what is no regular file is refused
    /// with [`BadRead::NotAFile`], so a FIFO is never waited on.
    fn read<'p>(path: &'p CStr, into: &mut [u8]) -> Outcome<usize, BadRead<'p>>;

    /// Calls `each` with the name of every entry of the directory at `dir`,
    /// `.` and `..` left out, in the order the directory gives them. A
    /// listing the C library ends with an error is refused, after the entries
    /// it gave, so no entry goes missing in silence.
    fn list<'p>(dir: &'p CStr, each: impl FnMut(&CStr)) -> Outcome<(), BadRead<'p>>;

    /// The canonical form of `path`, every link and every `.` and `..`
    /// resolved, written into `into`. `into` is at least as long as the
    /// longest path the system has, or it is refused with the size it needs.
    fn canonical<'p, 'b>(path: &'p CStr, into: &'b mut [u8]) -> Outcome<&'b CStr, BadRead<'p>>;

    /// The value of the environment variable `name`, where it is set, copied
    /// into `into`, or refused with [`BadRead::Room`] and the length it needs.
    /// Nothing borrows the process's environment past the call. The copy does
    /// not guard the read itself: the C library guards `getenv` against no
    /// `setenv` on another thread, so a program that sets variables from one
    /// thread while another reads a manifest has that race.
    fn var<'n, 'b>(name: &'n CStr, into: &'b mut [u8]) -> Outcome<Maybe<&'b [u8]>, BadRead<'n>>;

    /// Runs `/bin/sh -c <command>` in the directory `dir` and answers its
    /// exit, or `Isnt` where it ended with no exit, by a signal, or
    /// [`BadRead::Shell`] where no shell could be started or waited on.
    #[cfg(feature = "processes")]
    fn shell<'p>(dir: &'p CStr, command: &CStr) -> Outcome<Maybe<core::ffi::c_int>, BadRead<'p>>;
}
