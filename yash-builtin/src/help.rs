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

//! Help built-in
//!
//! This module implements the `help` built-in, which prints the help message
//! of built-ins. Given no operand, the built-in instead lists the built-ins in
//! [`Env::builtins`] with their summaries.
//!
//! The help information of built-ins is kept in a table stored in
//! [`Env::any`]. The table initially contains the help of the built-ins
//! defined in this crate. Built-ins defined outside this crate can be given
//! help with [`register`].
//!
//! The same table is used by [`print_help_of_current_builtin`], which prints the
//! help of a built-in invoked with the `--help` option. See the
//! [`common::help`](crate::common::help) module for how to give a built-in
//! help.

use crate::common::help::{
    BuiltinHelp, HELP_OPTION, Help, OptionSpecsWithHelp, WithHelp, parse_arguments_with_help,
    print_help_of_current_builtin,
};
use crate::common::output;
use crate::common::report::{merge_reports, report_error, report_failure};
use crate::common::syntax::Mode;
use std::collections::HashMap;
use std::fmt::Write as _;
use yash_env::Env;
use yash_env::semantics::Field;
use yash_env::source::pretty::{Footnote, FootnoteType, Report, ReportType, Snippet};
use yash_env::system::Isatty;
use yash_env::system::concurrency::WriteAll;
use yash_quote::quoted;

const OPTION_SPECS: OptionSpecsWithHelp = OptionSpecsWithHelp::new(&[HELP_OPTION]);

/// Help information of the `help` built-in
pub const HELP: &dyn Help = &BuiltinHelp {
    summary: "print the help of built-ins",
    usage: &["help [NAME...]"],
    options: OPTION_SPECS.get(),
    manual_page_name: "help",
};

/// Text that begins the output of the `help` built-in given no operand
const INTRODUCTION: &str = "\
This is yash-rs, a command-line shell. To run a command, type its name followed
by any arguments, separated by spaces, and press Enter. See
<https://magicant.github.io/yash-rs/> for the manual.
";

/// Text shown in place of the summary of a built-in that has no help
const NO_HELP: &str = "(no help available)";

/// Table of help information keyed by the name of the built-in
#[derive(Clone)]
struct HelpTable(HashMap<&'static str, &'static dyn Help>);

impl Default for HelpTable {
    fn default() -> Self {
        Self(HashMap::from([
            (".", crate::source::HELP),
            (":", crate::colon::HELP),
            ("[", crate::test::HELP),
            ("alias", crate::alias::HELP),
            ("bg", crate::bg::HELP),
            ("break", crate::r#break::HELP),
            ("cd", crate::cd::HELP),
            ("command", crate::command::HELP),
            ("continue", crate::r#continue::HELP),
            ("echo", crate::echo::HELP),
            ("eval", crate::eval::HELP),
            ("exec", crate::exec::HELP),
            ("exit", crate::exit::HELP),
            ("export", crate::export::HELP),
            ("false", crate::r#false::HELP),
            ("fg", crate::fg::HELP),
            ("getopts", crate::getopts::HELP),
            ("help", HELP),
            ("jobs", crate::jobs::HELP),
            ("kill", crate::kill::HELP),
            ("printf", crate::printf::HELP),
            ("pwd", crate::pwd::HELP),
            ("read", crate::read::HELP),
            ("readonly", crate::readonly::HELP),
            ("return", crate::r#return::HELP),
            ("set", crate::set::HELP),
            ("shift", crate::shift::HELP),
            ("source", crate::source::HELP),
            ("test", crate::test::HELP),
            ("times", crate::times::HELP),
            ("trap", crate::trap::HELP),
            ("true", crate::r#true::HELP),
            ("type", crate::r#type::HELP),
            ("typeset", crate::typeset::HELP),
            ("ulimit", crate::ulimit::HELP),
            ("umask", crate::umask::HELP),
            ("unalias", crate::unalias::HELP),
            ("unset", crate::unset::HELP),
            ("wait", crate::wait::HELP),
        ]))
    }
}

fn table<S>(env: &mut Env<S>) -> &mut HashMap<&'static str, &'static dyn Help> {
    &mut env.any.get_or_insert_with(Box::<HelpTable>::default).0
}

/// Registers the help information of a built-in.
///
/// The `help` built-in prints the registered help for the built-in named
/// `name`, and so does the built-in itself if it accepts the `--help` option.
/// If help has already been registered for the name, it is replaced.
///
/// The help of the built-ins defined in this crate is registered by default,
/// so this function is needed only for built-ins defined elsewhere. Call it
/// when adding the built-in to [`Env::builtins`]. A `static` item of
/// [`BuiltinHelp`] can be passed as `help`.
pub fn register<S>(env: &mut Env<S>, name: &'static str, help: &'static dyn Help) {
    table(env).insert(name, help);
}

/// Appends the help message of a built-in to `message`.
///
/// The message begins with a line consisting of `name` and the summary,
/// followed by an empty line and the [body](Help::message).
fn append_message(message: &mut String, name: &str, help: &dyn Help) {
    message.push_str(name);
    message.push_str(": ");
    message.push_str(&help.summary());
    message.push_str("\n\n");
    message.push_str(&help.message());
}

fn no_help_report(operand: &Field) -> Report<'_> {
    let mut report = Report::new();
    report.r#type = ReportType::Error;
    report.title = "no help available".into();
    report.snippets = Snippet::with_primary_span(
        &operand.origin,
        format!("{}: not a built-in or has no help", operand.value).into(),
    );
    report.footnotes.push(Footnote {
        r#type: FootnoteType::Suggestion,
        label: format!(
            "try `man -k {}` to search the manual pages",
            quoted(&operand.value)
        )
        .into(),
    });
    report
}

/// Returns the text printed by the `help` built-in when given no operand.
///
/// The list reflects the built-ins available in [`Env::builtins`] rather than
/// those in the help table.
fn list_builtins<S>(env: &mut Env<S>) -> String {
    let mut names = env.builtins.keys().copied().collect::<Vec<_>>();
    names.sort_unstable();
    let width = names.iter().map(|name| name.len()).max().unwrap_or(0);

    let table = table(env);
    let mut list = format!("{INTRODUCTION}\nBuilt-in utilities:\n");
    for name in names {
        let summary = table
            .get(name)
            .map_or(NO_HELP.into(), |help| help.summary());
        writeln!(list, "  {name:width$}  {summary}").unwrap();
    }
    list.push_str("\nRun `help NAME` to see the details of a built-in.\n");
    list
}

/// Entry point of the `help` built-in
pub async fn main<S>(env: &mut Env<S>, args: Vec<Field>) -> crate::Result
where
    S: Isatty + WriteAll,
{
    let mode = Mode::with_env(env);
    let operands = match parse_arguments_with_help(OPTION_SPECS, mode, args) {
        Ok(WithHelp::Main((_, operands))) => operands,
        Ok(WithHelp::Help) => return print_help_of_current_builtin(env).await,
        Err(error) => return report_error(env, &error).await,
    };
    if operands.is_empty() {
        let list = list_builtins(env);
        return output(env, &list).await;
    }
    print(env, &operands).await
}

/// Prints the help of the built-ins named by `operands`.
///
/// This function reports an error for each operand that has no help.
pub(crate) async fn print<S>(env: &mut Env<S>, operands: &[Field]) -> crate::Result
where
    S: Isatty + WriteAll,
{
    let table = table(env);
    let mut message = String::new();
    let mut reports = Vec::new();
    for operand in operands {
        match table.get(operand.value.as_str()) {
            Some(&help) => {
                if !message.is_empty() {
                    message.push('\n');
                }
                append_message(&mut message, &operand.value, help);
            }
            None => reports.push(no_help_report(operand)),
        }
    }

    let output_result = output(env, &message).await;
    let error_result = match merge_reports(reports) {
        Some(report) => report_failure(env, report).await,
        None => crate::Result::default(),
    };
    output_result.max(error_result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt as _;
    use std::borrow::Cow;
    use std::collections::BTreeSet;
    use std::rc::Rc;
    use yash_env::VirtualSystem;
    use yash_env::semantics::ExitStatus;
    use yash_env::stack::{Builtin, Frame};
    use yash_env::system::Concurrent;
    use yash_env::test_helper::{assert_stderr, assert_stdout};

    fn env() -> (Env<Rc<Concurrent<VirtualSystem>>>, VirtualSystem) {
        let system = VirtualSystem::new();
        let env = Env::with_system(Rc::new(Concurrent::new(system.clone())));
        (env, system)
    }

    struct DummyHelp;

    impl Help for DummyHelp {
        fn summary(&self) -> Cow<'_, str> {
            Cow::Borrowed("dummy")
        }

        fn message(&self) -> Cow<'_, str> {
            Cow::Borrowed("dummy help\n")
        }
    }

    #[test]
    fn default_table_has_help_for_exactly_builtins_in_iter() {
        let builtin_names: BTreeSet<&str> = crate::iter::<Rc<Concurrent<VirtualSystem>>>()
            .map(|(name, _)| name)
            .collect();
        let help_names: BTreeSet<&str> = HelpTable::default().0.into_keys().collect();
        assert_eq!(
            help_names, builtin_names,
            "the default help table should cover the built-ins in crate::iter and no others"
        );
    }

    fn dummy_builtin() -> yash_env::builtin::Builtin<Rc<Concurrent<VirtualSystem>>> {
        yash_env::builtin::Builtin::new(yash_env::builtin::Type::Mandatory, |_, _| {
            Box::pin(std::future::ready(crate::Result::default()))
        })
    }

    #[test]
    fn lists_registered_builtins_without_operand() {
        let (mut env, system) = env();
        env.builtins.insert("foo", dummy_builtin());
        env.builtins.insert("a-long-name", dummy_builtin());
        env.builtins.insert("Z", dummy_builtin());
        register(&mut env, "foo", &DummyHelp);
        register(&mut env, "a-long-name", &DummyHelp);

        let result = main(&mut env, vec![]).now_or_never().unwrap();

        assert_eq!(result, crate::Result::default());
        assert_stdout(&system.state, |stdout| {
            assert_eq!(
                stdout,
                format!(
                    "{INTRODUCTION}\n\
                     Built-in utilities:\n  \
                     Z            (no help available)\n  \
                     a-long-name  dummy\n  \
                     foo          dummy\n\n\
                     Run `help NAME` to see the details of a built-in.\n"
                )
            );
        });
        assert_stderr(&system.state, |stderr| assert_eq!(stderr, ""));
    }

    #[test]
    fn listing_excludes_help_of_unregistered_builtin() {
        let (mut env, system) = env();

        let result = main(&mut env, vec![]).now_or_never().unwrap();

        assert_eq!(result, crate::Result::default());
        assert_stdout(&system.state, |stdout| {
            assert!(!stdout.contains("pwd"), "stdout = {stdout:?}");
        });
    }

    #[test]
    fn prints_help_of_operand() {
        let (mut env, system) = env();

        let result = main(&mut env, Field::dummies(["help"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::default());
        assert_stdout(&system.state, |stdout| {
            assert!(stdout.starts_with("help: print the help of built-ins\n\nUsage:\n"))
        });
    }

    #[test]
    fn prints_registered_help() {
        let (mut env, system) = env();
        register(&mut env, "dummy", &DummyHelp);

        let result = main(&mut env, Field::dummies(["dummy"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::default());
        assert_stdout(&system.state, |stdout| {
            assert_eq!(stdout, "dummy: dummy\n\ndummy help\n")
        });
    }

    #[test]
    fn registered_help_replaces_existing_one() {
        let (mut env, system) = env();
        register(&mut env, "help", &DummyHelp);

        let result = main(&mut env, Field::dummies(["help"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::default());
        assert_stdout(&system.state, |stdout| {
            assert_eq!(stdout, "help: dummy\n\ndummy help\n")
        });
    }

    #[test]
    fn separates_messages_of_multiple_operands_with_empty_line() {
        let (mut env, system) = env();
        register(&mut env, "foo", &DummyHelp);
        register(&mut env, "bar", &DummyHelp);

        let result = main(&mut env, Field::dummies(["foo", "bar"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::default());
        assert_stdout(&system.state, |stdout| {
            assert_eq!(
                stdout,
                "foo: dummy\n\ndummy help\n\nbar: dummy\n\ndummy help\n"
            )
        });
    }

    #[test]
    fn prints_own_help_for_help_option() {
        let (mut env, system) = env();
        let mut env = env.push_frame(Frame::Builtin(Builtin {
            name: Field::dummy("help"),
            is_special: false,
        }));

        let result = main(&mut env, Field::dummies(["--help"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::default());
        assert_stdout(&system.state, |stdout| {
            assert!(
                stdout
                    .starts_with("help: print the help of built-ins\n\nUsage:\n  help [NAME...]\n"),
                "stdout = {stdout:?}"
            )
        });
    }

    #[test]
    fn reports_operand_without_help() {
        let (mut env, system) = env();

        let result = main(&mut env, Field::dummies(["foo"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::from(ExitStatus::FAILURE));
        assert_stdout(&system.state, |stdout| assert_eq!(stdout, ""));
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("foo"), "stderr = {stderr:?}");
            assert!(stderr.contains("man -k foo"), "stderr = {stderr:?}");
        });
    }

    #[test]
    fn prints_help_of_other_operands_after_operand_without_help() {
        let (mut env, system) = env();
        register(&mut env, "foo", &DummyHelp);
        register(&mut env, "bar", &DummyHelp);

        let result = main(&mut env, Field::dummies(["foo", "baz", "bar"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::from(ExitStatus::FAILURE));
        assert_stdout(&system.state, |stdout| {
            assert_eq!(
                stdout,
                "foo: dummy\n\ndummy help\n\nbar: dummy\n\ndummy help\n"
            )
        });
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("man -k baz"), "stderr = {stderr:?}");
        });
    }
}
