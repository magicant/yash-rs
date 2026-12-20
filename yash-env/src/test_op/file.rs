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

//! Operators that examine files

use crate::system::{AT_FDCWD, Access, AccessFlag, AccessMode, Fstat, GetUid, Mode, Stat as _};
use std::ffi::CString;

/// Unary operator that examines a file
///
/// All the operators evaluate to false if the file does not exist or its
/// information cannot be obtained for any reason. Symbolic links are followed
/// except for [`Symlink`](Self::Symlink).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FileUnaryOperator {
    /// `-b`: The file is a block special file.
    BlockDevice,
    /// `-c`: The file is a character special file.
    CharacterDevice,
    /// `-d`: The file is a directory.
    Directory,
    /// `-e`: The file exists.
    Exists,
    /// `-f`: The file is a regular file.
    Regular,
    /// `-G`: The file's group ID is the effective group ID of the shell.
    OwnedByEffectiveGroup,
    /// `-g`: The file has the set-group-ID bit.
    SetGroupId,
    /// `-h` or `-L`: The file is a symbolic link.
    Symlink,
    /// `-k`: The file has the sticky bit.
    Sticky,
    /// `-N`: The file has been modified since it was last accessed, that is,
    /// its modification time is newer than its access time.
    ModifiedSinceAccessed,
    /// `-O`: The file's owner is the effective user ID of the shell.
    OwnedByEffectiveUser,
    /// `-p`: The file is a FIFO.
    Fifo,
    /// `-r`: The shell has read permission for the file.
    Readable,
    /// `-S`: The file is a socket.
    Socket,
    /// `-s`: The file is not empty.
    NonEmpty,
    /// `-u`: The file has the set-user-ID bit.
    SetUserId,
    /// `-w`: The shell has write permission for the file.
    Writable,
    /// `-x`: The shell has execute (or search) permission for the file.
    Executable,
}

impl FileUnaryOperator {
    /// Evaluates the operator for the file at the given path.
    ///
    /// Permissions are checked with the effective user and group IDs of the
    /// shell. A path containing a null character never names an existing file,
    /// so the result is false for such a path.
    #[must_use]
    pub fn eval<S>(self, system: &S, path: &str) -> bool
    where
        S: Access + Fstat + GetUid,
    {
        let Ok(path) = CString::new(path) else {
            return false;
        };

        use FileUnaryOperator::*;
        let access_mode = match self {
            Readable => Some(AccessMode::Read),
            Writable => Some(AccessMode::Write),
            Executable => Some(AccessMode::Execute),
            _ => None,
        };
        if let Some(mode) = access_mode {
            let flags = AccessFlag::EffectiveIds.into();
            return system
                .faccessat(AT_FDCWD, &path, mode.into(), flags)
                .is_ok();
        }

        let follow_symlinks = self != Symlink;
        let Ok(stat) = system.fstatat(AT_FDCWD, &path, follow_symlinks) else {
            return false;
        };
        match self {
            BlockDevice => stat.is_block_device(),
            CharacterDevice => stat.is_character_device(),
            Directory => stat.is_directory(),
            Exists => true,
            Regular => stat.is_regular_file(),
            OwnedByEffectiveGroup => stat.gid() == system.getegid(),
            SetGroupId => stat.mode().contains(Mode::SET_GROUP_ID),
            Symlink => stat.is_symlink(),
            Sticky => stat.mode().contains(Mode::STICKY),
            // Both times must come from the same stat to be comparable.
            ModifiedSinceAccessed => stat.mtime() > stat.atime(),
            OwnedByEffectiveUser => stat.uid() == system.geteuid(),
            Fifo => stat.is_fifo(),
            Socket => stat.is_socket(),
            NonEmpty => stat.size() > 0,
            SetUserId => stat.mode().contains(Mode::SET_USER_ID),
            Readable | Writable | Executable => unreachable!(),
        }
    }
}

/// Binary operator that examines two files
///
/// Symbolic links are followed.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FileBinaryOperator {
    /// `-nt`: The left file is newer than the right.
    ///
    /// If both files exist, their modification times are compared. Otherwise,
    /// the result is true if and only if only the left file exists.
    NewerThan,
    /// `-ot`: The left file is older than the right.
    ///
    /// If both files exist, their modification times are compared. Otherwise,
    /// the result is true if and only if only the right file exists.
    OlderThan,
    /// `-ef`: The two paths resolve to the same file.
    SameFile,
}

impl FileBinaryOperator {
    /// Evaluates the operator for the files at the given paths.
    ///
    /// A file whose information cannot be obtained, including one whose path
    /// contains a null character, is treated as non-existent.
    #[must_use]
    pub fn eval<S: Fstat>(self, system: &S, lhs: &str, rhs: &str) -> bool {
        let stat = |path: &str| {
            let path = CString::new(path).ok()?;
            system.fstatat(AT_FDCWD, &path, true).ok()
        };
        let (lhs, rhs) = (stat(lhs), stat(rhs));
        match self {
            Self::NewerThan => match (lhs, rhs) {
                (Some(lhs), Some(rhs)) => lhs.mtime() > rhs.mtime(),
                (lhs, rhs) => lhs.is_some() && rhs.is_none(),
            },
            Self::OlderThan => match (lhs, rhs) {
                (Some(lhs), Some(rhs)) => lhs.mtime() < rhs.mtime(),
                (lhs, rhs) => lhs.is_none() && rhs.is_some(),
            },
            Self::SameFile => match (lhs, rhs) {
                (Some(lhs), Some(rhs)) => lhs.identity() == rhs.identity(),
                _ => false,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::Fd;
    use crate::path::PathBuf;
    use crate::system::r#virtual::{FileBody, Inode, Stat, VirtualSystem};
    use crate::system::{Errno, FileType, Gid, Result, Timespec, Uid};
    use FileUnaryOperator::*;
    use enumset::EnumSet;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn save(system: &VirtualSystem, path: &str, inode: Inode) {
        let mut state = system.state.borrow_mut();
        state
            .file_system
            .save(path, Rc::new(RefCell::new(inode)))
            .unwrap();
    }

    fn file_with_body(body: FileBody) -> Inode {
        Inode {
            body,
            ..Default::default()
        }
    }

    fn file_with_permissions(permissions: Mode) -> Inode {
        Inode {
            permissions,
            ..Default::default()
        }
    }

    #[test]
    fn non_existent_file_is_false_for_every_operator() {
        let system = VirtualSystem::new();
        for operator in [Exists, Regular, Directory, Symlink, Readable, NonEmpty] {
            assert!(!operator.eval(&system, "/no/such/file"), "{operator:?}");
        }
    }

    #[test]
    fn empty_path_is_false() {
        let system = VirtualSystem::new();
        assert!(!Exists.eval(&system, ""));
        assert!(!Directory.eval(&system, ""));
        assert!(!Readable.eval(&system, ""));
    }

    #[test]
    fn path_with_null_character_is_false() {
        let system = VirtualSystem::new();
        assert!(!Exists.eval(&system, "/\0"));
        assert!(!Readable.eval(&system, "/\0"));
    }

    #[test]
    fn exists() {
        let system = VirtualSystem::new();
        save(&system, "/file", Inode::default());
        assert!(Exists.eval(&system, "/file"));
        assert!(Exists.eval(&system, "/"));
    }

    #[test]
    fn file_types() {
        let system = VirtualSystem::new();
        save(&system, "/file", Inode::new("x"));
        let fifo = FileBody::Fifo {
            content: Default::default(),
            readers: 0,
            writers: 0,
            pending_open_wakers: Default::default(),
            pending_read_wakers: Default::default(),
            pending_write_wakers: Default::default(),
        };
        save(&system, "/fifo", file_with_body(fifo));
        save(
            &system,
            "/tty",
            file_with_body(FileBody::Terminal { content: vec![] }),
        );

        assert!(Regular.eval(&system, "/file"));
        assert!(!Regular.eval(&system, "/"));
        assert!(Directory.eval(&system, "/"));
        assert!(!Directory.eval(&system, "/file"));
        assert!(Fifo.eval(&system, "/fifo"));
        assert!(!Fifo.eval(&system, "/file"));
        assert!(CharacterDevice.eval(&system, "/tty"));
        assert!(!CharacterDevice.eval(&system, "/file"));
        assert!(!BlockDevice.eval(&system, "/file"));
        assert!(!Socket.eval(&system, "/file"));
    }

    #[test]
    fn symlink_is_not_followed_only_for_symlink_operator() {
        let system = VirtualSystem::new();
        save(&system, "/file", Inode::new("x"));
        let target = PathBuf::from("/file");
        save(
            &system,
            "/link",
            file_with_body(FileBody::Symlink { target }),
        );

        assert!(Symlink.eval(&system, "/link"));
        assert!(!Symlink.eval(&system, "/file"));
        assert!(Regular.eval(&system, "/link"));
    }

    #[test]
    fn non_empty() {
        let system = VirtualSystem::new();
        save(&system, "/empty", Inode::new(""));
        save(&system, "/full", Inode::new("x"));
        assert!(!NonEmpty.eval(&system, "/empty"));
        assert!(NonEmpty.eval(&system, "/full"));
    }

    #[test]
    fn mode_bits() {
        let system = VirtualSystem::new();
        save(&system, "/none", file_with_permissions(Mode::ALL_9));
        save(&system, "/suid", file_with_permissions(Mode::SET_USER_ID));
        save(&system, "/sgid", file_with_permissions(Mode::SET_GROUP_ID));
        save(&system, "/sticky", file_with_permissions(Mode::STICKY));

        assert!(SetUserId.eval(&system, "/suid"));
        assert!(!SetUserId.eval(&system, "/none"));
        assert!(SetGroupId.eval(&system, "/sgid"));
        assert!(!SetGroupId.eval(&system, "/none"));
        assert!(Sticky.eval(&system, "/sticky"));
        assert!(!Sticky.eval(&system, "/none"));
    }

    #[test]
    fn owned_by_effective_ids() {
        let system = VirtualSystem::new();
        let mut process = system.current_process_mut();
        process.set_uid(Uid(10));
        process.set_euid(Uid(11));
        process.set_gid(Gid(20));
        process.set_egid(Gid(21));
        drop(process);
        let owned = |owner, group| Inode {
            owner,
            group,
            ..Default::default()
        };
        save(&system, "/effective", owned(Uid(11), Gid(21)));
        save(&system, "/real", owned(Uid(10), Gid(20)));

        assert!(OwnedByEffectiveUser.eval(&system, "/effective"));
        assert!(!OwnedByEffectiveUser.eval(&system, "/real"));
        assert!(OwnedByEffectiveGroup.eval(&system, "/effective"));
        assert!(!OwnedByEffectiveGroup.eval(&system, "/real"));
    }

    #[test]
    fn modified_since_accessed() {
        let system = VirtualSystem::new();
        let timed = |atime, mtime| Inode {
            atime,
            mtime,
            ..Default::default()
        };
        let earlier = Timespec::new(100, 0);
        let later = Timespec::new(100, 1);
        save(&system, "/modified", timed(earlier, later));
        save(&system, "/same", timed(earlier, earlier));
        save(&system, "/accessed", timed(later, earlier));

        assert!(ModifiedSinceAccessed.eval(&system, "/modified"));
        assert!(!ModifiedSinceAccessed.eval(&system, "/same"));
        assert!(!ModifiedSinceAccessed.eval(&system, "/accessed"));
    }

    #[test]
    fn access_permissions() {
        let system = VirtualSystem::new();
        save(&system, "/r", file_with_permissions(Mode::USER_READ));
        save(&system, "/w", file_with_permissions(Mode::USER_WRITE));
        save(&system, "/x", file_with_permissions(Mode::USER_EXEC));

        assert!(Readable.eval(&system, "/r"));
        assert!(!Readable.eval(&system, "/w"));
        assert!(Writable.eval(&system, "/w"));
        assert!(!Writable.eval(&system, "/x"));
        assert!(Executable.eval(&system, "/x"));
        assert!(!Executable.eval(&system, "/r"));
    }

    /// Test double that reports the same file type for any path
    struct SingleTypeSystem(FileType);

    impl Fstat for SingleTypeSystem {
        type Stat = Stat;
        fn fstat(&self, _fd: crate::io::Fd) -> Result<Stat> {
            Err(Errno::ENOSYS)
        }
        fn fstatat(&self, _: crate::io::Fd, _: &std::ffi::CStr, _: bool) -> Result<Stat> {
            let mut stat = Inode::default().stat();
            stat.r#type = self.0;
            Ok(stat)
        }
    }

    impl GetUid for SingleTypeSystem {
        fn getuid(&self) -> Uid {
            Uid(1)
        }
        fn geteuid(&self) -> Uid {
            Uid(1)
        }
        fn getgid(&self) -> Gid {
            Gid(1)
        }
        fn getegid(&self) -> Gid {
            Gid(1)
        }
    }

    impl Access for SingleTypeSystem {
        fn faccessat(
            &self,
            _: Fd,
            _: &std::ffi::CStr,
            _: EnumSet<AccessMode>,
            _: EnumSet<AccessFlag>,
        ) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn block_device_and_socket() {
        let block = SingleTypeSystem(FileType::BlockDevice);
        let socket = SingleTypeSystem(FileType::Socket);
        assert!(BlockDevice.eval(&block, "/dev"));
        assert!(!BlockDevice.eval(&socket, "/dev"));
        assert!(Socket.eval(&socket, "/dev"));
        assert!(!Socket.eval(&block, "/dev"));
    }

    fn file_modified_at(mtime: Timespec) -> Inode {
        Inode {
            mtime,
            ..Default::default()
        }
    }

    #[test]
    fn newer_than_and_older_than_compare_modification_times() {
        let system = VirtualSystem::new();
        save(&system, "/old", file_modified_at(Timespec::new(100, 0)));
        save(&system, "/new", file_modified_at(Timespec::new(100, 1)));
        save(&system, "/old2", file_modified_at(Timespec::new(100, 0)));

        use FileBinaryOperator::*;
        assert!(NewerThan.eval(&system, "/new", "/old"));
        assert!(!NewerThan.eval(&system, "/old", "/new"));
        assert!(!NewerThan.eval(&system, "/old", "/old2"));
        assert!(OlderThan.eval(&system, "/old", "/new"));
        assert!(!OlderThan.eval(&system, "/new", "/old"));
        assert!(!OlderThan.eval(&system, "/old", "/old2"));
    }

    #[test]
    fn newer_than_and_older_than_with_missing_files() {
        let system = VirtualSystem::new();
        save(&system, "/file", Inode::default());

        use FileBinaryOperator::*;
        assert!(NewerThan.eval(&system, "/file", "/none"));
        assert!(!NewerThan.eval(&system, "/none", "/file"));
        assert!(!NewerThan.eval(&system, "/none", "/none"));
        assert!(OlderThan.eval(&system, "/none", "/file"));
        assert!(!OlderThan.eval(&system, "/file", "/none"));
        assert!(!OlderThan.eval(&system, "/none", "/none"));
        assert!(NewerThan.eval(&system, "/file", "/\0"));
    }

    #[test]
    fn same_file() {
        let system = VirtualSystem::new();
        save(&system, "/a", Inode::default());
        save(&system, "/b", Inode::default());
        let target = PathBuf::from("/a");
        save(
            &system,
            "/link",
            file_with_body(FileBody::Symlink { target }),
        );

        use FileBinaryOperator::*;
        assert!(SameFile.eval(&system, "/a", "/link"));
        assert!(!SameFile.eval(&system, "/a", "/b"));
        assert!(!SameFile.eval(&system, "/a", "/none"));
        assert!(!SameFile.eval(&system, "/none", "/none"));
    }
}
