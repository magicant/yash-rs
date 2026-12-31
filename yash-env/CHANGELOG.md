# Changelog

All notable changes to `yash-env` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the major version is `0`, Cargo's [SemVer compatibility
guidelines](https://doc.rust-lang.org/cargo/reference/semver.html#change-categories)
apply: in a `0.y.z` version, a breaking change bumps the minor version `y`, and
a backward-compatible change bumps the patch version `z`.

Terminology: A _public dependency_ is one that’s exposed through this crate’s
public API (e.g., re-exported types).
A _private dependency_ is used internally and not visible to downstream users.

## [0.19.0] - Unreleased

### Added

- `ReadEvent` and `Env::read_or_wait_for_signals`, which read from a file
  descriptor or return caught signals without losing either.
- `Env::report_job_status_changes`, which formats and prints status changes of
  jobs to standard error and clears their `state_changed` flags.
- `Env::notifies_job_status`, which tests whether the shell should
  immediately report job status changes (`Interactive`, `Monitor`, and `Notify`
  all enabled, outside a subshell).
- `Env::read_with_notify`, which reads from a file descriptor while immediately
  reporting status changes of owned jobs when `Env::notifies_job_status` is
  true.
- `Env::wait_for_subshell_to_halt_with_notify`, which waits for a subshell to
  terminate or suspend while immediately reporting status changes of other owned
  jobs when `Env::notifies_job_status` is true.
- `input::InteractiveFdReader`, an `Input` implementation for interactive shells
  that reads from a file descriptor, immediately reports job status changes
  (and re-prints the prompt via `prompt::GetPrompt`) while waiting for input
  when `Env::notifies_job_status` is true, and returns `ErrorKind::Interrupted`
  on a default-action `SIGINT`.

### Changed

- `subshell::Config::start_and_wait`, `subshell::Subshell::start_and_wait`, and
  `semantics::command::run_external_utility_in_subshell` now require
  `S: WriteAll` and report status changes of other owned jobs while waiting when
  `Env::notifies_job_status` is true.
- `input::Input::next_line` may now be called again after it has returned an
  error of kind `ErrorKind::Interrupted`, which means that the current line has
  been canceled.

## [0.18.0] - 2026-12-27

### Added

- `system::Timespec` represents a point in time as seconds and nanoseconds since
  the Unix epoch. Its value is always normalized, so comparing two values gives
  the chronological order.
- `system::Stat::atime` and `system::Stat::mtime` return the time of last access
  and the time of last data modification of a file.
- `system::r#virtual::Inode` now has the `owner`, `group`, `atime`, and `mtime`
  fields, which `Inode::stat` reports in the returned `Stat`. Tests can set the
  owner and timestamps of a virtual file through them.
- `system::r#virtual::Stat` now has the `atime` and `mtime` fields.
- `system::Access` declares the `faccessat` method, which checks file access
  permissions. `system::AccessMode` and `system::AccessFlag` are its arguments.
- The `system::regex` module. Its `Match` trait matches a string against a
  POSIX extended regular expression, and `MatchError` and `Error` describe its
  errors. `RealSystem` implements the trait with the `regcomp` and `regexec`
  functions of the C library where the `libc` crate provides them, and reports
  that regular expressions are unsupported elsewhere. `Concurrent` and `Rc`
  delegate the trait to the inner system.
- The `test_op` module defines the operators of the primary expressions of
  the `test` built-in and the `[[ ... ]]` compound command. `UnaryOperator`
  and `BinaryOperator` parse an operator from its spelling, and they (along
  with `NonIntegerBinaryOperator`) implement `as_str` and `Display`. Each kind
  of operator has its own evaluation function, such as
  `FileUnaryOperator::eval`, `Comparison::eval` (accepting any `PartialOrd`),
  and `compare_versions`. `evaluate_unary` and `evaluate_binary` dispatch an
  operator to the function for its kind.
- `VirtualSystem` implements `regex::Match` by calling the matcher in the new
  `SystemState::regex_matcher` field, which tests can set to any implementor
  of the new `system::r#virtual::RegexMatcher` trait.

### Changed

- The fields of `system::CpuTimes` now have type `std::time::Duration` instead
  of `f64`, and `CpuTimes` now implements `Eq` and `Hash`.
- The `system::Stat` trait now requires the `atime` and `mtime` methods.
- `system::r#virtual::Inode::default` now returns a file owned by user ID 1 and
  group ID 1, the default IDs of a virtual process.
- `VirtualSystem::open` now makes a new file owned by the effective user and
  group IDs of the current process.
- On Redox, `RealSystem::is_executable_file` now checks the permission with the
  effective IDs rather than the real IDs.
- `RealSystem::confstr_path` now returns the standard path on Android,
  DragonFly BSD, Emscripten, FreeBSD, Haiku, the Hurd, illumos, NetBSD, OpenBSD,
  Redox, Solaris, and visionOS instead of failing with `Errno::ENOSYS`.
- `RealSystem` now supports real-time signals on illumos, Redox, and Solaris,
  `SIGEMT` on Linux for MIPS and SPARC, `SIGIO` on Apple platforms, the BSDs, the
  Hurd, and Redox, `SIGCLD`, `SIGLOST`, and `SIGPOLL` on the Hurd, and
  `SIGSTKFLT` on Redox.
- On Redox, `RealSystem` now supports `OpenFlag::NoCtty`, `OpenFlag::Sync`, and
  the resources `AS`, `LOCKS`, `MEMLOCK`, `MSGQUEUE`, `NICE`, `NPROC`, `RSS`,
  `RTPRIO`, `RTTIME`, and `SIGPENDING`.
- On visionOS, `RealSystem` now supports the resources `MEMLOCK`, `NPROC`, and
  `RSS`.
- `RealSystem` now supports the resources `MEMLOCK`, `NPROC`, `RSS`, and `SBSIZE`
  on the Hurd, and `NICE` on Emscripten.
- Private dependency versions:
    - libc 0.2.171 → 0.2.192

### Fixed

- `VirtualSystem` and `system::r#virtual::FileSystem::get` now reject an empty
  pathname (and a symbolic link with an empty target) with `Errno::ENOENT`
  instead of resolving it to the current or root directory.
- The crate no longer fails to compile for AIX, Android, Cygwin, OpenBSD, QNX,
  Redox, Linux on 64-bit MIPS Release 6, and platforms where `off_t` is 32 bits
  wide, such as 32-bit Linux with glibc.

## [0.17.3] - 2026-11-22

### Changed

- Private dependency versions:
    - tempfile is now a dependency only on Unix platforms.

## [0.17.2] - 2026-11-07

### Fixed

- `Option::is_modifiable` now returns `false` for `Login`, so that the `set`
  built-in rejects the option. The option can be set only on shell startup.

## [0.17.1] - 2026-10-06

### Added

- `signal::canonical_name` converts a signal name to the uppercase form without
  the `SIG` prefix that `system::Signals::str2sig` recognizes. It lets a
  signal name be parsed case-insensitively and optionally with the prefix.

## [0.17.0] - 2026-09-06

### Changed

- `job::id::ParseError` is now an enum. The `MissingPercent` variant stands for
  the error the previous unit struct represented, and the new `LonePercent`
  variant tells that the job ID is the lone `%`, which POSIX does not specify.
- `job::id::parse` and `job::id::parse_tail` now take an `option::State`
  parameter that tells whether the `portable` shell option is on. When it is on,
  they reject the lone `%` with `ParseError::LonePercent`.
- `job::id::parse_tail` now returns `Result<JobId, ParseError>` rather than
  `JobId`.

## [0.16.1] - 2026-08-22

### Added

- `option::Option::portable_short_name`, which returns the single-character
  option name POSIX specifies for the option, or `None` if POSIX specifies
  none. The names are the ones POSIX defines for the shell invocation; the
  `set` built-in accepts a subset of them.
- `option::Option::portable_long_name`, which returns the name POSIX specifies
  for the option in the `-o` option's argument and the state the name renders,
  or `None` if POSIX specifies none. POSIX names some options in their disabled
  state, so the name may differ from the one `long_name` returns; for example,
  `Clobber` yields `("noclobber", Off)`.

## [0.16.0] - 2026-07-31

### Added

- `semantics::command::search::Availability`, which tells whether a built-in
  found in the command search may be executed under the current shell options.
- `semantics::command::search::Unusable`, which tells why a built-in found in
  the command search cannot be executed.
- `semantics::command::search::Error`, which tells why the command search did
  not yield a target.
- `semantics::command::search::resolve_builtin`, which decides whether a
  built-in found by `classify` can be executed and returns the path to the
  external utility shadowed by a substitutive built-in. This allows a caller
  that uses `classify` to postpone the check until immediately before executing
  the built-in, sharing the decision with `search`.

### Changed

- `semantics::command::search::search` now returns `Result<Target<S>, Error>`
  instead of `Option<Target<S>>` so that the caller can tell a command that was
  not found from a built-in that was found but cannot be executed.
- `semantics::command::search::ClassifyEnv::builtin` now returns
  `Option<(Builtin<S>, Availability)>` instead of `Option<Builtin<S>>`.
  Returning `None` still means the built-in is ignored and the search falls
  through to an external utility, while an unavailable built-in is still found
  and hides an external utility of the same name.
- `semantics::command::search::Target::Builtin` now has an `availability`
  field.
- `<Env<S> as semantics::command::search::ClassifyEnv<S>>::builtin` now
  reports `Availability::NotPortable` for an elective or extension built-in,
  or for a special built-in found under a name POSIX does not define as a
  special built-in name (for example, `source`, a non-standard alias for
  `.`), when the `Portable` option is on. The built-in is still found, so the
  command search does not fall through to an external utility of the same
  name.

## [0.15.5] - 2026-07-22

### Added

- `variable::is_portable_variable_name`, which tests whether a string is a
  POSIXly-portable variable name (a non-empty word of ASCII letters, digits,
  and underscores that does not start with a digit).
- `variable::is_portable_readonly_variable_name`, which tests whether a
  variable of the given name may be made read-only in a POSIXly-portable way.
  It returns `false` for `PWD`, `OLDPWD`, `OPTIND`, `OPTARG`, and `LINENO`,
  which POSIX requires the shell to be able to update, and `true` for any
  other name.

## [0.15.4] - 2026-07-12

### Added

- `alias::is_portable_alias_name`, which tests whether a string is a
  POSIXly-portable alias name (non-empty and consisting only of ASCII letters,
  digits, and the characters `!`, `%`, `,`, `-`, `@`, and `_`).

### Changed

- Private dependency versions:
    - itertools 0.14.0 → 0.15.0

## [0.15.3] - 2026-07-09

### Added

- `option::Option::Portable` has been added. This option is intended to disable
  non-portable features of the shell. It currently has no effect; behavior will
  be added in future releases.
- `parser::Mode` is a new type that conveys parsing-affecting shell options to
  the parser and lexer. It currently has a single `portable` field reflecting
  the `Portable` option, and is created from an `OptionSet` via `From`.
- `parser::Config` has a new `mode` field of type `parser::Mode` that specifies
  the parsing mode for the lexer created from the configuration.
- `builtin::POSIX_SPECIAL_BUILTIN_NAMES` and
  `builtin::is_posix_special_builtin_name`, a fixed list of (and test for) the
  special built-in utility names defined by POSIX XCU section 2.15. This lets
  other crates check for a name conflicting with a special built-in without
  depending on `yash-builtin`.

## [0.15.2] - 2026-06-21

### Changed

- The `ClassifyEnv` implementation for `Env` now returns `None` from `builtin`
  for `builtin::Type::Extension` built-ins when the `posixly-correct` option is
  on. As a result, the `semantics::command::search` functions treat such
  built-ins as non-existing and fall through to external utilities.
- `input::EofGuard` no longer blocks exit on EOF when there are suspended jobs
  if the `posixly-correct` option is on.

## [0.15.1] - 2026-06-15

### Added

- `input::EofGuard` input decorator has been added. It replaces
  `input::IgnoreEof` for use in interactive shells, combining the
  `ignore-eof` option behavior with protection against accidental exit when
  there are suspended jobs.
- `input::SuspendedJobsGuardConfig` has been added. Store it in `env.any` to
  enable the suspended-job protection in `EofGuard` and other components that
  opt in. If absent, the protection is disabled.
- `input::IgnoreEofConfig` has been added. Store it in `env.any` to enable the
  `ignore-eof` EOF retry behavior in `EofGuard`. If absent, `EofGuard` does
  not retry on EOF when the `ignore-eof` option is set.

## [0.15.0] - 2026-06-11

### Added

- The `Env::sigint_has_default_action` method has been added, which tests
  whether the SIGINT trap action is the default (i.e., no custom trap has been
  set for SIGINT).
- The `Builtin<S>` struct has a new `handles_signals_internally` field. When
  `true`, the built-in is responsible for all signal handling during its
  execution and the caller must not perform additional signal checks. When
  `false` (the default), the simple command execution code checks for a caught
  SIGINT signal and interrupts the shell if needed. Built-ins that handle
  signals themselves (such as `wait`, `fg`, and `eval`) should set this field to
  `true`.
- The `job::handle_job_status` function has been added as a replacement for the
  deprecated `job::add_job_if_suspended`. In addition to the behavior of
  `add_job_if_suspended`, `handle_job_status` returns
  `Break(Divert::Interrupt(...))` when the process was terminated by `SIGINT`
  and the interactive shell's trap action for `SIGINT` is the default.
- The following trait implementations have been added:
    - `impl<S> job::RunBlocking for Concurrent<S>`
    - `impl<S> job::RunBlocking for Rc<Concurrent<S>>`
    - `impl<S> job::RunUnblocking for Concurrent<S>`
    - `impl<S> job::RunUnblocking for Rc<Concurrent<S>>`
    - `impl<S> subshell::BlockSignals for Concurrent<S>`
    - `impl<S> subshell::BlockSignals for Rc<Concurrent<S>>`
- The `JobList::insert` method has been added as a new name for the existing
  `add` method.
- The `system::c_string` module has been added, providing abstractions for
  building and passing null-terminated arrays of pointers to C-style strings to
  the `system::Exec::execve` method. It contains the following items:
    - `AsCStrArray`: A sealed trait for types that can expose a pointer to a
      null-terminated array of pointers to C-style strings.
    - `IntoCStrArray`: A sealed trait for types that can be converted into an
      `AsCStrArray`. This is the bound required by `system::Exec::execve`.
    - `CStrPtr`: A transparent wrapper for a raw pointer to an existing
      null-terminated C-string-pointer array.
    - `BorrowedCStrs`: An owning pointer-array wrapper over borrowed string data.
    - `OwnedCStrs`: An owning wrapper that keeps both the strings and the
      pointer array alive together.

### Changed

- `semantics::command::run_external_utility_in_subshell` now returns
  `Break(Divert::Interrupt(...))` when the external utility is killed by
  `SIGINT` in an interactive shell with the default `SIGINT` disposition.
- The `system::Exec::execve` method now accepts the `args` and `envs` arguments
  as generic types implementing the new `system::c_string::IntoCStrArray` trait
  instead of `&[CString]`. This allows callers to pass string arrays without
  unnecessary allocations. Existing callers passing `&[CString]` slices continue
  to work; callers passing fixed-size array references should now pass slices
  instead.
- Public dependency versions
    - Rust 1.87.0 → 1.96.0

### Deprecated

- The `job::add_job_if_suspended` function has been deprecated in favor of
  `job::handle_job_status`.
- The `JobList::add` method has been deprecated in favor of `JobList::insert`.

### Removed

- The following deprecated items have been removed:
    - `system::Fork::new_child_process`
    - `system::ChildProcessStarter`
    - `system::ChildProcessTask`
    - `system::System` (`System`)
    - `system::SystemEx`
- The `system::Sigmask`, `system::GetSigaction`, and `system::Sigaction` trait
  are no longer implemented for `system::concurrency::Concurrent<S>`. The
  functionality provided by these traits should now be accessed through the
  higher-level traits `subshell::BlockSignals`, `job::RunBlocking`, and
  `job::RunUnblocking`.

## [0.14.0] - 2026-05-23

### Added

- The `system::FdSet` trait has been added to represent a set of file
  descriptors, abstracting the `fd_set` type from POSIX.
- The `system::real::FdSet` struct has been added as the concrete `FdSet`
  implementation for the real system.
- The `system::virtual::fd_set` module has been added, containing the `FdSet`
  struct as the concrete `FdSet` implementation for the virtual system.
- The `system::Sigset` trait has been added to represent a set of signals,
  abstracting the `sigset_t` type from POSIX.
- The `system::real::Sigset` struct has been added as the concrete `Sigset`
  implementation for the real system.
- The `system::virtual::sigset` module has been added, containing the `Sigset`
  struct as the concrete `Sigset` implementation for the virtual system. This
  module also contains iterators for iterating over the signals in a `Sigset`.
- The `run_in_child_process` method has been added to the `system::Fork` trait.
  It provides a new way to create child processes that is cleaner and more
  usable than the existing `new_child_process` method.
- The `system::Fork` trait is now implemented for `Rc<Concurrent<_>>`, allowing
  the new `run_in_child_process` method to be used with `Concurrent` systems.
  Note that the `new_child_process` method in this implementation is not
  supported and will panic if called.
- The `system::concurrency` module has been added, containing the following
  items:
    - `Concurrent`: A wrapper around a `System` implementation that provides
      asynchronous methods for concurrency.
    - `ReadAll`: A trait for providing the `read_all_to` method, which reads
      from a file descriptor until EOF and appends the data to a buffer.
    - `WriteAll`: A trait for providing the `write_all` method, which writes
      all data to a file descriptor.
    - `Sleep`: A trait for providing the `sleep` method, which sleeps for a
      specified duration.
    - `WaitForSignals`: A trait for providing the `wait_for_signals` method,
      which waits for signals to be delivered to the process.
    - `Select`: A trait for providing the `select` method, which waits for
      events on file descriptors and signals.
    - `RunLoop`: A trait for providing a common interface to call
      `Concurrent`'s runner methods from different contexts (e.g., real vs
      virtual systems). This trait is now implemented for `RealSystem` and
      `VirtualSystem`.
    - `SignalList`: A struct representing a list of signals, used for the return
      type of some methods.
- `system::Concurrent` and `system::SignalList` are now re-exports of the above
  items in the `system::concurrency` module.
- The `Env::run_in_child_process` method has been added as a convenient wrapper
  around `system::Fork::run_in_child_process` for running a task in a child
  process with the current environment state.
- The `subshell::Config` struct has been added as a new API for creating and
  starting subshells. It replaces the previous `Subshell` struct and provides a
  more flexible and ergonomic way to configure subshells.
- The `Default` trait is now implemented for `Env<S>` where
  `S: Default + system::GetPid`.
- The `job::RunBlocking` and `job::RunUnblocking` traits have been added to
  provide higher-level interfaces for running functions with signals blocked or
  unblocked, respectively. These traits are now used in the
  `job::tcsetpgrp_with_block` and `job::tcsetpgrp_without_block` functions
  instead of the previous `system::Sigmask` and `system::Sigaction` trait
  bounds.
- The `subshell::BlockSignals` trait has been added to provide a higher-level
  interface for blocking signals in the subshell configuration. This trait is
  now used in the `subshell::Config::start` method instead of the previous
  `system::Sigmask` and `system::Sigaction` trait bounds.

### Changed

- The `system` field of `Env` now holds an `S` instead of `Rc<Concurrent<S>>`.
  This allows the environment to hold broader types of systems without being
  tied to the `Concurrent` wrapper. The following changes have been made to
  accommodate this:
    - The `new_virtual` method is now implemented for
      `Env<Rc<Concurrent<VirtualSystem>>>` instead of `Env<VirtualSystem>`.
    - The `Env::wait_for_signal` and `Env::wait_for_signals` methods now require
      the trait bound `S: system::concurrency::WaitForSignals`.
    - The `Env::poll_signals` method now requires the trait bound
      `S: system::concurrency::WaitForSignals + system::concurrency::Select`.
    - The `Env::wait_for_subshell`, `Env::wait_for_subshell_to_halt`, and
      `Env::wait_for_subshell_to_finish` methods now require the trait bound
      `S: trap::SignalSystem + system::concurrency::WaitForSignals + system::Wait`
      instead of `S: system::Signals + system::Sigmask + system::Sigaction + system::Wait`.
    - The inherent methods of `subshell::Subshell` now additionally require the
      trait bound `S: trap::SignalSystem + 'static`.
    - The `io::print_report` and `io::print_error` functions now require the trait bound
      `S: system::Isatty + system::concurrency::WriteAll` instead of
      `S: system::Isatty + system::Fcntl + system::Write`
    - The `semantics::command::replace_current_process` function now requires the trait bound
      `S: system::Exec + system::ShellPath + trap::SignalSystem` instead of
      `S: system::Exec + system::ShellPath + system::Sigmask + system::Sigaction`.
    - The `semantics::command::run_external_utility_in_subshell` function now
      additionally requires the trait bounds
      `S: subshell::BlockSignals + job::RunBlocking + job::RunUnblocking + system::concurrency::WaitForSignals + trap::SignalSystem`
      and no longer requires `S: system::Sigaction + system::Sigmask`.
    - The implementation of `input::Input` for `input::Echo` now requires the
      trait bound `S: system::concurrency::WriteAll` instead of
      `S: system::Fcntl + system::Write`.
    - The implementation of `input::Input` for `input::IgnoreEof` now requires
      the trait bound `S: system::Isatty + system::concurrency::WriteAll`
      instead of `S: system::Isatty + system::Fcntl + system::Write`.
    - The implementation of `input::Input` for `input::reporter::Reporter` now
      requires the trait bound `S: system::Signals + system::concurrency::WriteAll`
      instead of `S: system::Fcntl + system::Signals + system::Write`.
    - The `system::ChildProcessStarter` and `system::ChildProcessTask` type
      aliases now abstract functions that take `&mut Env<Rc<Concurrent<S>>>`
      instead of `&mut Env<S>`.
    - The `test_helper::in_virtual_system` function now provides an
      `Env<Rc<Concurrent<VirtualSystem>>>` to the provided task instead of
      `Env<VirtualSystem>`.
- The `system::Sigmask` trait now has the associated type `Sigset`, which must
  be specified when implementing the trait. The `Sigset` type is now used in
  the signatures of the following methods to represent sets of signals:
    - `system::Sigmask::sigmask`
    - `system::Select::select`
- The `system::Select` trait now requires the `system::Sigmask` trait as a
  supertrait.
- The `system::Select` trait now has the associated type `FdSet`, which must be
  specified when implementing the trait. This type is now used in the signature
  of the `select` method to represent the set of file descriptors to monitor.
- The `system::virtual::Process::blocked_signals` and
  `system::virtual::Process::pending_signals` methods now return a reference to
  `system::virtual::Sigset` instead of a reference to
  `BTreeSet<signal::Number>`.
- The `system::virtual::Process::block_signals` method now takes an iterator of
  signal numbers instead of a slice, allowing for more flexible ways to specify
  the signals to block (e.g., using a `HashSet` or other collection).
- The `system::Concurrent` struct now requires the inner system type `S` to
  implement the `system::Sigmask` trait, as it now internally contains a
  `Sigset` to manage the signal mask for the select operation. The
  `S: system::Sigmask` bound has also been added to relevant methods and
  trait implementations for `Concurrent`.
- The following methods of `system::Concurrent`, which were inherent methods,
  are now provided as trait implementations. You may have to import the
  corresponding traits to use these methods:
    - `read_all_to` (`system::concurrency::ReadAll`)
    - `read_all` (`system::concurrency::ReadAll`)
    - `write_all` (`system::concurrency::WriteAll`)
    - `print_error` (`system::concurrency::WriteAll`)
    - `sleep` (`system::concurrency::Sleep`)
    - `sleep_until` (`system::concurrency::Sleep`)
    - `wait_for_signals` (`system::concurrency::WaitForSignals`)
    - `peek` (`system::concurrency::Select`)
    - `select` (`system::concurrency::Select`)
- The `input::FdReader2::new` function now takes a system of any type instead of
  specifically an `Rc<Concurrent<S>>`. This allows `FdReader2` to be used with
  any system that implements the necessary traits for reading from file
  descriptors, rather than being limited to `Concurrent` systems. The
  implementation of `input::Input` for `FdReader2` now only requires the system
  to implement the `Read` trait.
- The `job::tcsetpgrp_with_block` function now requires the trait bound
  `S: job::RunBlocking + system::TcSetPgrp` instead of
  `S: system::Sigmask + system::TcSetPgrp`.
- The `job::tcsetpgrp_without_block` function now requires the trait bound
  `S: job::RunUnblocking + system::TcSetPgrp` instead of
  `S: system::Sigmask + system::Sigaction + system::TcSetPgrp`.
- The `Env::ensure_foreground` method now additionally requires the trait bounds
  `S: job::RunBlocking + job::RunUnblocking` and no longer requires
  `S: system::Sigmask + system::Sigaction`.
- The `semantics::exit_or_raise` function now requires the trait bound
  `S: job::RunUnblocking + system::SendSignal + system::resource::SetRlimit + system::Exit`
  instead of
  `S: system::Sigmask + system::Sigaction + system::SendSignal + system::resource::SetRlimit + system::Exit`.
- The `S: job::RunBlocking + job::RunUnblocking + subshell::BlockSignals` bound
  has been added to and the `S: system::Sigmask + system::Sigaction` bound has
  been removed from the following functions:
    - `subshell::Config::start`
    - `subshell::Config::start_and_wait`
    - `subshell::Subshell::new`
    - `subshell::Subshell::job_control`
    - `subshell::Subshell::ignore_sigint_sigquit`
    - `subshell::Subshell::start`
    - `subshell::Subshell::start_and_wait`

### Deprecated

- The `system::Fork::new_child_process` and
  `system::Concurrent::new_child_process` methods are now deprecated in favor of
  the new `run_in_child_process` method, which provides a more ergonomic way to
  create child processes.
- The `subshell::Subshell` struct is now deprecated in favor of
  `subshell::Config`.

### Removed

- The `system::SharedSystem` struct has been removed in favor of the new
  `system::Concurrent` struct.
- The `input::FdReader` struct has been removed in favor of the new
  `input::FdReader2` struct.
- The `system::virtual::SystemState::select_all` method has been removed as it
  is no longer necessary with the new `Concurrent` implementation.

## Fixed

- The documentation for `input::IgnoreEof` now correctly states that it will
  re-read the input up to 50 times before giving up. The previous documentation
  incorrectly stated that it would re-read up to 20 times. The implementation
  is unchanged, as it already used 50 as the limit.

## [0.13.2] - 2026-05-01

### Added

- The `system::virtual::Executor` trait is now implemented for
  `futures_executor::LocalSpawner`, allowing it to be used as an executor for
  the virtual system in tests that use the `test-helper` feature.

### Deprecated

- The `test_helper::LocalExecutor` struct is now deprecated in favor of using
  `futures_executor::LocalSpawner` directly as the executor for the virtual
  system in tests.

## [0.13.1] - 2026-04-30

### Fixed

- Fixed a bug where debug-only validation code was called in non-debug builds,
  preventing the crate from building in the release profile. This bug was
  introduced in 0.13.0.

## [0.13.0] - 2026-04-29 (YANKED)

This version has been yanked due to an issue that prevents the crate from building in release mode. A fixed version, 0.13.1, has been released.

### Added

- The `input::FdReader2` struct has been added as a replacement for the previous
  `FdReader` struct. The new `FdReader2` struct is designed to work with the new
  `Concurrent` system.
- The `system::Stat` trait has been added to represent file metadata.
- The `system::Fstat` trait now has the associated type `Stat` to represent
  the type of file metadata returned by `fstat` and `fstatat` methods.
- The `system::real::Stat` struct has been added to represent file metadata
  in the real system implementation.
- `impl system::Stat for system::real::Stat`
- `impl system::Stat for system::virtual::Stat`
- The `system::Concurrent` struct has been added as a wrapper around a `System`
  implementation to provide concurrent execution of blocking operations. This
  struct replaces the existing `system::SharedSystem` struct.
- The `select_async` method has been added to the `system::SharedSystem` struct.
- The `system::virtual::FileBody` enum now has the following methods:
    - `is_seekable`: Returns whether the file supports seeking.
- The following fields have been added to the `system::virtual::FileBody::Fifo`
  variant:
    - `pending_open_wakers: WakerSet`: Wakers of tasks waiting to open the pipe
    - `pending_read_wakers: WakerSet`: Wakers of tasks waiting to read from the pipe
    - `pending_write_wakers: WakerSet`: Wakers of tasks waiting to write to the pipe
- The `system::virtual::VirtualSystem::get_open_file_description` method has
  been added to retrieve the open file description for a given file descriptor
  in the current process.
- The `system::virtual::SystemState` struct now has the `advance_time` method to
  advance the current time and wake any wakers that should be notified as a
  result.
- The `system::virtual::OpenFileDescription` struct now has the following methods:
    - `is_nonblocking`: Returns whether the file description is in non-blocking mode.
    - `set_nonblocking`: Sets or unsets non-blocking mode for the file description.
    - `poll_read`: Polls for the file descriptor to be ready for reading and
      performs a read operation.
    - `poll_write`: Polls for the file descriptor to be ready for writing and
      performs a write operation.
    - `poll_write_full`: Calls `poll_write` repeatedly to write the entire buffer
      to a pipe (FIFO).
- The new module `waker` has been added containing the `WakerSet` and
  `ScheduledWakerQueue` structs for storing and activating wakers.
- The read and write operations of the `system::virtual::VirtualSystem`
  implementation now support both blocking and non-blocking behavior
  based on the open file description's non-blocking mode and the state of the
  file (e.g., whether a FIFO has data to read or space to write).
- The `system::virtual::VirtualSystem::get_and_set_nonblocking` method (which
  was previously unimplemented) now actually gets and sets the non-blocking mode
  of the open file description for the given file descriptor.
- The following trait implementations have been added for `Rc<S>` where `S`
  implements the corresponding trait:
    - `CaughtSignals`
    - `Chdir`
    - `Clock`
    - `Close`
    - `Dup`
    - `Exec`
    - `Exit`
    - `Fcntl`
    - `Fstat`
    - `GetCwd`
    - `GetPid`
    - `GetPw`
    - `GetSigaction`
    - `GetUid`
    - `IsExecutableFile`
    - `Isatty`
    - `Pipe`
    - `Read`
    - `Seek`
    - `Select`
    - `SetPgid`
    - `ShellPath`
    - `Sigaction`
    - `Sigmask`
    - `SignalSystem`
    - `Signals`
    - `Sysconf`
    - `TcGetPgrp`
    - `TcSetPgrp`
    - `Times`
    - `Umask`
    - `Wait`
    - `Write`
- The `test_helper` module has been added with items migrated from the
  `yash-env-test-helper` crate. This module is conditionally compiled when the
  new `test-helper` feature is enabled.
- The `system::virtual::Executor` trait is now implemented for
  the `yash_executor::Spawner` type, allowing it to be used as an executor for
  the virtual system. This implementation is conditionally compiled when the new
  `yash-executor` feature is enabled, which is transitively enabled by the
  `test-helper` feature.
- Private dependencies:
    - assert_matches (optional) 1.5.0
    - futures-executor (optional) 0.3.31
    - futures-util (optional) 0.3.31

### Changed

- The `Env::system` field now holds an `Rc<Concurrent<S>>` instead of a
  `SharedSystem<S>`.
- The `Env::wait_for_signals` method now returns `Rc<system::SignalList>`
  instead of `Rc<[signal::Number]>`.
- The `Env::poll_signals` method now returns `Option<Rc<system::SignalList>>`
  instead of `Option<Rc<[signal::Number]>>`.
- The `trap::SignalSystem::set_disposition` method signature has changed:
    - The receiver is now `&self` instead of `&mut self`.
    - The return type is now
      `impl Future<Output = Result<Disposition, Errno>> + use<Self>` instead of
      `Result<Disposition, Errno>`, making the method async.
- The following methods of `trap::TrapSet` now take `&S` instead of `&mut S` for
  the system parameter:
    - `disable_internal_dispositions`
    - `disable_internal_dispositions_for_stoppers`
    - `disable_internal_dispositions_for_terminators`
    - `enable_internal_disposition_for_sigchld`
    - `enable_internal_dispositions_for_terminators`
    - `enable_internal_dispositions_for_stoppers`
    - `enter_subshell`
    - `set_action`
- The following `trap::TrapSet` methods are now async:
    - `set_action`
    - `enter_subshell`
    - `enable_internal_disposition_for_sigchld`
    - `enable_internal_dispositions_for_terminators`
    - `enable_internal_dispositions_for_stoppers`
    - `disable_internal_dispositions`
    - `disable_internal_dispositions_for_terminators`
    - `disable_internal_dispositions_for_stoppers`
- The `Stat` struct has been moved from the `system` module to the
  `system::virtual` module.
- The `system::Fstat` trait methods `fstat` and `fstatat` now return
  `Self::Stat` instead of the concrete `system::virtual::Stat` type.
- The `system::Open::open` method is now async. The `VirtualSystem`
  implementation of this method will block until the file can be opened.
  Specifically, if the file is a FIFO, the method will block until the other end
  of the FIFO is opened, unless `OpenFlag::NonBlock` is specified.
- The `system::Read::read` method is now async. This allows the `VirtualSystem`
  implementation of this method to block until data can be read from the file
  descriptor.
- The `system::Write::write` method is now async. This allows the
  `VirtualSystem` implementation of this method to block until data can be
  written to the file descriptor.
- The `system::Sigmask::sigmask` method is now async. The `VirtualSystem`
  implementation of this method will block until the process is running again
  if unblocking a signal causes the process to stop.
- The `system::Select::select` method is now async. The `VirtualSystem`
  implementation of this method will block until any of the specified events
  occur.
- The `Env::get_tty` method is now async.
- The `system::SharedSystem::read_async` and `system::SharedSystem::write_all`
  methods now handle `EWOULDBLOCK` and `EINTR` by retrying the operation instead
  of returning an error.
- The `with_open_file_description` and `with_open_file_description_mut` methods
  of `system::virtual::VirtualSystem` internally borrow the system's state to
  retrieve the open file description for the given file descriptor. These
  methods previously held the borrow across the call to the provided closure,
  but they now drop the borrow before calling the closure to allow the closure
  to perform operations that may require borrowing the system's state again.
- The `is_ready_for_reading` and `is_ready_for_writing` methods of
  `system::virtual::OpenFileDescription` now return `true` for symbolic links.
- Virtual processes created by
  `system::virtual::VirtualSystem::new_child_process` now run tasks using
  `system::Concurrent::run_virtual`, which calls `system::Concurrent::select`
  while the task is pending so that the task can be woken up by events in the
  virtual system.
- The `test_helper::in_virtual_system` function now internally uses
  `system::Concurrent::run_virtual` to run the provided task, which better
  simulates the execution of shell processes driven by
  `system::Concurrent::run_real`. It now also uses `yash_executor::Executor`
  as the executor instead of `futures_executor::LocalPool`.
- Revised some panic messages to be more informative.
- Public dependency versions:
    - yash-executor 1.0.0 → 1.0.1
        - This dependency is now public.
- Private dependency versions:
    - derive_more 2.0.1 → 2.1.0
    - strum 0.27.0 → 0.28.0

### Deprecated

- `system::SharedSystem`: This struct is now deprecated in favor of the new
  `system::Concurrent` struct, which provides better support for concurrent
  execution of blocking operations in virtual systems.
- `system::virtual::SystemState::select_all`: This method is no longer necessary
  because virtual processes are now automatically woken up when they are ready
  to make progress.

### Removed

- The `system::virtual::FileBody::Fifo` variant no longer has the `awaiters`
  field, which has been replaced by the `pending_open_wakers`,
  `pending_read_wakers`, and `pending_write_wakers` fields.

### Fixed

- `system::virtual::VirtualSystem::read` and `system::virtual::VirtualSystem::write`
  now return `Errno::EINTR` when a signal is caught while the operation is
  blocking. Previously, these methods would block indefinitely, ignoring any
  signals that were caught.
- When a blocking write to a FIFO or pipe with a buffer larger than `PIPE_BUF`
  is interrupted by a signal after some bytes have already been written, the
  write operation now returns the count of bytes written rather than `EINTR`.
- `system::real::RealSystem::read` and `system::real::RealSystem::write` no
  longer silently retry on `Errno::EINTR`. When the underlying system call
  is interrupted by a signal, the error is now returned to the caller directly.
  Callers are responsible for handling `EINTR` (e.g., by retrying the operation
  or propagating the error).
- `system::virtual::VirtualSystem::select` now correctly sends SIGCHLD to the
  parent process when temporarily changing the signal mask causes the process
  state to change.

## [0.12.1] - 2026-02-06

### Fixed

- `system::virtual::VirtualSystem::kill` now correctly succeeds when sending a
  dummy signal (i.e., `None`) to an existing process group or all processes.
  Previously, it incorrectly returned `Err(Errno::ESRCH)` in such cases.

## [0.12.0] - 2026-02-04

### Added

- The `system::Signals` trait now has the `sig2str` and `str2sig` provided
  methods for converting between signal numbers and names.
- The `system::Signals` trait now has constants for all possible signals
  (except `SIGRTMIN` and `SIGRTMAX`):
    - `SIGABRT`, `SIGALRM`, `SIGBUS`, `SIGCHLD`, `SIGCLD` (optional),
      `SIGCONT`, `SIGEMT` (optional), `SIGFPE`, `SIGHUP`, `SIGILL`,
      `SIGINFO` (optional), `SIGINT`, `SIGIO` (optional), `SIGIOT`,
      `SIGKILL`, `SIGLOST` (optional), `SIGPIPE`, `SIGPOLL` (optional),
      `SIGPROF`, `SIGPWR` (optional), `SIGQUIT`, `SIGSEGV`,
      `SIGSTKFLT` (optional), `SIGSTOP`, `SIGSYS`, `SIGTERM`,
      `SIGTHR` (optional), `SIGTRAP`, `SIGTSTP`, `SIGTTIN`, `SIGTTOU`,
      `SIGURG`, `SIGUSR1`, `SIGUSR2`, `SIGVTALRM`, `SIGWINCH`, `SIGXCPU`,
      `SIGXFSZ`
- The `system::Signals` trait now has the `NAMED_SIGNALS` provided associated
  constant that lists all signal names and their corresponding signal numbers.
- The `system::Signals` trait now has the `sigrt_range` method that returns
  the range of real-time signals supported by the system and the `iter_sigrt`
  method that returns an iterator over those signals.
- The `system::Signals` trait now has the `to_signal_number` method for
  checking if a given number is a valid signal number.
- The `system::Signals::validate_signal` and
  `system::Signals::signal_number_from_name` methods now have default
  implementation.
- The `system::GetSigaction` trait has been added to declare the `get_sigaction`
  method, which has been moved from the `system::Sigaction` trait.
- `impl From<signal::Number> for std::num::NonZero<signal::RawNumber>`
- `impl From<signal::Number> for signal::RawNumber`

### Changed

- The following trait methods now return `impl Future` instead of the concrete
  `FlexFuture` type:
    - `system::Exec::execve`
    - `system::Exit::exit`
    - `system::SendSignal::kill`
    - `system::SendSignal::raise`
    - `system::TcSetPgrp::tcsetpgrp`
- The `system::Sigaction` trait now has the `system::GetSigaction` supertrait.
- The following traits now have the `system::Signals` supertrait:
    - `system::CaughtSignals`
    - `system::Select`
    - `system::SendSignal`
    - `system::Sigmask`
    - `system::Wait`
    - `trap::SignalSystem`
- `system::virtual::VirtualSystem::kill` now rejects negative signal numbers.
- The `trap::Condition::to_string` and `trap::Condition::iter` methods now
  require a `system::Signals` implementation instead of `trap::SignalSystem`.
- The `semantics::ExitStatus::to_signal` method now returns `Cow<str>` instead
  of `signal::Name` for the signal name.
- `job::fmt::State`: This type now uses `Cow<str>` to represent
  signal names instead of `signal::Number`. A lifetime parameter has been added
  to the type to represent the lifetime of the borrowed signal name. The
  variants have been changed as follows:
    - `State::Stopped(signal::Number)` → `State::Stopped { signal: Cow<str> }`
    - `State::Signaled { signal: signal::Number, core_dump: bool }` →
      `State::Signaled { signal: Cow<str>, core_dump: bool }`
- `job::fmt::State::from_process_state` now uses `???` for names of unknown
  signals. The previous documentation incorrectly stated that it used
  `Rtmin(-1)` while the actual implementation panicked in that case.
- `<subshell::Subshell as std::fmt::Debug>::fmt` now includes the `job_control`
  and `ignores_sigint_sigquit` fields in its output.

### Deprecated

- `system::FlexFuture`: This type is now deprecated in favor of using `impl Future`
  directly in trait method return types.

### Removed

- The following trait methods of `trap::SignalSystem` have been removed as they
  are now provided by the `system::Signals` supertrait:
    - `signal_name_from_number`
    - `signal_number_from_name`
- `system::Sigaction::get_sigaction`: This method has been moved to the new
  `system::GetSigaction` trait.
- `impl<T: Fork> Fork for SharedSystem<T>`: This implementation had not been
  working since 0.11.0.
- `impl Copy for job::fmt::State`: This implementation has been removed because
  `State` now contains a `Cow<str>`, which does not implement `Copy`.

## [0.11.0] - 2026-01-16

### Added

- `system::SharedSystem::new_child_process`: This method has been added as a
  workaround for the now non-functional
  `<system::SharedSystem as system::Fork>::new_child_process`.
- The following traits have been added to the `system` module:
    - `CaughtSignals`: Declares the `caught_signals` method for retrieving
      caught signals.
    - `Chdir`: Declares the `chdir` method for changing the current
      working directory.
    - `Clock`: Declares the `now` method for getting the current time.
    - `Close`: Declares the `close` method for closing file descriptors.
    - `Dup`: Declares the `dup` and `dup2` methods for duplicating file
      descriptors.
    - `Exec`: Declares the `execve` method for executing new programs.
    - `Exit`: Declares the `exit` method for terminating the current
      process.
    - `Fcntl`: Declares the `ofd_access`, `get_and_set_nonblocking`,
      `fcntl_getfd`, and `fcntl_setfd` methods for `fcntl`-related operations.
    - `Fork`: Declares a method for creating new child processes.
    - `Fstat`: Declares `fstat` and `fstatat` methods for getting file
      metadata and provides a default implementation of `is_directory`.
    - `GetCwd`: Declares the `getcwd` method for getting the current
      working directory.
    - `GetPid`: Declares the `getpid` and other methods for getting process IDs
      and other attributes.
    - `GetPw`: Declares methods for getting user information.
    - `GetUid`: Declares the `getuid`, `geteuid`, `getgid`, and
      `getegid` methods for getting user and group IDs.
    - `IsExecutableFile`: Declares the `is_executable_file` method for checking
      if a file is executable.
    - `Isatty`: Declares the `isatty` method for testing if a file descriptor is
      associated with a terminal device.
    - `Open`: Declares the `open` and other methods for opening files.
    - `Pipe`: Declares the `pipe` method for creating pipes.
    - `Read`: Declares the `read` method for reading from file descriptors.
    - `Seek`: Declares the `lseek` method for seeking within file
      descriptors.
    - `Select`: Declares the `select` method for waiting on multiple file
      descriptors and signals.
    - `SendSignal`: Declares the `kill` and `raise` methods for sending signals
      to processes.
    - `SetPgid`: Declares the `setpgid` method for setting process group IDs.
    - `ShellPath`: Declares the `shell_path` method for getting the path to
      the shell executable.
    - `Sigaction`: Declares methods for managing signal dispositions.
    - `Sigmask`: Declares the `sigmask` method for managing signal masks.
    - `Signals`: Declares the `signal_number_from_name` and
      `validate_signal` methods for converting between signal names and numbers.
    - `TcGetPgrp`: Declares the `tcgetpgrp` method for getting the
      foreground process group ID of a terminal.
    - `TcSetPgrp`: Declares the `tcsetpgrp` method for setting the
      foreground process group ID of a terminal.
    - `Times`: Declares the `times` method for getting CPU times.
    - `Umask`: Declares the `umask` method for setting the file mode
      creation mask.
    - `Wait`: Declares the `wait` method for waiting for child processes.
    - `Write`: Declares the `write` method for writing to file
      descriptors.
    - `resource::GetRlimit`: Declares the `getrlimit` method for
      retrieving resource limits.
    - `resource::SetRlimit`: Declares the `setrlimit` method for
      setting resource limits.
- Implementations of these traits are provided for those types that implement
  `System`.
- `System` is now implemented for any type that implements all of the above
  traits.
- `io::move_fd_internal`: This function moves a file descriptor to
  `MIN_INTERNAL_FD` or larger. It is a replacement for the deprecated
  `SystemEx::move_fd_internal` method.
- `job::tcsetpgrp_with_block`: This function changes the foreground process group
  of a terminal, ensuring that the shell is not suspended if the shell is in the
  background. It is a replacement for the deprecated
  `SystemEx::tcsetpgrp_with_block` method.
- `job::tcsetpgrp_without_block`: This function changes the foreground process
  group of a terminal, ensuring that the shell is already in the foreground. It
  is a replacement for the deprecated `SystemEx::tcsetpgrp_without_block`
  method.
- `semantics::exit_or_raise`: This function terminates the current process
  with the given exit status, possibly sending a signal to kill the process. It
  is a replacement for the deprecated `SystemEx::exit_or_raise` method.

### Changed

- Public dependency versions:
    - Rust 1.86.0 → 1.87.0
- `system::SharedSystem` now directly holds an instance of `System` rather than
  being trait-objectified as a `Box<dyn System>`. Type parameters `S`
  representing the concrete type of `System` have been added to `Env` and
  `system::SharedSystem`. To match this change, many other types and functions
  have been updated to take type parameters representing the concrete `System`
  type.
    - `Env::with_system`, `Env::clone_with_system`, and
      `system::SharedSystem::new` now take a concrete `System` instance instead
      of a `Box<dyn System>`.
    - `<system::SharedSystem as System>::new_child_process` and
      `<&system::SharedSystem as System>::new_child_process` now panic because
      they cannot create `ChildProcessStarter<SharedSystem>` by wrapping the
      results of `new_child_process` calls on the inner `System` instance. Use
      the new `system::SharedSystem::new_child_process` inherent method instead.
- The `System` trait has been split into smaller, more specialized traits. It
  is now a supertrait of those new traits declared in the `system` module.
- Functions that previously required `System` as a trait bound now require only
  the specific traits they need. For example, `system::SharedSystem::new` no
  longer requires `S: System`, and `system::SharedSystem::read_async` now
  requires only `S: system::Fcntl + system::Read` instead of `S: System`.
- `System::tcsetpgrp` now returns a `FlexFuture<Result<()>>` instead of a
  synchronous `Result<()>`. This change allows virtual systems to simulate the
  blocking behavior of `tcsetpgrp` when called from a background process group,
  though the current virtual system implementation does not yet do so.
- The `system::Times` struct has been renamed to `CpuTimes`.
- `system::virtual::VirtualSystem::current_process_mut` now takes `&self`
  instead of `&mut self` because it returns a `std::cell::RefMut` out of a
  `RefCell`.
- `system::virtual::VirtualSystem::with_open_file_description_mut` now takes
  `&self` instead of `&mut self` as it internally depends on
  `current_process_mut`.
- `impl<S> std::fmt::Debug for builtin::Builtin<S>` now prints the `execute`
  field as well.

### Deprecated

- `system::System`: This trait is now deprecated in favor of the smaller,
  more specialized traits declared in the `system` module.
- `system::SystemEx`: This trait is now deprecated.
    - `move_fd_internal`: Use `io::move_fd_internal` instead.
    - `fd_is_pipe`: Use `system::Fstat::fd_is_pipe` instead.
    - `tcsetpgrp_with_block`: Use `job::tcsetpgrp_with_block` instead.
    - `tcsetpgrp_without_block`: Use `job::tcsetpgrp_without_block`
      instead.
    - `signal_name_from_number`: Use `system::Signals::signal_name_from_number`
      instead.
    - `exit_or_raise`: Use `semantics::exit_or_raise` instead.

### Removed

- `&system::SharedSystem` no longer implements `System` or `trap::SignalSystem`
  because all the required methods can now be called on `&SharedSystem` directly.

## [0.10.1] - 2025-11-29

### Fixed

- `system::SystemEx::tcsetpgrp_with_block` and
  `system::SystemEx::tcsetpgrp_without_block` now correctly return errors if
  any underlying system calls fail. Previously, it may return `Ok(())` even if
  some system calls failed.

## [0.10.0] - 2025-11-26

### Added

- `alias::EmptyGlossary`: An empty implementation of the `Glossary` trait.
- `decl_util`: Contains utilities for parsing declaration utilities, moved from
  the `yash-syntax` crate.
- `function::FunctionBody`: Trait for the body of a shell function.
- `function::FunctionBodyObject`: Dyn-compatible adapter for the `FunctionBody`
  trait.
- `parser::IsName`: Wrapper for a function that checks if a string is a valid
  variable name. This allows modules to check variable names without directly
  depending on the `yash-syntax` crate.

### Changed

- `alias`: Now defines `Alias`, `AliasSet`, `HashEntry`, and `Glossary`
  in this crate instead of re-exporting them from `yash_syntax::alias`.
- `decl_util`: Now defines `Glossary`, `EmptyGlossary`, and `PosixGlossary`
  in this crate instead of re-exporting them from `yash_syntax::decl_util`.
- `function::Function::body`: Now has the type `Rc<dyn FunctionBodyObject>`
  instead of `Rc<FullCompoundCommand>`.
- `function::Function::new`: Now takes an `Into<Rc<dyn FunctionBodyObject>>`
  implementor instead of `Into<Rc<FullCompoundCommand>>` for the function body
  (the second parameter).
- `impl PartialEq for function::Function`: Now compares the function bodies
  using pointer equality instead of deep equality.
- `io::Fd`: Now defined in this crate instead of re-exported from
  `yash-syntax::io::Fd`.

### Removed

- `io::message_to_string`: This function has been removed in favor of
  `io::report_to_string`.
- `io::print_message`: This function has been removed in favor of
  `io::print_report`.
- `parser::Config::into_lexer`: This method has been removed in favor of the new
  `From<parser::Config> for yash_syntax::parser::lex::Lexer` implementation
  available in the `yash-syntax` crate.
- `parser::is_name`: This re-export of `yash_syntax::parser::lex::is_name` has
  been removed in favor of the new `IsName` dependency injection pattern.
- `source::pretty::AnnotationType`: This enum has been removed in favor of
  `ReportType` and `FootnoteType`.
- `source::pretty::Annotation`: This struct has been removed in favor of
  `Snippet` and `Span`.
- `source::pretty::Footer`: This struct has been removed in favor of `Footnote`.
- `source::pretty::Message`: This struct has been removed in favor of `Report`.
- `source::pretty::MessageBase`: This trait has been removed in favor of
  implementing `From<&YourError> for Report`.
- `source::Source::complement_annotations`: This method has been removed in
  favor of `extend_with_context`.

## [0.9.2] - 2025-11-07

### Added

- `source` module
    - This module re-exports `Code`, `Location`, `Source`, and `pretty` from
      `yash_syntax::source`.
- `parser` module
    - `Config`: Configuration for the parser.
    - `IsKeyword`: Function that checks if a string is a reserved word.
    - `is_name`: Function that checks if a string is a valid variable name.
- `alias` module
    - This module re-exports `Alias`, `AliasSet`, `Glossary`, and `HashEntry`
      from `yash_syntax::alias`.
- `job::add_job_if_suspended`
    - This function adds a job to the job list if the given process is
      suspended and job control is enabled.
- `prompt` module
    - This module currently contains the `GetPrompt` struct, which wraps
      a prompt-generating function.
- `semantics::RunReadEvalLoop`
    - This struct wraps a function that runs the read-eval loop.
- `trap::RunSignalTrapIfCaught`
    - This struct wraps a function that runs a signal trap if the signal has been
      caught.
- `semantics::command` module
    - `ReplaceCurrentProcessError`: Error returned when `replace_current_process`
      fails.
    - `RunFunction`: Struct that wraps a function for invoking shell functions.
    - `StartSubshellError`: Error returned when starting a subshell fails.
    - `replace_current_process`: Function that replaces the current process
      with an external utility.
    - `run_external_utility_in_subshell`: Function that runs an external utility
      in a subshell.
    - `search`: module for command search functionality.
- `semantics::expansion` module
    - The content of this module has been moved from `yash_semantics::expansion`
      to here for better modularity. Currently, it contains the following
      submodules:
        - `semantics::expansion::attr` module
            - `AttrChar`: Character with attributes describing its origin
            - `AttrField`: String of attributed characters
            - `Origin`: Category of syntactic elements from which expansion originates
        - `semantics::expansion::attr_strip` module
            - `Strip`: Trait for performing attribute stripping
            - `Iter`: Iterator wrapper that performs attribute stripping on items
        - `semantics::expansion::quote_removal` module
            - `remove_quotes` and `skip_quotes`: Functions for removing quotes from
              attributed fields
        - `semantics::expansion::split` module
            - `Class`: Type of characters that affect field splitting
            - `Ifs`: Collection of input field separator characters
            - `Ranges`: Iterator that yields index ranges of separated fields
            - `split_into` and `split`: Functions for performing field splitting
- Private dependencies:
    - derive_more 2.0.1

## [0.9.1] - 2025-10-18

### Changed

- The `times` method of `RealSystem` now uses `getrusage` instead of `times`
  to get CPU times. This provides better resolution on many systems.

## [0.9.0] - 2025-10-13

### Added

- `io::report_to_string`
    - This function converts a `yash_syntax::source::pretty::Report` to a string.
- `io::print_report`
    - This function prints a `yash_syntax::source::pretty::Report` to the standard
      error output of the given environment.
- `expansion::Error::to_report`
    - This method converts an expansion error to a `yash_syntax::source::pretty::Report`.

### Changed

- Public dependency versions:
    - yash-syntax 0.15.2 → 0.16.0
- Private dependency versions:
    - annotate-snippets 0.11.4 → 0.12.4

### Deprecated

- `io::message_to_string` in favor of `io::report_to_string`
- `io::print_message` in favor of `io::print_report`

## [0.8.1] - 2025-09-23

### Added

- The `pipefail` shell option (`option::Option::PipeFail`)

### Changed

- Public dependency versions:
    - yash-syntax 0.15.0 → 0.15.2
- Private dependency versions:
    - libc 0.2.169 → 0.2.171

## [0.8.0] - 2025-05-11

### Changed

- Public dependency versions:
    - yash-syntax 0.14.1 → 0.15.0

## [0.7.1] - 2025-05-03

### Changed

- Public dependency versions:
    - yash-syntax 0.14.0 → 0.14.1

### Fixed

- `system::SharedSystem::wait_for_signals` now returns signals that have already
  been caught before the call to `wait_for_signals`, if any. Previously, signals
  that have been caught were ignored.
- `variable::VariableSet::env_c_strings` now excludes variables with a name that
  contains a `=` character because the variable name would never be interpreted
  correctly by the program that would receive the exported variable.

## [0.7.0] - 2025-04-26

### Added

- The `System` trait now has the `getsid` method.
    - This method returns the session ID of the process with the given PID.
- The `System` trait now has the `exit` method.
    - This method terminates the process with the given exit status.
- The `System` trait now has the `raise` method.
    - This method sends a signal to the calling process.
- The `SystemEx` trait now has the `exit_or_raise` method.
    - This method terminates the current process with the given exit status,
      possibly sending a signal to kill the process.
- The `semantics::ExitStatus` struct now has the `READ_ERROR` constant.
    - This constant represents an exit status indicating an unrecoverable
      read error. Its value is 128.
- The `semantics::ExitStatus` struct now has the `to_signal` method.
    - This method converts the exit status to a signal name and number if
      applicable.
- The `system::FlexFuture` enum has been added.
    - This enum is returned by some `System` methods to allow optimizing
      the return value of the method.
- Private dependencies:
    - dyn-clone 1.0.19

### Changed

- The definition of `system::ChildProcessTask` is updated so that the `Output`
  type of the returned `Future` is now `std::convert::Infallible` instead of
  `()`.
- The return value of `System::execve` is now wrapped in a future.
- The methods of `System` that return a future now return `FlexFuture` instead
  of `Pin<Box<dyn Future>>`:
    - `System::exit`
    - `System::kill`
    - `System::raise`
- Public dependency versions:
    - Rust 1.85.0 → 1.86.0

### Fixed

- The `Env::ensure_foreground` method now correctly determines if the shell
  is in the same process group as the session leader. Previously, it
  incorrectly assumed that the shell was in the session leader's process
  group if the shell was in the foreground.

### Removed

- The `SystemEx` trait no longer has the `signal_number_from_exit_status` method.
    - This method has been moved in favor of `semantics::ExitStatus::to_signal`.
- The `semantics::ExitStatus` struct no longer has the `to_signal_number` method.
    - This method has been moved in favor of `semantics::ExitStatus::to_signal`.

## [0.6.0] - 2025-03-23

### Added

- The `Env` struct now implements `yash_syntax::decl_util::Glossary`.
- The `Env` struct now contains the `any` field of type `DataSet`.
    - The `DataSet` struct is defined in the newly added `any` module.
      It can be used to store arbitrary data.
- The `Env` struct now has the `wait_for_subshell_to_halt` method.
    - This method waits for the subshell to terminate or stop.
- The `Env` struct now has the `ensure_foreground` method.
    - This method ensures that the shell is in the foreground.
- The `System` trait now has the `get_sigaction` method.
    - This method returns the current signal handling configuration for a signal.
      This method does not modify anything, so it can be used with an immutable
      reference to the system.
- The `builtin::Builtin` struct now has the `is_declaration_utility` field.
- The `builtin::Builtin` struct now can be constructed with the associated
  function `new`.
- The `trap::Condition` enum now has the `iter` associated function.
    - Given a `SignalSystem` implementation, this function returns an iterator
      that yields all the conditions available in the system.
- The `trap::SignalSystem` trait now has the `get_disposition` method.
- The `Origin` enum has been added to the `trap` module.
    - This enum represents the origin of a configured trap.
- The `trap::TrapSet` struct now implements `Default`.
- The `trap::TrapSet` struct now has the `peek_state` method.
    - This method can be used to get the current state of a trap by accessing
      the underlying system if necessary. It reports the trap state that should
      be used in the output of the `trap` built-in.
- The `system::errno::Errno` struct now can be converted to and from the `Errno`
  type from the `errno` crate.
- The `SystemEx` trait now has the `signal_number_from_exit_status` method.
    - This method converts an exit status to a signal number if applicable.
- Private dependencies:
    - errno 0.3.10
    - libc 0.2.169

### Changed

- `Env::get_tty` now uses `system::OpenFlag::NoCtty` when opening the terminal
  device file.
- `System::getpwnam_dir` now takes a `&CStr` parameter instead of a `&str`.
- The `builtin::Builtin` struct is now `non_exhaustive`.
- The `subshell::Subshell::start` method no longer fails if `Env::get_tty` fails.
- The `origin` field of the `trap::TrapState` struct is now `trap::Origin`.
- The `TrapSet::get_state` method now returns a `TrapState` reference even if
  the current action was not set by the user.
- The `trap::Iter` iterator now yields
  `(&'a Condition, &'a TrapState, Option<&'a TrapState>)` instead of
  `(&'a Condition, Option<&'a TrapState>, Option<&'a TrapState>)`.
  It now yields the current state even if the current action was not set by the
  user.
- Public dependency versions:
    - Rust 1.82.0 → 1.85.0
    - yash-syntax 0.13.0 → 0.14.0
- Private dependency versions:
    - itertools 0.13.0 → 0.14.0
    - strum 0.26.2 → 0.27.0

### Removed

- The implementation of `From` for converting `errno::Errno` to and from
  `nix::errno::Errno`
- The `getopts_state` field from the `Env` struct
- The `builtin::getopts` module and its contents
  (the `GetoptsState` struct and the `Origin` enum)
- Private dependencies:
    - futures-util 0.3.31
    - nix 0.29.0

## [0.5.0] - 2024-12-14

### Changed

- Public dependency versions:
    - Rust 1.79.0 → 1.82.0
    - yash-syntax 0.12.0 → 0.13.0
- Private dependency versions:
    - futures-util 0.3.28 → 0.3.31
    - thiserror 1.0.47 → 2.0.4

## [0.4.0] - 2024-09-29

### Added

- `job::fmt::Accumulator`
    - This is a utility for formatting status reports of multiple jobs.
- `input::Reporter`
    - This `Input` decorator reports job status changes to the user.
- `input::IgnoreEof`
    - This `Input` decorator implements the behavior of the `ignoreeof` shell option.
- `system::virtual::FileBody::Terminal`
    - This is a new variant of `FileBody` that represents a terminal device.
- Private dependencies:
    - yash-executor 1.0.0

### Changed

- The child process created by `system::real::RealSystem::new_child_process`
  now uses a new executor instead of reusing the executor inherited from the
  parent process.
- `system::ChildProcessStarter` has been redefined as
  `Box<dyn FnOnce(&mut Env, ChildProcessTask) -> Pid>`. The function now
  directly returns the PID of the child process instead of a future that
  resolves to the PID.
- `system::virtual::FileBody` is now `non_exhaustive`.
- `system::virtual::VirtualSystem::isatty` now returns true for a file
  descriptor associated with `FileBody::Terminal`.
- `impl yash_syntax::input::Input` for `input::FdReader`, `input::Echo`,
  `input::IgnoreEof`, and `input::Reporter` now conforms to the new definition
  of the `next_line` method.
- Public dependency versions:
    - yash-syntax 0.11.0 → 0.12.0

### Removed

- The type parameter constraint `T: 'a` is removed from the declarations of
  `input::Echo<'a, 'b, T>` and `input::Reporter<'a, 'b, T>`.
- The redundant lifetime constraint `T: 'a` is removed from the implementations
  of `yash_syntax::input::Input` for `input::Echo<'a, 'b, T>` and
  `input::Reporter<'a, 'b, T>`.
- Private dependencies:
    - async-trait 0.1.73

## [0.3.0] - 2024-08-22

### Added

- This crate now builds on non-Unix platforms. However,
  `system::real::RealSystem` is only available on Unix platforms.
- The `OfdAccess`, `OpenFlag`, `FdFlag`, `Mode`, `RawMode`, `Uid`, `RawUid`,
  `Gid`, `RawGid`, `FileType`, `Stat`, and `SigmaskOp` types in the `system`
  module
- The `System` trait now has the `ofd_access`, `get_and_set_nonblocking`,
  `getuid`, `geteuid`, `getgid`, and `getegid` methods.
- `Mode` has been moved from `system::virtual` to `system` and now has constants
  with more human-friendly names, e.g., `USER_READ` and `GROUP_WRITE`.
- The `system::virtual::Inode` struct now has the `stat` method.
- The `system::virtual::FileBody` struct now has the `type` and `size` methods.
- The `system::virtual::Process` struct now has the getters/setters for the
  real/effective user/group IDs: `uid`, `set_uid`, `euid`, `set_euid`, `gid`,
  `set_gid`, `egid`, and `set_egid`.
- `system::virtual::VirtualSystem::open` now applies the process's umask to the
  mode argument.
- The `job::RawPid` type has been added to represent the contents of `job::Pid`.
- The `stack::Frame` enum now has the `InitFile` variant.
- The crate now re-exports `unix_path` as `path` and `unix_str` as `str`.
- Public dependencies:
    - enumset 1.1.2 (previously a private dependency)
    - unix_path 1.0.1
    - unix_str 1.0.0
- Private dependencies:
    - bitflags 2.6.0
    - nix 0.29.0 (with the "fs", "signal", and "user" features enabled)

### Changed

- `system::FdFlag` is no longer a re-export of `nix::fcntl::FdFlag`.
- `system::Mode` is no longer a re-export of `nix::sys::stat::Mode`.
- All APIs that handle `std::path::Path`, `std::path::PathBuf`, `std::ffi::OsStr`,
  and `std::ffi::OsString` now use `path::Path`, `path::PathBuf`, `str::OsStr`,
  and `str::OsString` instead.
    - `system::DirEntry::name`
    - `system::System::confstr_path`
    - `system::System::getcwd`
    - `system::System::getpwnam_dir`
    - `system::System::open_tmpfile`
    - `system::virtual::FileBody::Directory::files`
    - `system::virtual::FileBody::Symlink::target`
    - `system::virtual::FileSystem::get`
    - `system::virtual::FileSystem::save`
    - `system::virtual::Process::chdir`
    - `system::virtual::SystemState::home_dirs`
    - `system::virtual::SystemState::path`
    - `system::virtual::VirtualDir::new`
- `system::SignalHandling` has been renamed to `system::Disposition`.
- In the `system::virtual::Process` struct, the following methods have been
  renamed:
    - `signal_handling` → `disposition`
    - `set_signal_handling` → `set_disposition`
- In the `trap::SignalSystem` trait, the `set_signal_handling` method has been
  renamed to `set_disposition`.
- In the `trap::TrapSet` struct, the following methods have been renamed:
    - `enable_sigchld_handler` → `enable_internal_disposition_for_sigchld`
    - `enable_terminator_handlers` → `enable_internal_dispositions_for_terminators`
    - `enable_stopper_handlers` → `enable_internal_dispositions_for_stoppers`
    - `disable_terminator_handlers` → `disable_internal_dispositions_for_terminators`
    - `disable_stopper_handlers` → `disable_internal_dispositions_for_stoppers`
    - `disable_internal_handlers` → `disable_internal_dispositions`
- The `fstat` and `fstatat` methods of `system::System` now return a `Stat`
  instead of a `nix::sys::stat::FileStat`.
- The `system::System::fstatat` method now takes a `follow_symlinks: bool`
  parameter instead of an `AtFlags` parameter.
- The `system::System::open` method has been redefined to take `OfdAccess` and
  `OpenFlag` parameters instead of `nix::fcntl::OFlag`.
- The `system::System::isatty` method now returns a `bool` instead of a
  `system::Result<bool>`.
- The `system::System::umask` method now takes and returns a value of the new
  `system::Mode` type.
- The `system::System::sigmask` method now takes a `SigmaskOp` parameter instead
  of a `nix::sys::signal::SigmaskHow` parameter.
- The `system::System::select` method now takes `Vec<io::Fd>` parameters instead
  of `fd_set::FdSet` parameters. It also takes a `Duration` instead of a
  `nix::sys::time::TimeSpec` for the optional timeout parameter.
- The `dup`, `fcntl_getfl`, and `fcntl_setfl` methods of `system::System` now
  operate on an `EnumSet<FdFlag>` parameter instead of an `nix::fcntl::FdFlag`
  parameter.
- The `getrlimit` and `setrlimit` methods of `system::System` now returns an
  error of type `system::Errno` instead of `std::io::Error`.
- In the `system::resource` module:
    - The `rlim_t` type has been renamed to `Limit`.
    - The `RLIM_INFINITY` constant has been renamed to `INFINITY`.
- The `flags: enumset::EnumSet<FdFlag>` field of
  `yash_env::system::virtual::FdBody` has replaced
  the `flag: nix::fcntl::FdFlag` field.
- The `system::virtual::INode` struct has been renamed to `Inode`.
- The `system::virtual::OpenFileDescription::i_node` method has been renamed to
  `inode` and now returns a reference to `Rc<RefCell<Inode>>` rather than a
  clone of it.
- The `system::virtual::OpenFileDescription::seek` method now takes a
  `std::io::SeekFrom` parameter instead of an offset and whence pair.
- The `system::virtual::VirtualSystem::select` method now treats as ready file
  descriptors that are contained in `readers` but not readable, or in `writers`
  but not writable. Previously, the method returned an `EBADF` error in these
  cases.
- Public dependency versions:
    - Rust 1.77.0 → 1.79.0
    - yash-syntax 0.10.0 → 0.11.0

### Deprecated

- `system::virtual::Mode` in favor of `system::Mode`

### Removed

- The `system` module no longer reexports `nix::fcntl::AtFlags`,
  `nix::fcntl::OFlag`, `nix::sys::stat::FileStat`, `nix::sys::stat::SFlag`,
  `nix::sys::signal::SigmaskHow`, and `nix::sys::time::TimeSpec`.
- The `fcntl_getfl` and `fcntl_setfl` methods from the `System` trait
- The `system::Errno` struct's `last` and `clear` methods are no longer public.
- The `system::resource::Resource::as_raw_type` method is no longer public.
- All the fields of the `system::virtual::OpenFileDescription` struct are now
  private.
- The `system::fd_set` module
- `impl TryFrom<semantics::ExitStatus> for nix::sys::signal::Signal`
- `impl From<job::Pid> for nix::unistd::Pid`
- `impl From<nix::unistd::Pid> for job::Pid`
- `impl From<system::resource::LimitPair> for nix::libc::rlimit`
- `impl From<nix::libc::rlimit> for system::resource::LimitPair`
- Public dependencies:
    - nix 0.27.0 (now a private dependency with the "fs", "signal" and "user"
      features enabled)

## [0.2.1] - 2024-07-12

### Added

- `Env::is_interactive`
- `impl yash_system::alias::Glossary for Env`
- `input::Echo`
    - This is a decorator of `Input` that implements the behavior of the verbose shell option.
- `input::FdReader` is now marked `#[must_use]`.
- `variable::VariableSet::get_scalar`
    - This is a convenience method that returns a scalar variable as a `Cow<str>`.
- Variable name constants in the `variable` module:
  `CDPATH`, `ENV`, `HOME`, `IFS`, `LINENO`, `OLDPWD`, `OPTARG`, `OPTIND`,
  `PATH`, `PPID`, `PS1`, `PS2`, `PS4`, `PWD`
- Variable initial value constants in the `variable` module:
  `IFS_INITIAL_VALUE`, `OPTIND_INITIAL_VALUE`, `PS1_INITIAL_VALUE_NON_ROOT`,
  `PS1_INITIAL_VALUE_ROOT`, `PS2_INITIAL_VALUE`, `PS4_INITIAL_VALUE`
- `impl System for &SharedSystem` and `impl trap::SignalSystem for &SharedSystem`
    - This allows `SharedSystem` to be used as a system behind a non-mutable reference.

### Changed

- Public dependency versions:
    - Rust 1.70.0 → 1.77.0
    - yash-syntax 0.9.0 → 0.10.0
- Private dependency versions:
    - annotate-snippets 0.10.0 → 0.11.4
    - itertools 0.11.0 → 0.13.0
- All inherent methods of `SharedSystem` now take `&self` instead of `&mut self`:
    - `SharedSystem::read_async`
    - `SharedSystem::write_all`
    - `SharedSystem::print_error`

### Deprecated

- `input::FdReader::set_echo` in favor of `input::Echo`

### Fixed

- `stack::Stack::loop_count` no longer counts loops below a `Frame::Trap(_)` frame.
- Possible undefined behavior in `RealSystem::times`

## [0.2.0] - 2024-06-09

### Added

- `Env::errexit_is_applicable`
- `System::shell_path`
- `System::{validate_signal, signal_number_from_name}`
- `SystemEx::signal_name_from_number`
- `SystemEx::fd_is_pipe`
- `SystemEx::set_blocking`
- `job::ProcessResult`
- `job::ProcessResult::{exited, is_stopped}`
- `impl From<job::ProcessResult> for ExitStatus`
- `job::ProcessState::Halted`
- `job::ProcessState::{stopped, exited, is_stopped}`
- `impl Hash for job::fmt::Marker`
- `job::fmt::State`
- `impl From<trap::Condition> for stack::Frame`
- `signal::{Number, RawNumber, Name, NameIter, UnknownNameError}`
- `trap::SignalSystem::signal_name_from_number`
- `trap::SignalSystem::signal_number_from_name`
- `ExitStatus::to_signal_number`
- Private dependencies
    - strum 0.26.2

### Changed

- Public dependency versions
    - yash-syntax 0.8.0 → 0.9.0
- `stack::Frame` is now `non_exhaustive`.
- `job::fmt::Report` has been totally rewritten.
- `system::virtual::FileSystem::get` now fails with `EACCES` when search
  permission is denied for any directory component of the path.
- `job::ProcessResult::{Stopped, Signaled}` now have associated values of type
  `signal::Number` instead of `trap::Signal`.
- The following methods now operate on `signal::Number` instead of `trap::Signal`:
    - `Env::wait_for_signal`
    - `Env::wait_for_signals`
    - `job::ProcessState::stopped`
    - `system::System::caught_signals`
    - `system::System::kill`
    - `system::System::sigaction`
    - `system::System::sigmask`
    - `system::System::select`
    - `system::virtual::Process::blocked_signals`
    - `system::virtual::Process::pending_signals`
    - `system::virtual::Process::block_signals`
    - `system::virtual::Process::signal_handling`
    - `system::virtual::Process::set_signal_handling`
    - `trap::TrapSet::catch_signal`
    - `trap::TrapSet::take_caught_signal`
    - `trap::TrapSet::take_signal_if_caught`
- `system::System::sigmask` now takes three parameters:
    1. `&mut self,`
    2. `op: Option<(SigmaskHow, &[signal::Number])>,`
    3. `old_mask: Option<&mut Vec<signal::Number>>,`
- `system::virtual::SignalEffect::of` now takes a `signal::Number` parameter
  instead of a `trap::Signal`. This function is now `const`.
- The type parameter constraint for `subshell::Subshell` is now
  `F: for<'a> FnOnce(&'a mut Env, Option<JobControl>) -> Pin<Box<dyn Future<Output = ()> + 'a>> + 'static`.
  The `Output` type of the returned future has been changed from
  `semantics::Result` to `()`.

### Removed

- `job::ProcessState::{Exited, Signaled, Stopped}` in favor of `job::ProcessResult`
- `job::ProcessState::{from_wait_status, to_wait_status}`
- `impl std::fmt::Display for job::ProcessResult`
- `impl std::fmt::Display for job::ProcessState`
- `impl From<Signal> for ExitStatus`
- `semantics::apply_errexit`
- `trap::Signal`
- `trap::ParseConditionError`

### Fixed

- `RealSystem::open_tmpfile` no longer returns a file descriptor with the
  `O_CLOEXEC` flag set.
- `<RealSystem as System>::is_executable_file` now uses `faccessat` with
  `AT_EACCESS` instead of `access` to check execute permission (except on
  Redox).

## [0.1.0] - 2024-04-13

### Added

- Initial implementation of the `yash-env` crate

[0.19.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.19.0
[0.18.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.18.0
[0.17.3]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.17.3
[0.17.2]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.17.2
[0.17.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.17.1
[0.17.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.17.0
[0.16.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.16.1
[0.16.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.16.0
[0.15.5]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.15.5
[0.15.4]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.15.4
[0.15.3]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.15.3
[0.15.2]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.15.2
[0.15.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.15.1
[0.15.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.15.0
[0.14.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.14.0
[0.13.2]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.13.2
[0.13.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.13.1
[0.13.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.13.0
[0.12.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.12.1
[0.12.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.12.0
[0.11.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.11.0
[0.10.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.10.1
[0.10.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.10.0
[0.9.2]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.9.2
[0.9.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.9.1
[0.9.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.9.0
[0.8.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.8.1
[0.8.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.8.0
[0.7.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.7.1
[0.7.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.7.0
[0.6.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.6.0
[0.5.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.5.0
[0.4.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.4.0
[0.3.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.3.0
[0.2.1]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.2.1
[0.2.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.2.0
[0.1.0]: https://github.com/magicant/yash-rs/releases/tag/yash-env-0.1.0
