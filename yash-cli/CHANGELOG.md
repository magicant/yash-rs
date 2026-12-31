# Changelog

All notable changes to the shell are documented in this file.

This file lists changes to the shell executable as a whole. Changes to the
implementing library crate are not documented since it is not intended to be
used by other programs.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [3.9.1] - Unreleased

### Added

- In an interactive shell with job control and the `notify` (`-b`) option
  enabled, background job status changes are now reported immediately while
  waiting for a command line at a prompt (followed by re-printing the prompt),
  while waiting for a foreground job or command substitution, and while waiting
  in the `fg`, `read`, and `wait` built-ins.

### Changed

- In an interactive shell without a `SIGINT` trap, receiving `SIGINT` while
  waiting for a command line now immediately discards the current command line
  and returns to the main prompt without changing `$?`.
- In an interactive shell, reaching EOF in the middle of an incomplete command
  now returns to the prompt after reporting the syntax error instead of exiting
  the shell.

### Fixed

- The `wait` built-in without operands no longer discards the exit statuses of
  jobs that have already finished when it is interrupted by a signal while other
  jobs are still running.

## [3.9.0] - 2026-12-27

### Added

- The `[[ ... ]]` conditional compound command.
- The `test` built-in and its synonym `[`, which evaluate a conditional
  expression.

### Fixed

- The `-p` option of the `command` built-in now works on DragonFly BSD, FreeBSD,
  Haiku, the Hurd, illumos, NetBSD, and Solaris.
- The shell now recognizes the real-time signals, such as `RTMIN` and `RTMAX`, on
  illumos and Solaris, and the `EMT` signal on Linux for MIPS and SPARC.
- The shell now recognizes the `IO` signal on macOS, the BSDs, and the Hurd, and
  the `CLD`, `LOST`, and `POLL` signals on the Hurd.
- The `ulimit` built-in now supports the `-b`, `-l`, `-m`, and `-u` options on the
  Hurd.

## [3.8.0] - 2026-11-28

### Added

- The `printf` built-in, which prints its arguments according to a format.

## [3.7.0] - 2026-11-22

### Added

- The `echo` built-in, which prints its arguments.

## [3.6.0] - 2026-11-07

### Added

- The `help` built-in prints the help of built-ins, which summarizes the usage
  and options of each built-in and links to its manual page. Without operands,
  it lists the available built-ins with their summaries.
- The `.`, `alias`, `bg`, `break`, `cd`, `command`, `continue`, `eval`, `exec`,
  `exit`, `export`, `fg`, `getopts`, `help`, `jobs`, `kill`, `pwd`, `read`,
  `readonly`, `return`, `set`, `shift`, `source`, `times`, `trap`, `type`,
  `typeset`, `ulimit`, `umask`, `unalias`, `unset`, and `wait` built-ins print their help
  when invoked with the `--help` option as the only argument.

### Changed

- The help message printed by the `--help` option now lists the startup options
  in line with the manual.

### Fixed

- The `set` built-in now rejects `-l`, `-o login`, and the other forms that
  modify the `login` option, which can be set only on startup. `set +o` prints
  the option as a comment, as it does for `cmdline`, `interactive`, and `stdin`.

## [3.5.0] - 2026-10-06

### Added

- The shell now prints a help message and exits when started with the `--help` option. The message summarizes the command-line syntax and lists the options available at startup. Previously, the shell accepted the option but aborted with an internal error.

### Changed

- The `kill` built-in now accepts a signal name operand to the `-l` or `-v` option case-insensitively and with or without the `SIG` prefix, as in `kill -l sigint`, and prints the name in the uppercase form without the prefix. With `portable` enabled, a signal name operand remains an error whether or not it has the prefix.
- The `trap` built-in now accepts a condition name case-insensitively and a signal name with or without the `SIG` prefix, as in `trap '' sigint` or `trap 'echo bye' exit`. With `portable` enabled, a name in such a form is rejected as an invalid condition.

## [3.4.4] - 2026-09-23

### Fixed

- The `umask` built-in now accepts `--symbolic` as the long name of the `-S` option, and the `unalias` built-in now accepts `--all` as the long name of the `-a` option. The manual described these long names, but the built-ins rejected them as unknown options.

## [3.4.3] - 2026-09-21

### Fixed

- The `kill` built-in now accepts a signal name that starts with `l` or `v` written directly after the hyphen, such as `kill -vtalrm 0`. It previously took the leading letter as the `-l` or `-v` option and reported an error.
- The `kill` built-in now rejects a signal number written with a sign, such as `kill -+9 123`, `kill -s -9 123`, or `kill -l -- +9`. Such a number was previously accepted even though a signal number consists of decimal digits only.
- The `trap` built-in now rejects a condition written as a signal number with a sign, such as `trap '' +2` or `trap '' -0`. Such a condition was previously accepted even though a signal number consists of decimal digits only.

## [3.4.2] - 2026-09-20

### Changed

- With `portable` enabled, the `ulimit` built-in now rejects `soft`, `hard`, and a number with a leading `+` as the limit operand (for example, `ulimit -S -f hard` or `ulimit -f +5`) as an error.
- With `portable` enabled, `cd -` now fails if `OLDPWD` is not an absolute path.

## [3.4.1] - 2026-09-06

### Changed

- With `portable` enabled, the `bg`, `fg`, `jobs`, `kill`, and `wait` built-ins now reject the lone `%` as a job ID (for example, `kill -s CONT %`) as an error.
- With `portable` enabled, the `jobs` built-in now rejects an operand that does not start with a `%` (for example, `jobs 1`) as an error.
- The `bg`, `fg`, and `kill` built-ins now exit with status 2 for an operand they cannot parse, as they do for any other command argument error. They previously exited with status 1. This covers a job ID without the leading `%` given to `bg` or `fg`, such as `bg 1`. It also covers a target that is neither a job ID nor a process ID given to `kill`, such as `kill -s CONT foo`.
- The `wait` built-in now exits with status 1, rather than 2, for an ambiguous job ID such as `wait %sleep` when more than one job name starts with `sleep`.
- With `portable` enabled, the `set` built-in now rejects a `-` used as a separator between options and operands (for example, `set - foo` or `set -a - foo`) as an error.
- With `portable` enabled, the shell command line now rejects `-` and `--` given together as option-operand separators (for example, `yash3 - -- myscript`) as an error.
- The `bg` and `kill` built-ins now examine the syntax of all their operands before taking any action. A syntax error in an operand now leaves no signal sent and no job resumed, whereas these built-ins previously acted on the operands preceding the erroneous one. For example, `kill %1 %` with `portable` enabled no longer sends the signal to job 1 before rejecting the lone `%`.
- The `jobs` built-in now reports the errors of all its operands rather than only the first one, and reports a syntax error in an operand even if an earlier operand names no job.

## [3.4.0] - 2026-08-22

This version was accidentally published as 3.3.5, which was then yanked.

### Added

- The `kill` built-in now accepts a signal name with the `SIG` prefix, as in `kill -s SIGINT` and `kill -SIGINT`. The prefix is case-insensitive like the rest of the name. With `portable` enabled, the prefix is rejected, since POSIX requires the name to be specified without it. Operands to the `-l` and `-v` options still must not have the prefix.

### Changed

- With `portable` enabled, built-ins and the shell command line now reject option syntax POSIX does not guarantee — an option a built-in does not require, a long option, or an option argument attached to the option name (for example, `set -oerrexit` or `read -d:`) — as an error, instead of accepting it as an extension. This affects most built-ins, including `cd`, `command`, `exit`, `export`, `jobs`, `pwd`, `read`, `readonly`, `return`, `set`, `trap`, `ulimit`, and `unset`, as well as the options `set` and the shell command line accept. See [Writing portable scripts](https://magicant.github.io/yash-rs/posix.html#writing-portable-scripts) in the manual for what each one rejects.
- With `portable` enabled, the `ulimit` built-in also rejects option letters grouped in a single argument (for example, `ulimit -fH`), `-H` and `-S` given together, and an option other than `-H` or `-S` specified more than once — syntax POSIX leaves unspecified or exempts `ulimit` from supporting portably.
- With `portable` enabled, the `kill` built-in also rejects signal syntax POSIX does not specify: the `-n` and `-v` options, a signal number other than `0` given to `-s`, and more than one operand or a signal name operand given with `-l`. The `kill -SIGNAL`, `kill -signal_number`, and `kill -stop` forms remain accepted, as POSIX specifies them.
- With `portable` enabled, several built-ins now reject a number of operands POSIX does not allow: `export` and `readonly` given neither operands nor `-p`, or both; `unset` given no operands; `command` and `type` given no operands; `command -v`/`-V` given more than one operand or both options together; and `.` given an operand after the *file* operand.
- With `portable` enabled, the `true` and `false` built-ins now print a warning, instead of silently ignoring it, when given any argument, including a lone `--`. POSIX lists both the OPTIONS and OPERANDS sections of these utilities as "None.". The warning goes to the standard error and does not affect the exit status; the arguments are still ignored.
- The `jobs` built-in now rejects an invocation that has both the `-l` and `-p` options. Previously `-p` took precedence over `-l`, which was not necessarily intuitive.
- The output of `set +o` now begins with `set +o portable` and no longer lists the option in its alphabetical position; if the option is on, a final `set -o portable` restores it. The option names in between are yash's own rather than the ones POSIX specifies, so the leading command keeps the output executable regardless of whether the shell running it has `portable` set.

## [3.3.4] - 2026-07-31

### Changed

- With `portable` enabled, executing an elective or extension built-in (for example, `typeset`) is now rejected with an error (exit status 126), even though the built-in is still found in command search. This applies to the `command` built-in as well, and `command -v` and `command -V` no longer describe such a built-in; `command -V` reports why instead.
- With `portable` enabled, executing the `.` built-in under the non-standard alias name `source` is now rejected the same way (exit status 126); `.` itself is unaffected. This applies to the `command` built-in as well.

### Fixed

- When the `command` built-in cannot use a built-in that the command search
  found, the error message now says the built-in is unusable and why, instead
  of saying the command was not found. This applies to a substitutive
  built-in (such as `false`) that has no corresponding external utility in
  `$PATH`, whose exit status is still 127, and to the `-V` option.

## [3.3.3] - 2026-07-22

### Changed

- With `portable` enabled:
    - At startup, ignore environment variables with non-portable names.
    - Reject attempts to:
        - Make `PWD`, `OLDPWD`, `OPTIND`, `OPTARG`, or `LINENO` read-only via `readonly` or `typeset -r`.
        - Create or update variables with non-portable names via `export`, `readonly`, `typeset`, `read`, or `getopts`.

A portable variable name is non-empty, does not start with a digit, and contains only ASCII letters, digits, and underscores.

### Fixed

- The error message the `read` built-in prints for an invalid variable name
  now annotates the operand with just the variable name instead of the
  internal debug representation of the whole operand field.

## [3.3.2] - 2026-07-16

### Changed

- With the `portable` shell option enabled, arithmetic expansions now reject
  the increment and decrement operators (`++` and `--`).

## [3.3.1] - 2026-07-12

### Changed

- With the `portable` shell option enabled, the `alias` built-in now reports
  an error, instead of defining the alias, when an operand's alias name
  contains a character other than ASCII letters, digits, `!`, `%`, `,`, `-`,
  `@`, or `_`.
- With the `portable` shell option enabled, the shell now rejects array
  assignments (`name=(...)`) as a syntax error.

## [3.3.0] - 2026-07-09

### Added

- The `portable` shell option, which restricts the shell to portable constructs
  so that scripts can be checked for portability. See
  [Writing portable scripts](https://magicant.github.io/yash-rs/posix.html#writing-portable-scripts)
  in the manual for the constructs it rejects. Currently, non-portable syntax is
  flagged. More checks will be added in future releases.

### Changed

- The shell now recognizes `]]` as a reserved word and reports a syntax error
  when it is used as a command name, instead of running it as an ordinary
  command.
- The shell now recognizes `namespace` and `select` as reserved words and
  reports a syntax error for them (they are reserved for future use but not yet
  implemented), instead of running them as ordinary commands.

## [3.2.2] - 2026-07-05

### Fixed

- A here-document whose delimiter is quoted with double quotes or
  `$'...'` (e.g. `<<"EOF"`) is now correctly treated as quoted. Previously,
  such a delimiter consisting only of literal characters was misdetected as
  unquoted, so the here-document body was incorrectly subject to parameter,
  command, and arithmetic expansion.

## [3.2.1] - 2026-06-21

### Changed

- The protection against exiting an interactive shell with suspended jobs, which
  was introduced in 3.2.0, can now be disabled by setting the `posixlycorrect`
  option.

## [3.2.0] - 2026-06-15

### Added

- The interactive shell now warns and refuses to exit when Ctrl+D (EOF) is
  received while suspended jobs exist, similar to other major shells.
- The `exit` built-in now refuses to exit with the same warning when there are
  suspended jobs in an interactive shell.
- The `exit` built-in has a new `-f`/`--force` option that forces the shell to
  exit even when there are suspended jobs.

## [3.1.0] - 2026-06-11

### Added

- The interactive shell now allows interrupting command execution with the
  `SIGINT` signal.

### Fixed

- Previously, the `fg` built-in always returned an interrupt when invoked in an
  interactive shell (unless there was an error). This was undesirable because
  any commands that followed `fg` would unconditionally be ignored. Now, `fg`
  only returns an interrupt in the following cases:
    - The job was suspended, or
    - The job was terminated by `SIGINT` and the `SIGINT` trap is not set.

## [3.0.8] - 2026-05-23

### Fixed

- Fixed a bug where subshells may not respond to signals correctly.

## [3.0.7] - 2026-04-30

### Changed

- Internal fixes only. No user-visible changes.

## [3.0.5] - 2026-02-04

### Changed

- The `kill` built-in no longer filters out invalid signals when they are
  specified by number. Instead, it now attempts to send the specified signal
  number as is, and lets the operating system handle invalid signal numbers.
  This change allows sending custom signals that are not recognized by the
  shell, if the operating system supports them.

### Fixed

- The `kill` built-in now correctly formats error messages for invalid options
  and signal specifications.

## [3.0.4] - 2025-11-07

### Changed

- Revised some error messages related to executing external utilities.

## [3.0.3] - 2025-10-18

### Changed

- The `times` built-in now uses the `getrusage` system call instead of `times`
  to get CPU times. This provides better resolution on many systems.

## [3.0.2] - 2025-10-16

### Fixed

- The shell no longer crashes when the `xtrace` option is enabled and the `PS4`
  variable contains a command substitution, which previously caused infinitely
  recursive expansion of `PS4`.

## [3.0.1] - 2025-10-13

### Changed

- Slightly refined the format of error messages.

## [3.0.0] - 2025-09-23

This is the first stable release of yash-rs.

### Added

- The `pipefail` shell option is now supported.
    - When this option is enabled, the exit status of a pipeline reflects the
      failure of any command in the pipeline, not just the last command.

### Changed

- The special parameter `!` is now considered unset if no asynchronous command
  has been executed.
- The shell now displays a more informative error message when the `function`
  or `[[` reserved word is used, indicating that these syntaxes are not yet
  supported.
- The shell now displays a more informative error message when process
  redirections (`>(...)` or `<(...)`), pipe redirections (`>>|`), or
  here-strings (`<<<`) are used, indicating that these redirections are not yet
  supported.

## [0.4.5] - 2025-09-20

### Added

- The `return` built-in now supports the `--no-return` option as a synonym of
  `-n`, which returns the specified exit status without actually returning from
  the current function or script.

### Fixed

- The `eval`, `exit`, `return`, `shift`, and `typeset` built-ins now correctly
  handle the `--` separator between options and operands.
- The `export`, `readonly`, and `typeset` built-ins now correctly print the `--`
  separator when the name of a variable or function starts with `-`.
- The `jobs` built-in no longer crashes when reporting the same finished job more
  than once in a single invocation.

## [0.4.4] - 2025-09-20

### Fixed

- The execution of a simple command now searches for the external utility in the
  `PATH` after performing variable assignments, as specified in POSIX-1.2024.
  Previously, it would search for the utility before performing the redirections
  and assignments, which could lead to incorrect behavior if the assignments
  modified the `PATH` variable.

## [0.4.3] - 2025-09-14

**Update:** This version was accidentally published without updating the
necessary dependencies for the advertised behavior. Please use version 0.4.5 or
later.

### Added

- ~~The `return` built-in now supports the `--no-return` option as a synonym of
  `-n`, which returns the specified exit status without actually returning from
  the current function or script.~~

### Fixed

- Error messages now accurately highlight the relevant source code fragment.
  Previously, the shell could highlight the wrong section or crash when the
  source contained multi-byte characters.
- ~~The `eval`, `exit`, `return`, `shift`, and `typeset` built-ins now correctly
  handle the `--` separator between options and operands.~~
- ~~The `export`, `readonly`, and `typeset` built-ins now correctly print the `--`
  separator when the name of a variable or function starts with `-`.~~
- ~~The `jobs` built-in no longer crashes when reporting the same finished job more
  than once in a single invocation.~~

## [0.4.2] - 2025-05-11

### Changed

- The shell now recognizes the I/O location notation attached to a redirection
  operator as in `{n}<file`. Currently, the shell does not support this
  notation, but it is reserved for future use.

### Fixed

- When a tilde expansion produces a directory name that ends with a slash and
  the expansion is followed by a slash, the trailing slash in the directory name
  is now removed to maintain the correct number of slashes.
- The `cd` built-in now returns exit status 1 if updating `$PWD` or `$OLDPWD`
  fails because the variable is read-only. Previously, it returned status 0,
  which did not conform to POSIX.1-2024 XBD 8.1.

## [0.4.1] - 2025-05-03

### Fixed

- The shell now correctly handles traps for signals that are caught while
  reading a command. Previously, the shell would ignore such signals.
- The `getopts` and `read` built-ins now fail when a specified variable name
  contains an `=` character.
- The `set` built-in without arguments no longer prints variables that have an
  invalid name.
- When a field is made up of a single tilde expansion that expands to an empty
  string, the expanded field is no longer removed from the command line, as
  required by POSIX.1-2024.

## [0.4.0] - 2025-04-26

### Changed

- In pathname expansion, pathname component patterns no longer expand to the
  filename `.` or `..`. For example, the pattern `.*` may match `.config` and
  `.git`, but not `.` or `..`.
- When a value is assigned to a variable in an expansion of the form
  `${name=word}` or `${name:=word}`, the resulting expansion is now the value of
  the variable after the assignment, rather than the expansion of `word`.
  This is the behavior specified in POSIX.1-2024.
- The `true`, `false`, and `pwd` built-ins are now substitutive, as specified in
  POSIX.1-2024.
- The `exec` built-in now accepts the `--` separator between options and
  operands, as required by POSIX.1-2024.
- When an asynchronous command is executed in an interactive shell, the job
  number and the process ID are now printed to the standard error, as required
  by POSIX.1-2024.
- The shell now returns an exit status of 128 on an I/O error reading command
  input, except when reading a script in the `.` built-in, as required by
  POSIX.1-2024.
- When a command is terminated by a signal and its exit status is used as the
  exit status of the shell, the shell now terminates itself with the same
  signal, as required by POSIX.1-2024.
- As specified in POSIX.1-2024, the shell now becomes interactive if the `+i`
  option is not set, the `-s` option is set, and the standard input and error are
  connected to a terminal, regardless of positional parameters. Previously, the
  shell would become interactive only if there were no positional parameters.

## [0.3.0] - 2025-03-23

### Added

- The shell now supports declaration utilities as defined in POSIX.
- The `cd` built-in now supports the `-e` option as defined in POSIX.
- The `read` built-in now supports the `-d` (`--delimiter`) option, which allows
  specifying a delimiter character to terminate the input.
- The `trap` built-in now implements the POSIX.1-2024 behavior of showing
  signal dispositions that are not explicitly set by the user. It also supports
  the `-p` (`--print`) option.
- The `-p` option for the `command` built-in now works on Linux.

### Changed

- When a foreground job is suspended in an interactive shell, the shell now
  discards any remaining commands in the current command line and prompts for
  the next command line. This behavior basically conforms to POSIX.1-2024, but
  differs in that the shell does not resume with the remaining commands
  following the next asynchronous and-or list.
- When the shell starts job control, if it is in the background, the shell now
  suspends itself until it is resumed in the foreground. Previously, the shell
  would continue running in the background, interfering with the foreground
  process group.
- If job control is enabled and the shell does not have a controlling terminal,
  the shell now proceeds without managing foreground-ness of process groups.
  Jobs are still assigned to their own process groups. Previously, the shell
  would abort command execution in this case.
- The `cd` built-in now errors out when a given operand is an empty string.
- The `cd` built-in now returns different exit statuses for different errors.
- The `fg` and `bg` built-ins now error out if job control is not enabled.
- The command `kill -l` now shows signals in the ascending order of their
  numbers.
- The `read` built-in now returns a more specific exit status depending on the
  cause of the error. It also rejects an input containing a null byte.
- The output of the `trap` built-in now includes not only user-defined traps but
  also signal dispositions that are not explicitly set by the user.
- The `wait` built-in no longer treats suspended jobs as terminated jobs. When
  waiting for a suspended job, the built-in now waits indefinitely until the job
  is resumed and finished.

## [0.2.0] - 2024-12-14

### Added

- A case branch now can be terminated with `;&` or `;|` instead of `;;` to fall
  through to the next branch or to resume pattern matching from the next branch,
  respectively. `;&` is a POSIX.1-2024 feature, and `;|` is an extension. For
  compatibility with other shells, `;;&` is also accepted as an alias for `;|`.
- Dollar-single-quotes are now supported as a form of quoting where backslash
  escapes are recognized.
    - Currently, octal and hexadecimal escapes that expand to a value greater
      than 127 are translated to a UTF-8 sequence for the corresponding Unicode
      scalar value. This behavior does not conform to POSIX.1-2024 and is
      subject to change.
    - As an extension to POSIX.1-2024, the shell also recognizes the `\u` and
      `\U` escapes for Unicode scalar values, and the `\E` escape as a synonym
      for `\e`.

### Changed

- The shell's syntax now allows `esac` as the first pattern of a case branch
  as in `case esac in (esac|case) echo ok; esac`. Previously, it was a syntax
  error, but POSIX.1-2024 allows it.
- The `bg` built-in now updates the `!` special parameter to the process ID of
  the background job, as required by POSIX.1-2024.
- The `exec` built-in no longer exits the shell when the specified command is
  not found in an interactive shell, as required by POSIX.1-2024.

### Fixed

- The interactive shell now discards the entire line when a syntax error occurs
  in the middle of a command line. Previously, it would continue parsing the
  rest of the line, which could lead to confusing behavior.

## [0.1.0] - 2024-09-29

### Added

- The shell now runs the initialization file specified by the `ENV` environment
  variable if it is set and the shell is interactive.

### Changed

- The shell now rejects an invalid parameter as a syntax error. Specifically,
  if a parameter starts with a digit but is not a valid number, the shell now
  reports a syntax error instead of treating it as a variable. For example,
  `${1abc}` and `${0_1}` are now syntax errors.
- Improved error messages for some parameter expansion errors.
- Interactive shells now report updates to job status before showing the prompt.
- Interactive shells no longer exit on shell errors such as syntax errors.
- Interactive shells now ignore the `noexec` option.
- Interactive shells now support the `ignoreeof` option.
- Interactive shells now allow modifying the trap for signals that were ignored
  on the shell startup.

### Fixed

- When the shell cannot open a script specified by the command-line argument,
  it now returns the exit status of 126 or 127 as required by POSIX. Previously,
  it returned the exit status of 2.

## [0.1.0-beta.2] - 2024-07-13

### Changed

- The shell now shows the prompt before reading the input in the interactive mode.

### Fixed

- The break and continue built-ins no longer allow exiting a trap.
- The read built-in now shows a prompt when reading a continued line.
- The source built-in now echoes the input when the verbose shell option is set.
- The set built-in no longer sets the `SIGTTIN`, `SIGTTOU`, and `SIGTSTP` signals
  to be ignored when invoked with the `-m` option in a subshell of an
  interactive shell.

## [0.1.0-beta.1] - 2024-06-09

### Changed

- The shell now enables blocking reads on the standard input if it is a terminal
  or a pipe as [required by POSIX](https://pubs.opengroup.org/onlinepubs/9699919799.2018edition/utilities/sh.html#tag_20_117_06).

## [0.1.0-alpha.1] - 2024-04-13

### Added

- Initial release of the shell

[3.9.1]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.9.1
[3.9.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.9.0
[3.8.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.8.0
[3.7.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.7.0
[3.6.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.6.0
[3.5.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.5.0
[3.4.4]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.4.4
[3.4.3]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.4.3
[3.4.2]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.4.2
[3.4.1]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.4.1
[3.4.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.4.0
[3.3.4]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.3.4
[3.3.3]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.3.3
[3.3.2]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.3.2
[3.3.1]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.3.1
[3.3.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.3.0
[3.2.2]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.2.2
[3.2.1]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.2.1
[3.2.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.2.0
[3.1.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.1.0
[3.0.8]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.0.8
[3.0.7]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.0.7
[3.0.5]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.0.5
[3.0.4]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.0.4
[3.0.3]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.0.3
[3.0.2]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.0.2
[3.0.1]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.0.1
[3.0.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-3.0.0
[0.4.5]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.4.5
[0.4.4]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.4.4
[0.4.3]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.4.3
[0.4.2]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.4.2
[0.4.1]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.4.1
[0.4.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.4.0
[0.3.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.3.0
[0.2.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.2.0
[0.1.0]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.1.0
[0.1.0-beta.2]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.1.0-beta.2
[0.1.0-beta.1]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.1.0-beta.1
[0.1.0-alpha.1]: https://github.com/magicant/yash-rs/releases/tag/yash-cli-0.1.0-alpha.1
