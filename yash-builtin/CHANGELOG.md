# Changelog

All notable changes to `yash-builtin` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the major version is `0`, Cargo's [SemVer compatibility
guidelines](https://doc.rust-lang.org/cargo/reference/semver.html#change-categories)
apply: in a `0.y.z` version, a breaking change bumps the minor version `y`, and
a backward-compatible change bumps the patch version `z`.

Terminology: A _public dependency_ is one that’s exposed through this crate’s
public API (e.g., re-exported types).
A _private dependency_ is used internally and not visible to downstream users.

## [0.28.0] - Unreleased

### Changed

- The `fg`, `read` (`read::main` and `read::input::read`), and `wait`
  (`wait::main`, `wait::Command::execute`, and `wait::status::wait_while_running`)
  built-ins now immediately report status changes of owned background jobs while
  waiting when `Env::notifies_job_status` is true. `wait` reports both awaited
  and other jobs as they finish.
- `read::main` and `read::input::read` now require
  `S: SignalSystem + Wait + WaitForSignals`, and
  `wait::status::wait_while_running` now requires `S: WriteAll`.
- `wait::status::any_job_is_running` now leaves finished jobs in the job list
  until no owned job is running, so jobs that finished before `wait` is
  interrupted are not lost.
- Public dependency versions:
    - yash-env 0.18.0 → 0.19.0
    - yash-semantics (optional) 0.22.0 → 0.23.0

## [0.27.0] - 2026-12-27

### Added

- The `test` module, which implements the `test` and `[` built-ins. Its `main`
  and `main_bracket` functions run the built-ins, and its `HELP` constant
  describes them for the `help` built-in. `parse` and `evaluate` expose the
  parsing and evaluation of the expression separately.

### Changed

- The `iter` function now includes the `test` and `[` built-ins, and it now
  requires the system type to implement `Access` and `regex::Match`.
- Public dependency versions:
    - yash-env 0.17.2 → 0.18.0
    - yash-semantics (optional) 0.21.0 → 0.22.0

## [0.26.2] - 2026-11-28

### Added

- The `printf` module, which implements the `printf` built-in. Its `main`
  function runs the built-in, and its `HELP` constant describes the built-in
  for the `help` built-in.

### Changed

- The `iter` function now includes the `printf` built-in, so a shell that
  registers the built-ins from `iter` gets `printf` without extra setup.

## [0.26.1] - 2026-11-22

### Added

- The `echo` module, which implements the `echo` built-in. The `Style` enum,
  selected by the `ECHO_STYLE` variable, determines which options the built-in
  accepts and whether it interprets escape sequences. While the `portable`
  shell option is on, the built-in rejects arguments whose result POSIX leaves
  implementation-defined.

### Changed

- The `iter` function now includes the `echo` built-in, so a shell that
  registers the built-ins from `iter` gets `echo` without extra setup.
- The `common::output` function now accepts any `AsRef<[u8]>` content, so it
  can print bytes that are not valid UTF-8.

## [0.26.0] - 2026-11-07

### Added

- The `help` module, which implements the `help` built-in. The built-in prints
  the help registered in a table stored in `Env::any`. The table initially
  contains the help of the built-ins in this crate, and `help::register` adds
  help for other built-ins. Without operands, the built-in lists the built-ins
  in `Env::builtins` with their summaries.
- The `common::help` module, which describes the help of built-ins:
    - The `Help` trait abstracts the help of a built-in as a one-line summary
      and a message body.
    - `BuiltinHelp` implements `Help` by generating the message from the usage
      lines, the option specs, and the name of the manual page.
    - `HELP_OPTION` is the option spec of `--help`.
    - `OptionSpecsWithHelp` is a list of option specs that ends with
      `HELP_OPTION`. Its `const fn new` makes a built-in fail to compile if its
      option specs lack `HELP_OPTION`.
    - `WithHelp` is the result of parsing the arguments of a built-in that
      accepts `--help`. It tells whether the built-in should print its help or
      perform its main operation.
    - `parse_arguments_with_help` parses the arguments of a built-in and
      returns `WithHelp::Help` if `--help` is the only argument.
    - `print_help_of_current_builtin` prints the help of the current built-in.
- `common::syntax::ParseError::HelpWithOtherArguments`, returned by
  `parse_arguments_with_help` if `--help` is given with other options or
  operands.
- `HELP` in the `alias`, `bg`, `break`, `cd`, `colon`, `command`, `continue`,
  `eval`, `exec`, `exit`, `export`, `false`, `fg`, `getopts`, `jobs`, `kill`,
  `pwd`, `read`, `readonly`, `return`, `set`, `shift`, `source`, `times`,
  `trap`, `true`, `type`, `typeset`, `ulimit`, `umask`, `unalias`, `unset`,
  and `wait` modules, the help of the respective built-ins.
- `set::SHELL_OPTIONS_HELP`, a section of a help message that lists shell
  options.
- `set::syntax::Error::UncancelableLongOption` and
  `set::syntax::Error::HelpWithOtherArguments`.
- `kill::syntax::Error::NonPortableLongOption`, returned by
  `kill::syntax::parse` if `--help` is given while the `portable` shell option
  is on, and `kill::syntax::Error::HelpWithOtherArguments`, returned if
  `--help` is given with other options or operands.
- `typeset::syntax::HELP_OPTION`, the option spec of `--help` for the typeset
  built-in family, which `typeset::syntax::ALL_OPTIONS` now includes.
- `typeset::syntax::OptionSpec::description`, the description of an option
  shown in the help.
- `typeset::syntax::InterpretError::HelpWithOtherArguments`, returned by
  `typeset::syntax::interpret` if `--help` is given with other options or
  operands.
- `export::ALL_OPTIONS` and `readonly::ALL_OPTIONS`, the option specs the
  respective built-ins parse their arguments with, which include
  `typeset::syntax::HELP_OPTION` in addition to `PORTABLE_OPTIONS`.
- `common::syntax::OptionSpec::description` and
  `common::syntax::OptionSpec::get_description` set and get the description of
  an option shown in the help.

### Changed

- `iter` now includes the `help` built-in as an elective built-in.
- `main` in the `alias`, `bg`, `break`, `cd`, `command`, `continue`, `eval`,
  `exec`, `exit`, `export`, `fg`, `getopts`, `jobs`, `kill`, `pwd`, `read`,
  `readonly`, `return`, `set`, `shift`, `source`, `times`, `trap`, `type`,
  `typeset`, `ulimit`, `umask`, `unalias`, `unset`, and `wait` modules now
  prints the help of the respective built-in if `--help` is the only argument.
- `parse` in the `break::syntax`, `cd::syntax`, `command::syntax`,
  `kill::syntax`, `pwd::syntax`, `read::syntax`, `set::syntax`,
  `source::syntax`, `ulimit::syntax`, `umask::syntax`, `unalias::syntax`,
  `unset::syntax`, and `wait::syntax` modules now recognizes `--help` and
  returns its previous result wrapped in `WithHelp`. The `Result` type alias in
  each of these modules, if any, is changed accordingly.
- `trap::syntax::OPTION_SPECS` and `unalias::syntax::OPTION_SPECS` are now
  `OptionSpecsWithHelp` including `common::help::HELP_OPTION` and have a
  description for each option.
- `typeset::syntax::interpret` now returns its previous result wrapped in
  `WithHelp`, returning `WithHelp::Help` if `--help` is the only argument.
- `typeset::syntax::OptionSpec::short` is now an `Option<char>` so that the
  spec of `--help` can have no short name.
- `common::syntax::OptionSpec::argument` and `set_argument` now take the name of
  the option argument, which is shown in the help, and `get_argument` returns
  the name in an `Option`.
- Public dependency versions:
    - yash-env 0.17.1 → 0.17.2

### Removed

- `common::syntax::OptionArgumentSpec`. An option spec now requires an argument
  if it has the name of the argument.

## [0.25.0] - 2026-10-06

### Added

- `trap::syntax::Error::NonPortableCondition`, returned by
  `trap::syntax::interpret` for a condition name that is not in uppercase or
  that has the `SIG` prefix while the `portable` shell option is on.

### Changed

- `trap::syntax::interpret` now takes an `option::State` parameter that tells
  whether the `portable` shell option is on. It now parses a condition name
  case-insensitively and a signal name with or without the `SIG` prefix.
- `kill::print::print` now accepts a signal name operand case-insensitively and
  with or without the `SIG` prefix, matching the way `kill::syntax::parse_signal`
  parses the name of the signal to send.
- `kill::syntax::parse` now returns `Error::NonPortableListOperand` for an
  operand to the `-l` or `-v` option that names a signal with the `SIG` prefix
  while the `portable` shell option is on. Such an operand was previously left
  to `kill::print::print`, which rejected it as an unrecognized operand.
- Public dependency versions:
    - yash-env 0.17.0 → 0.17.1

## [0.24.3] - 2026-09-23

### Fixed

- `umask::syntax::parse` now accepts `--symbolic` as the long name of the `-S`
  option, and `unalias::syntax::parse` now accepts `--all` as the long name of
  the `-a` option. The long names were documented but not implemented.
  Accordingly, the report of `unalias::syntax::Error::ConflictingOptionAndOperand`
  now names the option `-a/--all`.

## [0.24.2] - 2026-09-21

### Fixed

- `kill::syntax::parse` now parses an argument like `-vtalrm` or `-lost` as the
  signal to send. It previously took the leading `v` or `l` as the `-v` or `-l`
  option and rejected the rest of the argument.
- `kill::syntax::parse_signal` and `kill::print::print` now reject a signal
  number that has a sign, such as `+9` or `-9`. They previously accepted such a
  number, which made the `kill` built-in treat `kill -+9 123` and
  `kill -s -9 123` as valid.
- `trap::syntax::interpret` now rejects a condition that is a signal number
  with a sign, such as `+2` or `-0`. It previously accepted such a condition,
  which made the `trap` built-in treat `trap '' +2` as a trap for `SIGINT` and
  `trap '' -0` as a trap for `EXIT`.

## [0.24.1] - 2026-09-20

### Added

- `ulimit::syntax::Error::NonPortableLimit`, returned by `ulimit::syntax::parse`
  for a limit operand that POSIX does not specify while the `portable` shell
  option is on.
- `cd::EXIT_STATUS_NON_ABSOLUTE_OLDPWD`
- `cd::target::TargetError::NonAbsoluteOldpwd`, returned by
  `cd::target::target` for a `-` operand when `$OLDPWD` is not an absolute
  path. This error is detected only while the `portable` shell option is on.

### Changed

- The `cd` built-in now fails with exit status 4 for the `-` operand when
  `$OLDPWD` is not an absolute path while the `portable` shell option is on.
- The `ulimit` built-in now rejects `soft`, `hard`, and a number with a leading
  `+` as the limit operand when the `portable` shell option is on, returning
  exit status 2.

## [0.24.0] - 2026-09-06

### Added

- `kill::send::Error::JobIdSyntax`, returned by `kill::send::parse_target` for
  a non-portable job ID.
- `kill::send::Target`, the result of parsing a target operand of the `kill`
  built-in, and `kill::send::parse_target`, which produces it.
- `set::syntax::Error::NonPortableSeparator`, returned by `set::syntax::parse`
  for an invocation of the `set` built-in that uses `-` as a separator between
  options and operands while the `portable` shell option is on.
- `common::report::group_errors_by_kind`, which groups errors by enum variant
  so that a built-in can report each kind under its own title.

### Changed

- The `bg`, `fg`, `jobs`, `kill`, and `wait` built-ins now reject the lone `%`
  as a job ID when the `portable` shell option is on. All five return exit
  status 2 in this case, as for any other command argument error.
- The `jobs` built-in now rejects an operand that does not start with a `%` when
  the `portable` shell option is on, returning exit status 2.
- The `fg` built-in now reports an error caused by its operand with the operand
  as the error location, as the other job ID built-ins do.
- The `bg`, `fg`, and `kill` built-ins now return exit status 2 for an operand
  they cannot parse, as for any other command argument error. This applies to a
  job ID without the leading `%` in `bg` and `fg` and to a target that is
  neither a job ID nor a process ID in `kill`; these previously returned 1.
- `kill::send::Error::JobIdSearch` replaces `kill::send::Error::JobId`.
- `wait::search::Error`, an enum with the `NonPortableJobId` and
  `AmbiguousJobId` variants, replaces `wait::search::AmbiguousJobId`. The `wait`
  built-in reports each kind under its own title and returns exit status 2 for
  the former and 1 for the latter.
- `wait::search::resolve` now parses the job ID contained in a `wait::JobSpec`
  and takes a third parameter that tells whether the `portable` shell option is
  on. It no longer panics on a job ID without a leading `%`.
- `kill::send::resolve_target` and `kill::send::send` now take a parsed
  `kill::send::Target` instead of the raw target string. The syntax of a target
  is now examined by `kill::send::parse_target`, which does not need the job
  list.
- The `set` built-in (`set::syntax::parse`) now rejects a `-` used as a
  separator between options and operands when the `portable` shell option is
  on.
- The `bg` and `kill` built-ins now examine the syntax of all their operands
  before taking any action, so that a syntax error in an operand leaves no
  signal sent and no job resumed. Previously, these built-ins acted on each
  operand in turn and reported a syntax error only after the effects of the
  preceding operands had taken place.
- The `jobs` built-in now examines the syntax of all its operands before it
  looks up any job, so that a syntax error in an operand is reported even if an
  earlier operand names no job. It also reports the errors of all its operands
  rather than only the first one.
- `common::report::merge_reports` no longer repeats a footnote that is equal to
  one already collected from an earlier report. Built-ins that produce one
  error report per operand, such as `alias`, printed the same note once per
  offending operand.
- Public dependency versions:
    - yash-env 0.16.1 → 0.17.0
    - yash-semantics (optional) 0.20.0 → 0.21.0

## [0.23.0] - 2026-08-22

### Added

- `common::syntax::OptionSpec::extension` and `is_extension` for marking an
  option as a non-portable extension that does not exist in the POSIX
  specification of the built-in it belongs to, regardless of whether it is
  given a short or long name.
- `common::syntax::ParseError::NonPortableShortOption`, returned when a short
  option marked with `OptionSpec::extension` is used while the `portable`
  shell option is on.
- The public `common::syntax::Mode::long_option_names` field for controlling
  whether the parser accepts long option names, and the separate
  `common::syntax::Mode::extension_options` field for controlling whether it
  accepts options marked with `OptionSpec::extension`.
- `common::syntax::Mode::option_arguments_in_same_field` for controlling
  whether a short option's argument may be attached to the option name, and
  `common::syntax::ParseError::UnseparatedOptionArgument` for reporting an
  attached argument when this syntax is disabled.
- `common::syntax::OptionSpelling` and the
  `common::syntax::OptionOccurrence::spelling` field, which tell how an option
  was written: as a short option, as a long option, or not by the user at all.
  A short option additionally carries its byte position in the field
  containing it, so an option grouped after another one can be told from the
  first one in the field.
- `set::syntax::Error::NonPortableShortOption` and
  `set::syntax::Error::NonPortableLongOption`, returned when the `set` built-in
  is given an option name that POSIX does not specify while the `portable`
  shell option is on.
- `set::syntax::Error::UnseparatedOptionArgument`, returned when the argument
  to `-o` or `+o` is not a separate field while the `portable` shell option is
  on.
- `kill::syntax::Error::NonPortableOption`,
  `kill::syntax::Error::UnseparatedSignalArgument`,
  `kill::syntax::Error::NonPortableSignalNumber`,
  `kill::syntax::Error::NonPortableSignalPrefix`,
  `kill::syntax::Error::MultipleListOperands`, and
  `kill::syntax::Error::NonPortableListOperand`, returned by
  `kill::syntax::parse` when the command line uses syntax POSIX does not
  specify while the `portable` shell option is on.
- `typeset::syntax::InterpretError::MissingOperand` and
  `typeset::syntax::InterpretError::UnexpectedOperands`, returned by
  `typeset::syntax::interpret` for an invocation of the `export` or `readonly`
  built-in that has neither operands nor the `-p` option, or that has both,
  while the `portable` shell option is on.
- `typeset::syntax::ParseError::NonPortableLongOption`, returned by
  `typeset::syntax::parse` for a valid long option given to the `typeset`,
  `export`, or `readonly` built-in while the `portable` shell option is on.
- `unset::syntax::Error::MissingOperand`, returned by `unset::syntax::parse`
  for an invocation of the `unset` built-in that has no operands while the
  `portable` shell option is on.
- `command::syntax::Error::MissingCommandName`, returned by
  `command::syntax::interpret` for an invocation of the `command` or `type`
  built-in that has no operands while the `portable` shell option is on.
- `command::syntax::Error::TooManyCommandNames`, returned by
  `command::syntax::parse` for an invocation of the `command` built-in that
  has more than one operand with the `-v` or `-V` option while the `portable`
  shell option is on.
- `command::syntax::Error::ConflictingOption`, returned by
  `command::syntax::parse` for an invocation of the `command` built-in that
  has both the `-v` and `-V` options while the `portable` shell option is on.
- `ulimit::syntax::Error::GroupedOptions`,
  `ulimit::syntax::Error::ConflictingOption`, and
  `ulimit::syntax::Error::RepeatedOption`, returned by `ulimit::syntax::parse`
  for an invocation of the `ulimit` built-in that groups option letters in a
  single argument, that has both the `-H` and `-S` options, or that repeats an
  option other than `-H` and `-S`, while the `portable` shell option is on.
- `source::syntax::Error::NonPortableOperand`, returned by
  `source::syntax::parse` for an invocation of the `.` built-in that has an
  operand after the file operand while the `portable` shell option is on.

### Changed

- `set::syntax::parse` now takes the state of the `Portable` shell option as a
  second parameter. While it is on, the parser accepts only the option syntax
  POSIX specifies: the short options POSIX defines and `-o`/`+o` names spelled
  out in full in lower case. The `--name` and `++name` forms, abbreviated
  names, and names POSIX spells in the opposite state (such as `clobber` for
  `noclobber`) are rejected. The arguments are examined in order, so an option
  that turns `Portable` on or off affects only the options that follow it.
  `-o portable` and `+o portable` are accepted regardless, so that the option
  can be turned off again.
- The `set` built-in (`set::main`) now starts the output of `set +o` with
  `set +o portable` and omits the option from its alphabetical position,
  appending `set -o portable` at the end if the option is on. The names in
  between are the ones this crate uses rather than the ones POSIX specifies,
  so the leading command keeps the output executable while the `Portable`
  option is on.
- `common::syntax::Mode::with_env` now enables non-portable option syntax based
  on the `Portable` shell option instead of `PosixlyCorrect`. This includes long
  options, extension-marked options, and short-option arguments occurring in
  the same field as the option name.
- `common::syntax::ParseError::UnsupportedLongOption` has been renamed to
  `NonPortableLongOption`.
- The `exit` built-in (`exit::main`) now rejects its `-f` option, in addition
  to `--force`, when the `portable` shell option is on.
- The `return` built-in (`return::main`) now rejects its `-n` option, in
  addition to `--no-return`, when the `portable` shell option is on.
- The `ulimit` built-in (`ulimit::main`) now rejects its `-b`, `-e`, `-i`,
  `-k`, `-l`, `-m`, `-q`, `-r`, `-R`, `-u`, `-w`, and `-x` options, in
  addition to their long spellings, when the `portable` shell option is on.
  These options are not required by POSIX.
- The `ulimit` built-in (`ulimit::syntax::parse`) now rejects the option
  syntax POSIX does not guarantee when the `portable` shell option is on:
  option letters grouped in a single argument, which POSIX exempts the
  `ulimit` utility from having to recognize; the `-H` and `-S` options given
  together, which the POSIX synopsis `ulimit [-H|-S] ...` does not allow; and
  an option other than `-H` and `-S` specified more than once, whose behavior
  POSIX leaves unspecified. Repeating `-H` or `-S` is still accepted.
- The `kill` built-in (`kill::syntax::parse`) now rejects the command line
  syntax POSIX does not specify when the `portable` shell option is on: the
  `-n` and `-v` options, a signal number other than `0` given to the `-s`
  option, and more than one operand or a signal name operand given with the
  `-l` option. The argument to the `-s` option must also be a separate
  argument, which POSIX prescribes for applications even though conforming
  implementations accept it attached to the option name as well. The `-SIGNAL`
  and `-signal_number` forms are still accepted, since POSIX specifies them.
- The `kill` built-in (`kill::syntax::parse`) now accepts a signal name with
  the `SIG` prefix, as in `-s SIGINT` and `-SIGINT`, unless the `portable`
  shell option is on. Operands to the `-l` and `-v` options are unaffected;
  they still must not have the prefix.
- `typeset::syntax::interpret` now takes the state of the `Portable` shell
  option as a third parameter. While it is on, the operands must follow the
  syntax POSIX specifies for the `export` and `readonly` built-ins.
- The `export` and `readonly` built-ins (`export::main` and `readonly::main`)
  now reject an invocation that has no operands and no `-p` option, as well as
  one that has the `-p` option and one or more operands, when the `portable`
  shell option is on. POSIX specifies only the `name…` and `-p` forms for these
  built-ins.
- The `unset` built-in (`unset::syntax::parse`) now rejects an invocation that
  has no operands when the `portable` shell option is on. POSIX specifies the
  syntax as `unset [-fv] name…`, which requires at least one operand.
- `command::syntax::interpret` now takes the state of the `Portable` shell
  option as a third parameter. While it is on, the command line must have at
  least one operand.
- The `command` and `type` built-ins (`command::main` and `r#type::main`) now
  reject an invocation that has no operands when the `portable` shell option
  is on. POSIX requires the command name operand in every form of these
  built-ins.
- The `command` built-in (`command::syntax::parse`) now rejects an invocation
  that has more than one operand with the `-v` or `-V` option when the
  `portable` shell option is on. POSIX specifies the syntax as
  `command [-p][-v|-V] command_name`, which identifies one command at a time.
  The `type` built-in is unaffected, since it does not depend on
  `command::syntax::parse` for its syntax and POSIX allows multiple command
  names.
- The `command` built-in (`command::syntax::parse`) now rejects an invocation
  that has both the `-v` and `-V` options when the `portable` shell option is
  on. POSIX writes the options as `-v|-V`, allowing only one of them. Without
  the option, the last one specified still takes effect, and repeating the
  same option is accepted either way.
- The `jobs` built-in (`jobs::main`) now rejects an invocation that has both
  the `-l` and `-p` options.
- The `.` built-in (`source::syntax::parse`) now rejects an operand after the
  file operand when the `portable` shell option is on. POSIX specifies the
  syntax as `. file`, so such an operand is an extension.
- `typeset::syntax::parse` now takes a `common::syntax::Mode` as a second
  parameter, allowing the caller to control whether non-portable option syntax
  is accepted.
- `r#true::main` and `r#false::main` now require the system type parameter to
  implement `Isatty` and `WriteAll`. While the `portable` shell option is on,
  they print a warning to the standard error if they are given any argument,
  since POSIX lists both the OPTIONS and OPERANDS sections of the `true` and
  `false` utilities as "None.". The warning does not affect the exit status,
  and the arguments are still ignored.
- Public dependency versions:
    - yash-env 0.16.0 → 0.16.1

### Removed

- `common::syntax::Mode::accepts_long_options` and
  `common::syntax::Mode::accept_long_options`. Use the `long_option_names` and
  `extension_options` fields of `Mode` instead.

## [0.22.0] - 2026-07-31

### Fixed

- The `command` built-in now explains why a built-in that the command search
  found cannot be used, instead of reporting the command as not found, which
  was misleading because the search did find the built-in. This covers a
  substitutive built-in whose external counterpart is missing in `$PATH`
  (`command::Invoke::execute`, exit status 127) and applies to the `-v` and
  `-V` options as well (`command::identify::categorize`).

### Changed

- `command::identify::NotFound` has been replaced with
  `command::identify::SearchError`, which reports the `cause` of the failure
  in addition to the command name. `command::identify::categorize` and
  `command::Identify::result` produce this type, and it also provides the
  exit status that `command::Invoke::execute` uses.
- `command::Invoke::execute` now fails with an error and exit status 126 when
  the named command is an elective or extension built-in, or a special
  built-in found under a name POSIX does not define as a special built-in
  name (for example, `source`, a non-standard alias for `.`), and the
  `Portable` option is on. The `-v` and `-V` options do not describe such a
  built-in.
- Public dependency versions:
    - yash-env 0.15.5 → 0.16.0
    - yash-semantics (optional) 0.19.0 → 0.20.0

## [0.21.1] - 2026-07-22

### Added

- `typeset::ExecuteError::NonPortableReadOnlyVariable`, a new error variant
  that `typeset::SetVariables::execute` now returns when an operand would
  make the `PWD`, `OLDPWD`, `OPTIND`, `OPTARG`, or `LINENO` variable
  read-only while the `portable` shell option is on. The variable is not
  made read-only in that case.
- The `readonly` built-in (`readonly::main`) and the typeset built-in's `-r`
  option now fail, reporting an error, in the same situation.
- `typeset::ExecuteError::NonPortableVariableName`, a new error variant that
  `typeset::SetVariables::execute` now returns when the variable name in an
  operand is not POSIXly portable (a non-empty word of ASCII letters, digits,
  and underscores that does not start with a digit) while the `portable`
  shell option is on. The variable is not created, and no value is assigned
  to it, in that case.
- The `export` built-in (`export::main`), the `readonly` built-in
  (`readonly::main`), and the typeset built-in (`typeset::main`) now fail,
  reporting an error, in the same situation.
- `read::syntax::Error::NonPortableVariableName`, a new error variant that
  `read::syntax::parse` now returns when an operand is not a POSIXly-portable
  variable name while the `portable` shell option is on.
- The `read` built-in (`read::main`) now fails, reporting an error, in the
  same situation.
- `getopts::report::Error::NonPortableVariableName`, a new error variant
  that `getopts::model::Result::report` now returns when the variable name
  operand is not a POSIXly-portable variable name while the `portable` shell
  option is on.
- The `getopts` built-in (`getopts::main`) now fails, reporting an error, in
  the same situation.

### Changed

- Private dependency versions:
    - yash-env 0.15.4 → 0.15.5

### Fixed

- The error message the `read` built-in (`read::main`) prints for an invalid
  variable name now annotates the operand with just the variable name
  instead of the internal debug representation of the whole operand field.

## [0.21.0] - 2026-07-16

### Changed

- Public dependency versions:
    - yash-semantics (optional) 0.18.0 → 0.19.0

## [0.20.0] - 2026-07-12

### Added

- `alias::semantics::Error::NonPortableAliasName`, a new error variant that
  `alias::semantics::Command::execute` now returns when an operand would
  define an alias whose name is not POSIXly portable while the `portable`
  shell option is on. The alias is not defined in that case.
- The `alias` built-in (`alias::main`) now fails, reporting an error, in the
  same situation.

### Changed

- The following error enums are now `#[non_exhaustive]`:
    - `alias::semantics::Error`
    - `getopts::model::Error`
    - `getopts::report::Error`
    - `getopts::verify::Error`
    - `kill::send::Error`
    - `pwd::semantics::Error`
    - `set::syntax::Error`
    - `typeset::ExecuteError`
    - `ulimit::Error`
    - `umask::symbol::ParseActionError`
    - `umask::symbol::ParseClauseError`
    - `umask::symbol::ParseClausesError`
    - `umask::symbol::ParsePermissionError`
    - `unalias::semantics::Error`
    - `unalias::syntax::Error`
    - `wait::core::Error`
    - `wait::syntax::Error`
- Private dependency versions:
    - itertools 0.14.0 → 0.15.0
    - yash-env 0.15.3 → 0.15.4

## [0.19.0] - 2026-07-09

### Changed

- Public dependency versions:
    - yash-semantics (optional) 0.17.0 → 0.18.0
- Private dependency versions:
    - yash-env 0.15.2 → 0.15.3

## [0.18.2] - 2026-06-21

### Changed

- The `exit` built-in no longer refuses to exit when there are suspended jobs
  if the `posixlycorrect` option is on.
- Private dependency versions:
    - yash-env 0.15.1 → 0.15.2

## [0.18.1] - 2026-06-15

### Added

- The `exit` built-in now refuses to exit when there are suspended jobs in an
  interactive shell (non-POSIX extension). It prints a warning to standard
  error and returns a non-zero exit status instead of exiting. The warning
  message is read from [`SuspendedJobsGuardConfig`] in `env.any`; if absent,
  the check is skipped.
- The `exit` built-in has a new `-f`/`--force` option that forces the shell to
  exit even when there are suspended jobs.

### Changed

- Private dependency versions:
    - yash-env 0.15.0 → 0.15.1

[`SuspendedJobsGuardConfig`]: https://docs.rs/yash-env/0.15.1/yash_env/input/struct.SuspendedJobsGuardConfig.html

## [0.18.0] - 2026-06-11

### Added

- The `wait` built-in now interrupts the interactive shell when `SIGINT` is
  caught with the default action while waiting for jobs.

### Changed

- The `eval`, `.`/`source`, `fg`, and `wait` built-ins returned from `iter()`
  now have `handles_signals_internally` set to `true`, indicating that these
  built-ins handle signals themselves and the caller must not perform additional
  signal checks while they are executing.
- Public dependency versions:
    - Rust 1.87.0 → 1.96.0
    - yash-env 0.14.0 → 0.15.0
    - yash-semantics (optional) 0.16.0 → 0.17.0

### Fixed

- Previously, the `fg` built-in always returned an interrupt when invoked in an
  interactive shell (unless there was an error). This was undesirable because
  any commands that followed `fg` would unconditionally be ignored. Now, `fg`
  only returns an interrupt in the following cases:
    - The job was suspended, or
    - The job was terminated by `SIGINT` and the `SIGINT` trap is not set.

## [0.17.0] - 2026-05-23

### Changed

- The `iter` function now requires
  `S: std::clone::Clone + yash_env::job::RunBlocking + yash_env::job::RunUnblocking + yash_env::subshell::BlockSignals + yash_env::system::concurrency::WaitForSignals + yash_env::system::concurrency::WriteAll + yash_env::trap::SignalSystem`
  in addition to the existing bounds on `S`, and no longer requires
  `S: yash_env::system::Sigaction + yash_env::system::Sigmask`.
- The following functions now require the bound
  `S: yash_env::system::Isatty + yash_env::system::concurrency::WriteAll` instead of
  `S: yash_env::system::Isatty + yash_env::system::Fcntl + yash_env::system::Write`:
    - `alias::main`
    - `break::main`
    - `cd::assign::set_oldpwd`
    - `cd::assign::set_pwd`
    - `cd::chdir::report_failure`
    - `cd::print::print_path`
    - `common::output`
    - `common::report::report`
    - `common::report::report_failure`
    - `common::report::report_error`
    - `common::report::report_simple`
    - `common::report::report_simple_failure`
    - `common::report::report_simple_error`
    - `common::report::syntax_error`
    - `continue::main`
    - `exit::main`
    - `export::main`
    - `getopts::main`
    - `readonly::main`
    - `return::main`
    - `shift::main`
    - `source::syntax::Error::report`
    - `typeset::main`
    - `unalias::main`
    - `unset::main`
- Likewise, the bound `S: yash_env::system::Fcntl + yash_env::system::Write` has
  been replaced with `S: yash_env::system::WriteAll` for the following functions
  while other bounds remain unchanged:
    - `bg::main`
    - `cd::main`
    - `command::Identify::execute`
    - `eval::main`
    - `jobs::main`
    - `kill::Command::execute`
    - `kill::main`
    - `kill::print::execute`
    - `kill::send::execute`
    - `pwd::main`
    - `read::input::read`
    - `read::main`
    - `times::main`
    - `type::main`
    - `ulimit::main`
    - `umask::main`
- In the following functions, the bound
  `S: yash_env::system::Fcntl + yash_env::system::Write` has been removed and the bound
  `S: yash_env::system::concurrency::WriteAll + yash_env::trap::SignalSystem`
  has been added while other bounds remain unchanged:
    - `exec::main`
    - `set::main`
- In the following functions, the bound
  `S: yash_env::system::Fcntl + yash_env::system::Write` has been removed and the bound
  `S: std::clone::Clone + yash_env::system::concurrency::WriteAll`
  has been added while other bounds remain unchanged:
    - `source::Command::execute`
    - `source::main`
- In the following functions, the bound
  `S: yash_env::system::Fcntl + yash_env::system::Write` has been removed and the bound
  `S: yash_env::system::concurrency::WaitForSignals + yash_env::system::concurrency::WriteAll + yash_env::trap::SignalSystem`
  has been added:
    - `command::Command::execute`
    - `command::Invoke::execute`
    - `command::main`
    - `fg::main`
- In the following functions, the bound
  `S: yash_env::system::Sigaction + yash_env::system::Sigmask` has been removed and the bound
  `S: yash_env::subshell::BlockSignals + yash_env::job::RunBlocking + yash_env::job::RunUnblocking`
  has been added while other bounds remain unchanged:
    - `command::Command::execute`
    - `command::Invoke::execute`
    - `command::main`
- In the `fg::main` function, the bound
  `S: yash_env::system::Sigaction + yash_env::system::Sigmask` has been removed and the bound
  `S: yash_env::job::RunBlocking` has been added while other bounds remain unchanged.
- In the `set::main` function, the bound
  `S: yash_env::system::Sigaction + yash_env::system::Sigmask` has been removed and the bound
  `S: yash_env::job::RunBlocking + yash_env::job::RunUnblocking` has been added while other bounds remain unchanged.
- The `exec::main` function no longer requires
  `S: yash_env::system::Sigaction + yash_env::system::Sigmask`.
- In the `trap::Command::execute` function, the bound
  `S: yash_env::system::Sigaction + yash_env::system::Sigmask` has been removed and the bound
  `S: yash_env::trap::SignalSystem` has been added while other bounds remain unchanged.
- In the `trap::main` function, the bound
  `S: yash_env::system::Fcntl + yash_env::system::Isatty + yash_env::system::Sigaction + yash_env::system::Sigmask + yash_env::system::Write` has been removed and the bound
  `S: yash_env::system::Isatty + yash_env::trap::SignalSystem + yash_env::system::concurrency::WriteAll` has been added while other bounds remain unchanged.
- In the following functions, the bound
  `S: yash_env::system::Sigaction + yash_env::system::Sigmask` has been removed and the bound
  `S: yash_env::system::concurrency::WaitForSignals + yash_env::trap::SignalSystem` has been added while other bounds remain unchanged:
    - `wait::core::wait_for_any_job_or_trap`
    - `wait::status::wait_while_running`
- In the following functions, the bound
  `S: yash_env::system::Fcntl + yash_env::system::Sigaction + yash_env::system::Sigmask + yash_env::system::Write` has been removed and the bound
  `S: yash_env::system::concurrency::WaitForSignals + yash_env::trap::SignalSystem` has been added while other bounds remain unchanged:
    - `wait::main`
    - `wait::Command::execute`
- Public dependency versions:
    - yash-env 0.13.0 → 0.14.0
    - yash-semantics (optional) 0.15.0 → 0.16.0

### Removed

- The following formerly deprecated functions have been removed:
    - `unset::semantics::report_functions_error`
    - `unset::semantics::report_variables_error`
    - `unset::semantics::unset_functions_error_message`
    - `unset::semantics::unset_variables_error_message`

## [0.16.0] - 2026-04-29

### Changed

- Revised some panic messages to be more informative.
- Public dependency versions:
    - yash-env 0.12.0 → 0.13.0
    - yash-semantics (optional) 0.14.0 → 0.15.0

## [0.15.0] - 2026-02-04

### Changed

- Public dependency versions:
    - yash-env 0.11.0 → 0.12.0
    - yash-semantics (optional) 0.13.0 → 0.14.0
- The `kill::Command::Print::signals` field now contains a vector of `Field`
  instead of a vector of `(Signal, Field)` tuples. The `signals` parameter to
  `kill::print::print` and `kill::print::execute` has also been changed
  accordingly.
- The `kill::Command::Send::signal` field now contains a `RawNumber` instead of
  a `Signal`. The `signal` parameter to `kill::send::execute` has also been
  changed accordingly.
- The `kill::print::InvalidSignal` struct is now a tuple struct that only
  contains a `Field`. The `signal` field has been removed.
- The `kill::syntax::parse_signal` function now takes a `system: &S where S:
  yash_env::system::Signals` parameter and returns
  `Option<yash_env::signal::RawNumber>` instead of `Option<Signal>`. It now
  requires the system object to validate signal names using the system's signal
  configuration.
- The `kill::syntax::parse` function now requires `S: yash_env::system::Signals`
  bound on its generic type parameter.
- The `trap::syntax::interpret` function now takes one more argument,
  `system: &S where S: yash_env::system::Signals`, to check the validity of
  signal names and numbers.
- The `trap::Command` now uses `yash_env::trap::Condition` instead of
  `trap::CondSpec` to represent conditions.

### Removed

- The `kill::Signal` enum has been removed. Signals are now represented using
  `RawNumber` and `Number` from the `yash_env::signal` module.
- The `trap::CondSpec` enum has been removed. Use `yash_env::trap::Condition`
  instead.

### Fixed

- `kill::syntax::Error::to_report` now correctly formats error messages for
  invalid options and signal specifications.

## [0.14.0] - 2026-01-16

### Added

- `iter`: This function returns an iterator over all built-in commands.

### Changed

- Public dependency versions:
    - Rust 1.86.0 → 1.87.0
    - yash-env 0.10.0 → 0.11.0
    - yash-semantics (optional) 0.12.0 → 0.13.0
- Many types and functions now take type parameters representing the required
  system interface due to the introduction of the type parameter to `Env` in
  the `yash-env` crate.
- `ulimit::set::set` now requires
  `E: yash_env::system::resource::GetRlimit + yash_env::system::resource::SetRlimit`
  instead of `E: ulimit::set::Env`.
- `kill::print::print` and `kill::Signal::to_name_and_number` now only require
  `S: yash_env::system::System` instead of `S: yash_env::system::SystemEx`.

### Removed

- `BUILTINS` has been removed because the `Builtin` struct now has a type
  parameter that prevents declaration of the constant. Use the new `iter`
  function to list all built-in utilities instead.
- The `ulimit::set::Env` trait has been removed in favor of using the
  `yash_env::system::resource::GetRlimit` and
  `yash_env::system::resource::SetRlimit` traits directly.

## [0.13.0] - 2025-11-26

### Changed

- `set` built-in now requires a `yash_env::parser::IsName` instance to be
  available in the environment's `any` storage. This instance is used to check
  if a variable name is valid when printing variables.
- Public dependency versions:
    - yash-env 0.9.2 → 0.10.0
    - yash-semantics (optional) 0.11.0 → 0.12.0

### Removed

- The following deprecated items in the `common` module have been removed in
  favor of the corresponding functions in the `common::report` module:
    - `prepare_report_message_and_divert`
    - `report`
    - `report_failure`
    - `report_error`
    - `report_simple`
    - `report_simple_error`
    - `report_simple_failure`
    - `syntax_error`
    - `to_single_message`
- The following deprecated methods have been removed in favor of the `to_report`
  method:
    - `getopts::report::Error::to_message` method
    - `kill::syntax::Error::to_message` method
    - `read::input::Error::to_message` method
    - `read::syntax::Error::to_message` method
    - `unalias::syntax::Error::to_message` method
- `unalias::to_message` has been removed in favor of `merge_reports`.
- The following implementations have been removed in favor of the `Report`-based
  error reporting:
    - `impl<'a> From<&'a command::syntax::Error> for yash_env::source::pretty::Message<'a>`
    - `impl<'a> From<&'a read::input::Error> for yash_env::source::pretty::Message<'a>`
    - `impl<'a> From<&'a read::syntax::Error> for yash_env::source::pretty::Message<'a>`
    - `impl<'a> From<&'a unalias::syntax::Error> for yash_env::source::pretty::Message<'a>`
    - `impl yash_env::source::pretty::MessageBase for alias::semantics::Error`
    - `impl yash_env::source::pretty::MessageBase for break::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for cd::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for cd::target::TargetError`
    - `impl yash_env::source::pretty::MessageBase for command::identify::NotFound`
    - `impl yash_env::source::pretty::MessageBase for common::syntax::ConflictingOptionError`
    - `impl yash_env::source::pretty::MessageBase for common::syntax::ParseError`
    - `impl yash_env::source::pretty::MessageBase for kill::print::InvalidSignal`
    - `impl yash_env::source::pretty::MessageBase for kill::send::TargetError`
    - `impl yash_env::source::pretty::MessageBase for kill::send::UnsupportedSignal`
    - `impl yash_env::source::pretty::MessageBase for pwd::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for set::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for times::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for trap::Error`
    - `impl yash_env::source::pretty::MessageBase for trap::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for typeset::AssignReadOnlyError`
    - `impl yash_env::source::pretty::MessageBase for typeset::ExecuteError`
    - `impl yash_env::source::pretty::MessageBase for typeset::syntax::InterpretError`
    - `impl yash_env::source::pretty::MessageBase for typeset::syntax::ParseError`
    - `impl yash_env::source::pretty::MessageBase for ulimit::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for umask::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for unalias::semantics::Error`
    - `impl yash_env::source::pretty::MessageBase for unset::syntax::Error`
    - `impl yash_env::source::pretty::MessageBase for wait::search::AmbiguousJobId`
    - `impl yash_env::source::pretty::MessageBase for wait::syntax::Error`

## [0.12.0] - 2025-11-07

### Changed

- The `BUILTINS` array now includes the `command`, `eval`, `exec`, `read`,
  `source`, `type`, and `wait` built-ins regardless of whether the
  `yash-semantics` feature is enabled. These built-ins now require certain
  instances to be available in the environment's `any` storage to function
  properly.
- The `command` built-in now requires a `yash_env::semantics::command::RunFunction`
  instance to be available in the environment's `any` storage. This instance is
  used to invoke shell functions in the `command::Invoke::execute` method.
- The `command` built-in now requires a `yash_env::parser::IsKeyword` instance to
  be available in the environment's `any` storage. This instance is used to
  check if an argument word is a reserved word (keyword).
- The `eval` built-in now requires a `yash_env::semantics::RunReadEvalLoop`
  instance to be available in the environment's `any` storage. This instance is
  used to run the read-eval loop in the `eval::main` function.
- The `read` built-in now requires a `yash_env::prompt::GetPrompt` instance to
  be available in the environment's `any` storage. This instance is used to
  generate prompts when reading input in the `read::input::read` function.
- The `source` built-in now requires a `yash_env::semantics::RunReadEvalLoop`
  instance to be available in the environment's `any` storage. This instance is
  used to run the read-eval loop in the `source::Command::execute` function.
- The `wait` built-in now requires a `yash_env::trap::RunSignalTrapIfCaught`
  instance to be available in the environment's `any` storage. This instance is
  used to handle trapped signals while waiting for jobs in the
  `wait::core::wait_for_any_job_or_trap` function.
- The `enumset` dependency is no longer optional and is always included.
- Public dependency versions:
    - yash-env 0.9.0 → 0.9.2
    - yash-semantics (optional) 0.10.0 → 0.11.0

### Removed

- The `yash-semantics` feature flag is no longer enabled by default.
- The `yash-prompt` feature flag has been removed. This crate no longer depends
  on the `yash-prompt` crate directly.
- The `read::prompt` module has been removed. It was empty and unused.
- Public dependency:
    - yash-syntax 0.16.0
- Private dependency:
    - yash-prompt 0.7.0 (optional)

## [0.11.0] - 2025-10-13

### Added

- The new module `common::report` provides utility functions for creating and
  printing error and failure messages. These functions replace the deprecated
  functions in the `common` module. The new functions operate on the
  `yash_syntax::source::pretty::Report` type instead of the deprecated
  `yash_syntax::source::pretty::Message` type.
    - `prepare_report_message_and_divert`
    - `report`
    - `report_failure`
    - `report_error`
    - `report_simple`
    - `report_simple_failure`
    - `report_simple_error`
    - `syntax_error`
    - `merge_reports`
- The following types now implement the `to_report` method that converts an
  instance to a `yash_syntax::source::pretty::Report`. They also implement the
  `From<&Self>` trait for `yash_syntax::source::pretty::Report`.
    - `alias::semantics::Error`
    - `break::syntax::Error`
    - `cd::syntax::Error`
    - `cd::target::TargetError`
    - `command::identify::NotFound`
    - `command::syntax::Error`
    - `common::syntax::ConflictingOptionError`
    - `common::syntax::ParseError`
    - `getopts::report::Error`
    - `kill::print::InvalidSignal`
    - `kill::syntax::Error`
    - `pwd::semantics::Error`
    - `pwd::syntax::Error`
    - `read::input::Error`
    - `read::syntax::Error`
    - `set::syntax::Error`
    - `source::syntax::Error`
    - `typeset::AssignReadOnlyError`
    - `typeset::ExecuteError`
    - `typeset::syntax::InterpretError`
    - `typeset::syntax::ParseError`
    - `trap::Error`
    - `trap::syntax::Error`
    - `ulimit::syntax::Error`
    - `umask::syntax::Error`
    - `unalias::semantics::Error`
    - `unalias::syntax::Error`
    - `unset::semantics::UnsetFunctionsError`
    - `unset::semantics::UnsetVariablesError`
    - `unset::syntax::Error`
    - `wait::search::AmbiguousJobId`
    - `wait::syntax::Error`

### Changed

- `unset::semantics::unset_variables` now returns a vector of
  `UnsetVariablesError` instead of a `Result<(), _>`.
- `unset::semantics::unset_functions` now returns a vector of
  `UnsetFunctionsError` instead of a `Result<(), _>`.
- `unalias::syntax::Error::ConflictingOptionAndOperand` now contains the
  locations of both the `-a` option and the first operand.
- Public dependency versions:
    - yash-env 0.8.1 → 0.9.0
    - yash-semantics (optional) 0.9.0 → 0.10.0
    - yash-syntax 0.15.2 → 0.16.0
- Private dependency versions:
    - yash-prompt (optional) 0.6.0 → 0.7.0

### Deprecated

- The following functions in the `common` module are now deprecated. Use the
  corresponding functions in the new `common::report` module instead.
    - `arrange_message_and_divert` (use `prepare_report_message_and_divert`)
    - `report` (use `report`)
    - `report_failure` (use `report_failure`)
    - `report_error` (use `report_error`)
    - `report_simple` (use `report_simple`)
    - `report_simple_failure` (use `report_simple_failure`)
    - `report_simple_error` (use `report_simple_error`)
    - `syntax_error` (use `syntax_error`)
    - `to_single_message` (use `merge_reports`)
- The following methods are now deprecated. Use the `to_report` method
  instead.
    - `getopts::report::Error::to_message`
    - `kill::syntax::Error::to_message`
    - `read::input::Error::to_message`
    - `read::syntax::Error::to_message`
- The following functions are now deprecated. Use the `merge_reports` function
  and the functions in the `common::report` module instead.
    - `unset::semantics::report_functions_error`
    - `unset::semantics::report_variables_error`
    - `unset::semantics::unset_functions_error_message`
    - `unset::semantics::unset_variables_error_message`

## [0.10.0] - 2025-09-23

### Added

- `impl yash_semantics::command_search::ClassifyEnv for command::search::SearchEnv<'_>`

### Changed

- Public dependency versions:
    - yash-env 0.8.0 → 0.8.1
    - yash-semantics (optional) 0.8.1 → 0.9.0
    - yash-syntax 0.15.1 → 0.15.2

### Removed

- `impl yash_semantics::command_search::SearchEnv for command::search::SearchEnv<'_>`

## [0.9.1] - 2025-09-20

### Added

- The `return` built-in now supports the `--no-return` option as a synonym of
  `-n`, which returns the specified exit status without actually returning from
  the current function or script.

### Changed

- Public dependency versions:
    - yash-semantics (optional) 0.8.0 → 0.8.1
    - yash-syntax 0.15.0 → 0.15.1

### Fixed

- The `eval`, `exit`, `export`, `readonly`, `return`, `shift`, and `typeset`
  built-ins now correctly handle the `--` separator between options and
  operands.
- The `export`, `readonly`, and `typeset` built-ins now correctly print the `--`
  separator when the name of a variable or function starts with `-`.
- The `jobs` built-in no longer panics when reporting the same finished job more
  than once in a single invocation.

## [0.9.0] - 2025-05-11

### Added

- The new constant `cd::EXIT_STATUS_ASSIGN_ERROR` represents the exit
  status returned by the `cd` built-in when the `$PWD` or `$OLDPWD` variable is
  read-only.

### Changed

- Public dependency versions:
    - yash-env 0.7.1 → 0.8.0
    - yash-semantics (optional) 0.7.1 → 0.8.0
    - yash-syntax 0.14.1 → 0.15.0
- Private dependency versions:
    - yash-prompt (optional) 0.5.0 → 0.6.0

### Fixed

- The `cd` built-in now returns exit status 1 when the `$PWD` or `$OLDPWD`
  variable cannot be updated because it is read-only. The new constant
  `cd::EXIT_STATUS_ASSIGN_ERROR` represents this exit status. The `cd::main`
  function now returns a result that includes this exit status.
  This fix reflects the requirements in POSIX.1-2024 XBD 8.1.

## [0.8.0] - 2025-05-03

### Added

- The `getopts::report::Error` and `read::syntax::Error` enums now have the
  `InvalidVariableName` variant, which indicates that the variable name is
  invalid.

### Changed

- The `getopts::report::Error` enum now has the `InvalidVariableName` variant, which
  indicates that the variable name is invalid.
- Public dependency versions:
    - yash-env 0.7.0 → 0.7.1
    - yash-semantics (optional) 0.7.0 → 0.7.1
    - yash-syntax 0.14.0 → 0.14.1

### Fixed

- The `getopts` built-in now fails when the second operand is not a valid
  variable name. The `getopts::model::Result::report` function now returns the
  `InvalidVariableName` error in this case.
- The `read` built-in now fails when a specified variable name contains an `=`
  character. The `read::syntax::parse` function returns the
  `InvalidVariableName` error in this case.
- The `export`, `readonly`, and `typeset` built-ins no longer print variables
  with a name containing an `=` character.
  The `typeset::PrintVariables::execute` function now ignores such variables.
- The `set` built-in without arguments no longer prints variables that have an
  invalid name. The `set::main` function now excludes such variables from the
  output.

## [0.7.0] - 2025-04-26

### Changed

- The `true`, `false`, and `pwd` built-ins are now substitutive, as specified in
  POSIX.1-2024.
    - In the `BUILTINS` array, these built-ins now have the `Type::Substitutive`
      type.
- The `exec` built-in implementation (`exec::main`) now accepts the `--`
  separator between options and operands, as required by POSIX.1-2024.
- As a small optimization, the `fg` built-in implementation (`fg::main`) now
  uses `yash_env::system::System::tcsetpgrp` instead of
  `yash_env::system::SystemEx::tcsetpgrp_without_block` to bring jobs to the
  foreground.
- Public dependency versions:
    - Rust 1.85.0 → 1.86.0
    - yash-env 0.6.0 → 0.7.0
    - yash-semantics (optional) 0.6.0 → 0.7.0
- Private dependency versions:
    - yash-prompt (optional) 0.4.0 → 0.5.0

## [0.6.0] - 2025-03-23

### Summary

The `cd` built-in now supports the `-e` (`--ensure-pwd`) option, which ensures
that the `$PWD` variable is set to the actual current working directory after
changing the working directory.

The `cd` built-in now errors out when a given operand is an empty string.

The command `kill -l` now shows signals in the ascending order of their numbers.

The `read` built-in now supports the `-d` (`--delimiter`) option, which allows
specifying a delimiter character to terminate the input.

The `read` built-in now returns a more specific exit status depending on the
cause of the error. It also rejects an input containing a null byte.

The `set` bulit-in now suspends itself when the `-m` option is enabled in the
background.

The `trap` built-in now implements the POSIX.1-2024 behavior of showing signal
dispositions that are not explicitly set by the user. It also supports the `-p`
(`--print`) option.

The `wait` built-in no longer treats suspended jobs as terminated jobs.

### Added

- `common::report`, `common::report_simple`
    - These functions are generalizations of the existing `report_failure`,
      `report_error`, `report_simple_failure`, and `report_simple_error`
      functions that allow returning a custom exit status.
- `cd::EXIT_STATUS_SUCCESS`, `cd::EXIT_STATUS_STALE_PWD`,
  `cd::EXIT_STATUS_CHDIR_ERROR`, `cd::EXIT_STATUS_UNSET_VARIABLE`, and
  `cd::EXIT_STATUS_SYNTAX_ERROR`
    - These constants represent exit statuses that can be returned by the `cd`
      built-in.
- `cd::Command::ensure_pwd`
    - This field represents the new `-e` option of the `cd` built-in.
- `cd::syntax::Error::EnsurePwdNotPhysical`
    - This error variant represents a syntax error that occurs when the `-e`
      option is specified without the `-P` option.
- `cd::syntax::Error::EmptyOperand`
    - This error variant represents a syntax error that occurs when an operand
      is an empty string.
- `cd::target::TargetError::exit_status`
    - This method returns the exit status corresponding to the error.
- `read::EXIT_STATUS_SUCCESS`, `read::EXIT_STATUS_EOF`,
  `read::EXIT_STATUS_ASSIGN_ERROR`, `read::EXIT_STATUS_READ_ERROR`,
  `read::EXIT_STATUS_SYNTAX_ERROR`
    - These constants represent exit statuses that can be returned by the `read`
      built-in.
- `read::Command::delimiter`
    - This field represents the new `-d` option of the `read` built-in.
- `read::syntax::Error::MultibyteDelimiter`
    - This error variant represents an error that occurs when a multibyte
      character is specified as a delimiter.
- `trap::Command::PrintAll::include_default`
    - This field represents the new `-p` option of the `trap` built-in used
      without operands.
- `trap::Command::Print`
    - This variant represents the new `-p` option of the `trap` built-in used
      with operands.
- `trap::syntax::OPTION_SPECS`
    - This array slice represents the option specifications of the `trap`
      built-in.
- `trap::display_all_traps`
    - This function is an extended version of `trap::display_traps` that shows
      traps including ones that have the default action.

### Changed

- The `cd::chdir::report_failure` function now returns a result with
  `EXIT_STATUS_CHDIR_ERROR`.
- The `cd::assign::new_pwd` function now returns `Result<PathBuf, Errno>` instead
  of `PathBuf`. Previously, it returned an empty `PathBuf` on failure.
- The `fg::main` and `bg::main` functions now error out if job control is not
  enabled.
- The `fg::main` function now returns with `Divert::Interrupt` when the resumed
  job is suspended.
- The `fg::main` function no longer errors out if `yash_env::Env::get_tty`
  fails.
- The `kill::print::print` function now shows signals in the ascending order of
  their numbers when given no signals.
- The `read::syntax::parse` function now accepts the `-d` (`--delimiter`) option.
- The `read::input::read` function now takes one more argument, `delimiter`, to
  specify the delimiter character.
- The `read::main` function now returns a more specific exit status depending on
  the cause of the error. It now returns `EXIT_STATUS_READ_ERROR` when finding a
  null byte in the input.
- The `set::main` function now internally calls `yash_env::Env::ensure_foreground`
  when the `-m` option is enabled.
- The `trap::syntax::interpret` function now supports the `-p` option.
- The output of the `trap` built-in now includes not only user-defined traps but
  also signal dispositions that are not explicitly set by the user.
- The `wait` built-in no longer treats suspended jobs as terminated jobs. When
  waiting for a suspended job, the built-in now waits indefinitely until the job
  is resumed and finished.
- Public dependency versions:
    - Rust 1.82.0 → 1.85.0
    - yash-env 0.5.0 → 0.6.0
    - yash-semantics (optional) 0.5.0 → 0.6.0
    - yash-syntax 0.13.0 → 0.14.0
- Private dependency versions:
    - itertools 0.13.0 → 0.14.0
    - yash-prompt (optional) 0.3.0 → 0.4.0

## [0.5.0] - 2024-12-14

### Changed

- Public dependency versions:
    - yash-env 0.4.0 → 0.5.0
    - yash-semantics (optional) 0.4.0 → 0.5.0
    - yash-syntax 0.12.0 → 0.13.0
- Private dependency versions:
    - yash-prompt (optional) 0.2.0 → 0.3.0

## [0.4.1] - 2024-12-14

### Changed

- The `bg` built-in now updates the `!` special parameter (which is backed by
  `yash_env::job::JobList::last_async_pid`) to the process ID of the background
  job, as required by POSIX.1-2024.
- The `exec` built-in no longer exits the shell when the specified command is
  not found in an interactive shell, as required by POSIX.1-2024.
- Public dependency versions:
    - Rust 1.79.0 → 1.82.0
- Private dependency versions
    - thiserror 1.0.47 → 2.0.4

## [0.4.0] - 2024-09-29

### Added

- This crate now builds on non-Unix platforms.

### Changed

- All APIs that handle `std::path::Path` and `std::path::PathBuf` now use
  `yash_env::path::Path` and `yash_env::path::PathBuf` instead.
    - `cd::assign::new_pwd`
    - `cd::assign::set_pwd`
    - `cd::canonicalize::NonExistingDirectoryError::missing`
    - `cd::canonicalize::canonicalize`
    - `cd::cdpath::search`
    - `cd::chdir::chdir`
    - `cd::chdir::failure_message`
    - `cd::chdir::report_failure`
    - `cd::print::print_path`
    - `cd::shorten::shorten`
    - `cd::target::TargetError::NonExistingDirectory::missing`
    - `cd::target::TargetError::NonExistingDirectory::target`
    - `cd::target::target`
- The `trap::Command::execute` method now allows modifying the trap for signals
  that were ignored on the shell startup if the shell is interactive.
- The `ulimit::Error::Unknown` variant now contains a `yash_env::system::Errno`
  instead of a `std::io::Error`.
- The `getrlimit` and `setrlimit` methods of the `ulimit::set::Env` trait now
  return an error of type `Errno` instead of a `std::io::Error`.
- The `show_one` and `show_all` functions in the `ulimit::show` module now takes
  a function that returns an error of type `Errno` instead of `std::io::Error`.
- Public dependency versions:
    - Rust 1.77.0 → 1.79.0
    - yash-env 0.2.0 → 0.4.0
    - yash-semantics (optional) 0.3.0 → 0.4.0
    - yash-syntax 0.10.0 → 0.12.0
- Private dependency versions:
    - yash-prompt (optional) 0.1.0 → 0.2.0

## [0.3.0] - 2024-07-13

### Added

- Private dependencies:
    - yash-prompt 0.1.0 (optional)

### Changed

- Public dependency versions:
    - Rust 1.75.0 → 1.77.0
    - yash-semantics 0.2.0 → 0.3.0
    - yash-syntax 0.9.0 → 0.10.0
- Private dependency versions:
    - itertools 0.11.0 → 0.13.0

### Fixed

- The read built-in now shows a prompt when reading a continued line.
- The source built-in now echoes the input when the verbose shell option is set.
- The break and continue built-ins now return `ExitStatus::ERROR` for syntax
  errors and `ExitStatus::FAILURE` for semantic errors. Previously, they always
  returned `ExitStatus::ERROR` for both types of errors, while the documentation
  stated that they returned `ExitStatus::FAILURE` for semantic errors.
- The set built-in no longer enables stopper handlers (see
  `yash_env::trap::TrapSet`) when invoked with the `-m` option in a subshell of
  an interactive shell. Previously, it enabled stopper handlers in such cases,
  which was inconsistent with the job control behavior implemented in the
  `yash-semantics` crate.

## [0.2.0] - 2024-06-09

### Added

- `impl Default for common::syntax::OptionSpec`
- `kill::Signal`
- `kill::syntax::parse_signal`
- `kill::print::InvalidSignal`
- Support for real-time signals in the kill built-in
- `trap::CondSpec`
- `trap::Error`
- `trap::ErrorCause`

### Changed

- Public dependency versions
    - yash-env 0.1.0 → 0.2.0
    - yash-semantics 0.1.0 → 0.2.0
    - yash-syntax 0.8.0 → 0.9.0
- `kill::syntax::parse_signal` now returns an `Option<kill::Signal>` instead of
  `Option<Option<yash_env::trap::Signal>>`
- `kill::send::execute` now additionally takes the
  `signal_origin: Option<&Field>` argument.
- `kill::print::print` now additionally takes the `system: &SystemEx` argument
  and returns `Result<String, Vec<InvalidSignal>>` (previously `String`).
- `kill::Command::Send::signal` is now a `kill::Signal`
  (previously `Option<yash_env::trap::Signal>`).
- `kill::Command::Send` now has a `signal_origin: Option<Field>` field.
- `kill::Command::Print::signals` is now a `Vec<kill::Signal>`
  (previously `Vec<yash_env::trap::Signal>`).
- `trap::Command::SetAction::conditions` is now a `Vec<(CondSpec, Field)>`
  (previously `Vec<(Condition, Field)>`).
- `trap::Command::execute` now returns `Result<String, Vec<Error>>`
  (previously `Result<String, Vec<(SetActionError, Condition, Field)>>`).
- `trap::display_traps` is now marked `#[must_use]`.
- `trap::display_traps` is now additionally takes a
  `yash_env::trap::SignalSystem` argument.
- `wait::core::Error::Trapped` now contains a `yash_env::signal::Number`
  instead of a `yash_env::trap::Signal`.

### Removed

- `kill::syntax::parse_signal_name`
- `kill::syntax::parse_signal_name_or_number`

## [0.1.0] - 2024-04-13

### Added

- Initial implementation of the `yash-builtin` crate

[0.28.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.28.0
[0.27.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.27.0
[0.26.2]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.26.2
[0.26.1]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.26.1
[0.26.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.26.0
[0.25.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.25.0
[0.24.3]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.24.3
[0.24.2]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.24.2
[0.24.1]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.24.1
[0.24.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.24.0
[0.23.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.23.0
[0.22.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.22.0
[0.21.1]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.21.1
[0.21.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.21.0
[0.20.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.20.0
[0.19.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.19.0
[0.18.2]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.18.2
[0.18.1]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.18.1
[0.18.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.18.0
[0.17.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.17.0
[0.16.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.16.0
[0.15.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.15.0
[0.14.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.14.0
[0.13.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.13.0
[0.12.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.12.0
[0.11.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.11.0
[0.10.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.10.0
[0.9.1]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.9.1
[0.9.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.9.0
[0.8.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.8.0
[0.7.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.7.0
[0.6.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.6.0
[0.5.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.5.0
[0.4.1]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.4.1
[0.4.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.4.0
[0.3.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.3.0
[0.2.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.2.0
[0.1.0]: https://github.com/magicant/yash-rs/releases/tag/yash-builtin-0.1.0
