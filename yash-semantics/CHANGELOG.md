# Changelog

All notable changes to `yash-semantics` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the major version is `0`, Cargo's [SemVer compatibility
guidelines](https://doc.rust-lang.org/cargo/reference/semver.html#change-categories)
apply: in a `0.y.z` version, a breaking change bumps the minor version `y`, and
a backward-compatible change bumps the patch version `z`.

Terminology: A _public dependency_ is one that’s exposed through this crate’s
public API (e.g., re-exported types).
A _private dependency_ is used internally and not visible to downstream users.

## [0.23.0] - Unreleased

### Changed

- Command substitution expansion now immediately reports status changes of owned
  background jobs while waiting for output and termination when
  `Env::notifies_job_status` is true.
- Interruptible built-in execution now prioritizes a ready default-action
  `SIGINT` before polling the built-in future so ready input is not consumed
  before interrupting.
- `interactive_read_eval_loop` now calls `Lexer::reset` instead of
  `Lexer::flush` when recovering from a syntax error or interrupt, clearing
  end-of-input and input-error states so reading can continue (for example,
  after an incomplete command ended by EOF).
- `interactive_read_eval_loop` now recovers from `std::io::ErrorKind::Interrupted`
  input errors without printing an error message or changing `env.exit_status`.
- Public dependency versions:
    - yash-env 0.18.0 → 0.19.0
    - yash-syntax 0.26.0 → 0.27.0

## [0.22.0] - 2026-12-27

### Added

- Execution semantics for `yash_syntax::syntax::CompoundCommand::DoubleBracket`
  (`[[ ... ]]`).

### Changed

- `Runtime` now additionally requires `yash_env::system::Access`,
  `yash_env::system::GetUid`, and `yash_env::system::regex::Match`.
- Public dependency versions:
    - yash-arith 0.3.0 → 0.3.1
    - yash-env 0.17.0 → 0.18.0
    - yash-syntax 0.25.0 → 0.26.0

## [0.21.0] - 2026-09-06

### Changed

- Public dependency versions:
    - yash-env 0.16.0 → 0.17.0
    - yash-syntax 0.24.0 → 0.25.0

## [0.20.0] - 2026-07-31

### Changed

- Executing an elective or extension built-in in a simple command now fails
  with an error and exit status 126 when the `Portable` option is on. The
  redirections and assignments in the simple command are still performed
  before the error is reported. This also applies to a special built-in
  invoked under a name POSIX does not define as a special built-in name (for
  example, `source`, a non-standard alias for the `.` built-in); `.` itself is
  unaffected.
- Public dependency versions:
    - yash-env 0.15.4 → 0.16.0
    - yash-syntax 0.23.0 → 0.24.0

## [0.19.0] - 2026-07-16

### Added

- `expansion::initial::arith::ArithError::NonPortableIncrementDecrement`,
  which arithmetic expansion now returns when the `portable` shell option is
  enabled and the expression contains an increment or decrement operator.
- `expansion::initial::arith::ArithError::Unrecognized`, which preserves the
  message from an arithmetic error that `yash-semantics` does not recognize.

### Changed

- `expansion::initial::ArithError` is now `non_exhaustive`.
- Public dependency versions:
    - yash-arith 0.2.3 → 0.3.0

## [0.18.1] - 2026-07-12

### Changed

- Public dependency versions:
    - yash-env 0.15.3 → 0.15.4
- Private dependency versions:
    - itertools 0.14.0 → 0.15.0

## [0.18.0] - 2026-07-09

### Changed

- The read-eval loop now sets the lexer's parsing mode
  (`yash_syntax::parser::lex::Lexer::set_mode`) from the current shell options
  before parsing each command line, so that options affecting the accepted
  syntax take effect on subsequent input.
- Public dependency versions:
    - yash-env 0.15.0 → 0.15.3
    - yash-syntax 0.22.0 → 0.23.0

## [0.17.0] - 2026-06-11

### Added

- `expansion::ErrorCause::Interrupted` is a new variant that represents a
  command substitution or pathname expansion being interrupted by `SIGINT`.
  When this error is handled (via the `Handle` trait), it returns
  `Break(Divert::Interrupt(Some(exit_status)))` without printing an error
  message.
- `expansion::glob::Interrupted` is a new type indicating that pathname
  expansion was interrupted by `SIGINT`. It is yielded as `Err(Interrupted)`
  by the `expansion::glob::Glob` iterator when a SIGINT signal is received
  while scanning directories in an interactive shell with the default `SIGINT`
  disposition.
- Private dependency:
    - futures-util 0.3.31

### Changed

- The `trap::run_traps_for_caught_signals` function now checks for a caught
  SIGINT signal and interrupts the current command with SIGINT if the signal is
  caught and the disposition of SIGINT is default. This behavior is not
  specified in POSIX, but it is a common behavior of interactive shells.
- Executing an external utility, subshell, pipeline, redirection, or command
  substitution in an interactive shell with the default `SIGINT` disposition
  now interrupts the shell (returns `Break(Divert::Interrupt(...))`) when the
  child process is killed by `SIGINT`. This complements the behavior of
  `trap::run_traps_for_caught_signals`. This affects the following items:
    - `impl command::Command for yash_syntax::syntax::SimpleCommand`
    - `impl command::Command for yash_syntax::syntax::Pipeline`
    - `impl command::Command for yash_syntax::syntax::CompoundCommand`
    - `impl expansion::initial::Expand for yash_syntax::syntax::TextUnit` (as
      well as for other syntax types that contain `TextUnit` such as `WordUnit`)
- Executing a built-in utility in an interactive shell now interrupts the shell
  (returns `Break(Divert::Interrupt(...))`) when SIGINT is caught while the
  built-in is running and the built-in's `handles_signals_internally` field is
  `false`. SIGINT is detected concurrently with the built-in's execution: the
  built-in's future is dropped if SIGINT arrives before the built-in finishes.
  This affects `impl command::Command for yash_syntax::syntax::SimpleCommand`.
- The `Runtime` trait now requires `Clone` as a supertrait.
- The `expansion::ErrorCause` enum is now `non_exhaustive`.
- `expansion::glob::glob` now additionally requires
  `S: yash_env::system::concurrency::WaitForSignals + yash_env::system::concurrency::Select + yash_env::system::Signals`,
  and `expansion::glob::Glob<'_, S>` now implements
  `Iterator<Item = Result<expansion::glob::Field, expansion::glob::Interrupted>>`
  instead of `Iterator<Item = expansion::glob::Field>`.
  The iterator yields `Err(Interrupted)` when a SIGINT is caught during
  directory scanning in an interactive shell with the default SIGINT disposition.
- Public dependency versions:
    - Rust 1.87.0 → 1.96.0
    - yash-env 0.14.0 → 0.15.0
    - yash-syntax 0.21.0 → 0.22.0

### Deprecated

- The `job::add_job_if_suspended` re-export has been deprecated following the
  deprecation of `yash_env::job::add_job_if_suspended`. Use
  `yash_env::job::handle_job_status` instead.

## [0.16.0] - 2026-05-23

### Changed

- The `Runtime` trait now requires the `yash_env::system::concurrency::ReadAll`,
  `yash_env::system::concurrency::Select`,
  `yash_env::job::RunBlocking`,
  `yash_env::job::RunUnblocking`,
  `yash_env::subshell::BlockSignals`,
  `yash_env::system::concurrency::WaitForSignals`,
  `yash_env::system::concurrency::WriteAll`, and
  `yash_env::trap::SignalSystem`
  traits as supertraits, and no longer requires the
  `yash_env::system::CaughtSignals`, `yash_env::system::Select`, and
  `yash_env::system::Write`, `yash_env::system::Sigaction`, and
  `yash_env::system::Sigmask` traits. The blanket implementation of `Runtime`
  has been adjusted accordingly.
- The type parameter bound
  `S: yash_env::subshell::BlockSignals + yash_env::job::RunBlocking + yash_env::job::RunUnblocking + yash_env::system::concurrency::WaitForSignals + yash_env::system::concurrency::WriteAll + yash_env::trap::SignalSystem`
  has been added to `command::simple_command::start_external_utility_in_subshell_and_wait`.
- The implementation of the `Handle` trait for `yash_syntax::parser::Error`,
  `expansion::Error`, and `redir::Error` now requires the trait bounds
  `S: yash_env::system::concurrency::WriteAll + yash_env::system::Isatty`
  instead of
  `S: yash_env::system::Fcntl + yash_env::system::Write + yash_env::system::Isatty`.
- Public dependency versions:
    - yash-env 0.13.0 → 0.14.0
    - yash-syntax 0.20.0 → 0.21.0

## [0.15.0] - 2026-04-29

### Changed

- Public dependency versions:
    - yash-arith 0.2.1 → 0.2.3
    - yash-env 0.12.0 → 0.13.0
    - yash-syntax 0.19.0 → 0.20.0

## [0.14.0] - 2026-02-04

### Changed

- Public dependency versions:
    - yash-env 0.11.0 → 0.12.0
    - yash-syntax 0.18.0 → 0.19.0

## [0.13.0] - 2026-01-16

### Added

- The `Runtime` trait has been added to represent the system capabilities
  required for executing shell commands.

### Changed

- Public dependency versions:
    - Rust 1.86.0 → 1.87.0
    - yash-env 0.10.0 → 0.11.0
    - yash-syntax 0.17.0 → 0.18.0
- Many types and functions now take type parameters representing the required
  system interface due to the introduction of the type parameter to `Env` in
  the `yash-env` crate.
- The `env_prep_hook` parameter in the
  `command::simple_command::execute_function_body` function no longer requires
  the static lifetime for the returned future.

### Removed

- The re-export of `yash_env::semantics::command::search` as `command_search`
  has been removed. Users should import it from `yash_env` directly or use
  the `command::search` module in this crate.
- The deprecated `ReadEvalLoop` struct has been removed.

## [0.12.0] - 2025-11-26

### Added

- `command::search`: Re-export of the `yash_env::semantics::command::search` module

### Changed

- Public dependency versions:
    - yash-env 0.9.2 → 0.10.0
    - yash-syntax 0.16.0 → 0.17.0

### Removed

- The following items depending on deprecated pretty-printing APIs have been
  removed:
    - `impl yash_env::source::pretty::MessageBase for expansion::Error`
    - `impl yash_env::source::pretty::MessageBase for redir::Error`

### Deprecated

- The re-export of `yash_env::semantics::command::search` as `command_search`
  has been deprecated. Users should import it from `yash_env` directly or use
  the `command::search` module in this crate.

## [0.11.0] - 2025-11-07

### Changed

- The `command::simple_command::replace_current_process` function is now defined
  in the `yash_env::semantics::command` module and re-exported in this crate.
    - The third argument of this function has been changed from
      `args: Vec<CString>` to `args: Vec<Field>`. This allows passing the
      command arguments without converting them to C strings first.
    - This function no longer prints an error message when it fails to execute
      an external utility. Instead, it returns a `ReplaceCurrentProcessError`
      containing the path of the utility and the error number.
    - The fourth argument `location: Location` has been removed since it is no
      longer needed for error reporting.
- The fourth argument of `command::simple_command::execute_function_body` has
  been changed from `modifier: impl FnOnce(&mut Env)` to
  `env_prep_hook: Option<fn(&mut Env) -> Pin<Box<dyn Future<Output = ()>>>>`.
    - This allows asynchronous preparation of the environment before executing
      the function body.
    - The function no longer takes the type parameter `F` for the environment
      preparation hook.
- The following modules are no longer defined in this crate and are
  re-exported from `yash-env` instead:
    - `command_search`
    - `expansion::attr`
    - `expansion::attr_strip`
    - `expansion::quote_removal`
    - `expansion::split`
    - `job::add_job_if_suspended`
- `expansion::split::Ifs`'s `new` and `empty` functions are now marked with
  the `must_use` attribute.
- Public dependency versions:
    - yash-env 0.9.0 → 0.9.2

### Deprecated

- The `to_c_strings` function in the `command::simple_command` module has been
  deprecated because it does not handle null bytes in field values. If a field
  contains a null byte, the field is simply skipped, which may lead to unexpected
  behavior. Users are encouraged to implement their own conversion that handles
  null bytes appropriately.

## [0.10.1] - 2025-10-16

### Changed

- `xtrace::XTrace::finish` now returns an empty string when called while `PS4`
  is being expanded inside this function. This prevents infinite recursion when
  `PS4` contains a command substitution that causes the function to be called again.

## [0.10.0] - 2025-10-13

### Changed

- Public dependency versions:
    - yash-env 0.8.1 → 0.9.0
    - yash-syntax 0.15.2 → 0.16.0

## [0.9.0] - 2025-09-23

### Added

- Support for the `pipefail` shell option in pipeline execution
    - When this option is enabled, the exit status of a pipeline reflects the
      failure of any command in the pipeline, not just the last command.
    - This is implemented in
      `impl command::Command for yash_syntax::syntax::Pipeline`.
- The `redir::ErrorCause` enum now has the `UnsupportedPipeRedirection` and
  `UnsupportedHereString` variants to indicate the use of unsupported pipe
  redirections (`>>|`) and here-string redirections (`<<<`), respectively.
    - These variants are returned by `redir::RedirGuard::perform_redir`
      when such redirections are encountered.
- `impl command_search::ClassifyEnv for yash_env::Env`

### Changed

- The special parameter `!` is now considered unset if no asynchronous command
  has been executed, that is, if `JobList::last_async_pid()` is zero.
    - This change is observed in the results of the `expand` method of
      `impl expansion::initial::Expand for yash_syntax::syntax::TextUnit`.
- The `command_search::search` function now requires both the `ClassifyEnv` and
  `PathEnv` traits instead of the `SearchEnv` trait for the `env` argument.
- The type of `command_search::Target::Builtin::path` has been changed from
  `Option<CString>` to `CString`. This field is now an empty string for
  built-in types other than `Substitutive`.
- The `classify`, `search`, and `search_path` functions in the `command_search`
  module are now `must_use`.
- `redir::ErrorCause` is now `non_exhaustive`.
- Public dependency versions:
    - yash-env 0.8.0 → 0.8.1
    - yash-syntax 0.15.1 → 0.15.2

### Removed

- The `command_search::SearchEnv` trait has been removed. The `ClassifyEnv` and
  `PathEnv` traits should be used instead.
    - `impl SearchEnv for yash_env::Env` has been replaced with
      `impl ClassifyEnv for yash_env::Env`.
    - `impl<E: SearchEnv> ClassifyEnv for E` has been removed. Implementations
      of `SearchEnv` should be changed to implement `ClassifyEnv` instead.

## [0.8.1] - 2025-09-20

### Added

- The `command_search::classify` function has been added to classify a command
  name without searching for an external utility.
    - This function is used in the execution of a simple command
      (`impl command::Command for yash_syntax::syntax::SimpleCommand`) to classify
      the command name before performing redirections and variable assignments
      without redundant searching for an external utility.
- The `command_search::ClassifyEnv` trait has been added to provide the
  environment required by the `command_search::classify` function.
    - This trait is a subset of the `command_search::SearchEnv` trait.
- Private dependencies:
    - either 1.9.0

### Changed

- Public dependency versions:
    - yash-syntax 0.15.0 → 0.15.1

### Removed

- Private dependencies:
    - assert_matches 1.5.0

### Fixed

- The execution of a simple command
  (`impl command::Command for yash_syntax::syntax::SimpleCommand`)
  now searches for the external utility in the `PATH` after performing variable
  assignments, as specified in POSIX.1-2024. Previously, it would search for the
  utility before performing the redirections and assignments, which could lead
  to incorrect behavior if the assignments modified the `PATH` variable.

## [0.8.0] - 2025-05-11

### Changed

- When a tilde expansion produces a directory name that ends with a slash and
  the expansion is followed by a slash, the trailing slash in the directory name
  is now removed to maintain the correct number of slashes.
    - This is done by removing the trailing slash from the directory name in
      `impl expansion::initial::Expand for WordUnit`. This is done only if the
      `followed_by_slash` flag is set to `true` in the tilde expansion
      (`WordUnit::Tilde`).
- Public dependency versions:
    - yash-env 0.7.1 → 0.8.0
    - yash-syntax 0.14.1 → 0.15.0

## [0.7.1] - 2025-05-03

### Changed

- When a field is made up of a single tilde expansion that expands to an empty
  string, the expanded field is no longer removed from the command line.
    - This is done by producing a dummy quote in the tilde expansion
      (`impl expansion::initial::Expand for WordUnit`).
- Public dependency versions:
    - yash-env 0.7.0 → 0.7.1
    - yash-syntax 0.14.0 → 0.14.1

## [0.7.0] - 2025-04-26

### Changed

- In pathname expansion (`expansion::glob`), pathname component patterns no
  longer expand to the filename `.` or `..`.
- When a value is assigned to a variable in an expansion of the form
  `${name=word}` or `${name:=word}`, the resulting expansion is now the value of
  the variable after the assignment, rather than the expansion of `word`.
    - In `impl expansion::initial::Expand for TextUnit`, the `expand` method now
      returns the value of the variable after the assignment instead of the
      expansion of `word`. All characters in the result now have the `is_quoted`
      flag set to `false`, so they will be subject to field splitting and
      pathname expansion even if they were quoted in the original `word`.
- When an asynchronous command is executed
  (`impl command::Command for yash_syntax::syntax::Item`) in an interactive
  shell (`yash_env::Env::is_interactive`), the job number and the process ID are
  now printed to the standard error, as required by POSIX.1-2024.
- When an asynchronous command is executed
  (`impl command::Command for yash_syntax::syntax::Item`), the job representing
  the command now has the `yash_env::job::Job::state_changed` flag set to
  `false` to avoid re-reporting the job state change before the next prompt.
- The execution of a pipeline
  (`impl command::Command for yash_syntax::syntax::Pipeline`)
  no longer calls `yash_env::system::SystemEx::tcsetpgrp_without_block` before
  starting the pipeline even if job control is enabled. Previously, it would
  call this function to make sure that the shell is in the foreground process
  group before creating a new process group for the pipeline. Now, this
  operation is not performed as the shell is expected to already be in the
  foreground process group when executing a pipeline.
- The shell now returns an exit status of 128 on an I/O error in the parser
  except when the error location is in a script read by the `.` built-in.
    - In `impl Handle for yash_syntax::parser::Error`, the `handle` method now
      returns `yash_env::semantics::ExitStatus::READ_ERROR` instead of
      `yash_env::semantics::ExitStatus::ERROR` if the error cause is an I/O
      error and the error location is not
      `yash_syntax::source::Source::DotScript`.
- Public dependency versions:
    - Rust 1.85.0 → 1.86.0
    - yash-env 0.6.0 → 0.7.0

## [0.6.0] - 2025-03-23

### Added

- Added the `expand_word_multiple` and `expand_word_with_mode` functions to the
  `expansion` module.
- Added the `job` module, which contains the `add_job_if_suspended` utility
  function.

### Changed

- The execution of a simple command
  (`impl command::Command for yash_syntax::syntax::SimpleCommand`)
  now honors the `ExpansionMode` specified for the words in the command.
- The `command::simple_command::start_external_utility_in_subshell_and_wait`
  function now returns `Result<ExitStatus>` instead of `ExitStatus`.
- When a foreground job is suspended in an interactive shell, the shell now
  discards any remaining commands in the current command line and prompts for
  the next command line.
- Public dependency versions:
    - Rust 1.82.0 → 1.85.0
    - yash-env 0.5.0 → 0.6.0
    - yash-syntax 0.13.0 → 0.14.0
- Private dependency versions:
    - itertools 0.13.0 → 0.14.0

## [0.5.0] - 2024-12-14

### Changed

- `<yash_syntax::syntax::CompoundCommand as command::Command>::execute` now
  honors the `CaseContinuation` specified for the executed case item.
- `<yash_syntax::syntax::WordUnit as expansion::Expand>::expand` now supports
  expanding dollar-single-quotes.
- Public dependency versions:
    - Rust 1.79.0 → 1.82.0
    - yash-env 0.4.0 → 0.5.0
    - yash-syntax 0.12.0 → 0.13.0
- Private dependency versions:
    - thiserror 1.0.47 → 2.0.4

### Fixed

- The `interactive_read_eval_loop` function now flushes the lexer on recovery
  from a syntax error, so that the next line is read in a fresh state.
  Previously, the lexer would continue from the next token after the error,
  confusingly parsing the rest of the line before reading the next line.

## [0.4.0] - 2024-09-29

### Added

- This crate now builds on non-Unix platforms.
- `interactive_read_eval_loop`
    - This function is an extension of the `read_eval_loop` function for
      interactive shells.
- Error types in the `expansion` module (some of which are reexported in the
  `assign` module) have been extended for more informative error messages:
    - The `ErrorCause::footer` method has been added.
    - The `Error` struct now has non-default implementation of the
      `MessageBase::footers` method.
    - The `AssignReadOnlyError` struct now has a `vacancy: Option<Vacancy>`
      field.
    - The `initial::VacantError` struct now has a `param: Param` field.
    - The `initial::NonassignableErrorCause` enum is a successor to the previous
      `NonassignableError` enum. The new `NotVariable` variant has a `param:
      Param` field.
- Private dependencies:
    - enumset 1.1.2

### Changed

- Error types in the `expansion` module (some of which are reexported in the
  `assign` module) have been extended for more informative error messages:
    - The `ErrorCause::UnsetParameter` variant now has a `param: Param` field.
    - The `message` and `label` methods of `ErrorCause` return more informative
      messages for the `UnsetParameter` and `VacantExpansion` variants.
    - The `expansion::initial::NonassignableError` enum has been replaced with a
      struct of the same name so that it can have a `Vacancy` field.
    - The `MessageBase::additional_annotations` method implementation for the
      `Error` struct has been extended to produce more annotations for errors
      with `Vacancy` information.
- The pipeline execution now ignores the `noexec` option in interactive shells.
    - Previously, the `<yash_syntax::syntax::Pipeline as
      command::Command>::execute` method skipped the execution of the pipeline
      if the `Exec` shell option was off. Now, it skips the execution only if
      the `Exec` and `Interactive` shell options are both off.
- Public dependency versions:
    - Rust 1.77.0 → 1.79.0
    - yash-env 0.2.0 → 0.4.0
    - yash-syntax 0.10.0 → 0.12.0

## [0.3.0] - 2024-07-13

### Added

- `read_eval_loop`
    - This function replaces the `ReadEvalLoop` struct and its methods.
      It supports the `yash_env::input::Echo` decorator by taking a
      `&RefCell<&mut Env>`.
- `ReadEvalLoop` now has the `must_use` attribute.

### Changed

- Public dependency versions:
    - Rust 1.75.0 → 1.77.0
    - yash-syntax 0.9.0 → 0.10.0
- Private dependency versions:
    - itertools 0.11.0 → 0.13.0

### Deprecated

- `ReadEvalLoop::set_verbose` in favor of `yash_env::input::Echo`

### Removed

- Private dependencies:
    - futures-util 0.3.28

### Fixed

- Small performance improvements

## [0.2.0] - 2024-06-09

### Added

- Support for the `ErrExit` shell option in multi-command pipelines

### Changed

- Public dependency versions
    - yash-env 0.1.0 → 0.2.0
    - yash-syntax 0.8.0 → 0.9.0
- In the `expansion::initial` module:
    - `ValueState` was renamed to `Vacancy`.
    - `EmptyError` was renamed to `VacantError`.
    - `EmptyError::state` was renamed to `VacantError::vacancy`.
- `expansion::ErrorCause::EmptyExpansion` was renamed to `expansion::ErrorCause::VacantExpansion`.
- `<expansion::Error as handle::Handle>::handle` now returns `Divert::Exit`
  instead of `Divert::Interrupt` when the `ErrExit` shell option is applicable.
- `expansion::glob::glob` no longer requires search permission for the parent
  directory of the last pathname component in the pattern when the last
  component contains a pattern character.
- `<yash_syntax::syntax::FunctionDefinition as command::Command>::execute` now
  prints its error message in prettier format.
- `command::simple_command::replace_current_process` now uses `System::shell_path`
  to find the shell executable when it needs to fall back to the shell.
- `trap::run_trap_if_caught` now takes a `yash_env::signal::Number` argument
  instead of a `yash_env::trap::Signal`.

### Fixed

- A `for` loop without any words after `in` now correctly returns an exit status
  of `0` rather than keeping the previous exit status.
- `<TextUnit as Expand>::expand` now correctly expands an unset parameter with a
  switch to an empty string regardless of the `Unset` shell option. Previously,
  it would expand to an empty string only if the `Unset` shell option was on.
- The parameter expansion of an unset variable with a `Length` modifier now
  correctly expands to `0` rather than an empty string.
- `expansion::glob::glob` now handles backslash escapes in glob patterns
  correctly.
- `trap::run_traps_for_caught_signals`, `trap::run_trap_if_caught`, and
  `trap::run_exit_trap` now propagate the exit status of the executed trap
  action if it is interrupted by a shell error raising `Divert::Interrupt(_)`.
- `trap::run_exit_trap` is now called on the exit of a subshell that is running
  a command substitution, an asynchronous and-or list, or a job-controlled
  pipeline.

## [0.1.0] - 2024-04-13

### Added

- Initial implementation of the `yash-semantics` crate

[0.23.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.23.0
[0.22.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.22.0
[0.21.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.21.0
[0.20.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.20.0
[0.19.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.19.0
[0.18.1]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.18.1
[0.18.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.18.0
[0.17.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.17.0
[0.16.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.16.0
[0.15.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.15.0
[0.14.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.14.0
[0.13.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.13.0
[0.12.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.12.0
[0.11.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.11.0
[0.10.1]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.10.1
[0.10.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.10.0
[0.9.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.9.0
[0.8.1]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.8.1
[0.8.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.8.0
[0.7.1]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.7.1
[0.7.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.7.0
[0.6.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.6.0
[0.5.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.5.0
[0.4.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.4.0
[0.3.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.3.0
[0.2.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.2.0
[0.1.0]: https://github.com/magicant/yash-rs/releases/tag/yash-semantics-0.1.0
