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

//! Execution of the `[[ ... ]]` conditional command

use crate::Handle as _;
use crate::Runtime;
use crate::expansion::attr::AttrChar;
use crate::expansion::attr_fnmatch::{apply_escapes, to_pattern_chars};
use crate::expansion::initial::evaluate_value;
use crate::expansion::{expand_word, expand_word_attr};
use crate::xtrace::{XTrace, print};
use std::fmt::Write as _;
use std::ops::ControlFlow::Continue;
use std::pin::Pin;
use yash_env::Env;
use yash_env::io::print_report;
use yash_env::semantics::{ExitStatus, Result};
use yash_env::source::Location;
use yash_env::source::pretty::{Report, ReportType, Snippet};
use yash_env::test_op::{
    self, BinaryOperator, NonIntegerBinaryOperator, RegexOperatorError, StringBinaryOperator,
    UnaryOperator,
};
use yash_fnmatch::{Config, Pattern};
use yash_quote::quoted;
use yash_syntax::syntax::{CondExpr, Word};

enum EvalError {
    Expansion(crate::expansion::Error),
    Operator {
        error: test_op::Error,
        location: Location,
    },
}

impl From<crate::expansion::Error> for EvalError {
    fn from(error: crate::expansion::Error) -> Self {
        Self::Expansion(error)
    }
}

fn pattern_config() -> Config {
    let mut config = Config::default();
    config.anchor_begin = true;
    config.anchor_end = true;
    config
}

fn is_ere_special(c: char) -> bool {
    matches!(
        c,
        '.' | '[' | '\\' | '(' | ')' | '*' | '+' | '?' | '{' | '}' | '|' | '^' | '$'
    )
}

/// Converts attributed characters from a `=~` right-hand side into a POSIX
/// extended regular expression string, escaping quoted metacharacters outside
/// bracket expressions.
fn to_regex_pattern(chars: &[AttrChar]) -> String {
    #[derive(Clone, Copy)]
    enum State {
        Normal,
        BracketStart,
        BracketAfterCaret,
        BracketBody,
        BracketClass(char),
    }

    let mut result = String::with_capacity(chars.len());
    let mut state = State::Normal;
    let mut iter = chars.iter().filter(|c| !c.is_quoting).peekable();

    while let Some(c) = iter.next() {
        state = match state {
            State::Normal => {
                if c.is_quoted {
                    if is_ere_special(c.value) {
                        result.push('\\');
                    }
                    result.push(c.value);
                    State::Normal
                } else if c.value == '\\' {
                    if let Some(next) = iter.next() {
                        if next.is_quoted {
                            // An unquoted backslash quotes the next character;
                            // double quoting has the same effect as single
                            // quoting, so drop the backslash and escape only
                            // ERE metacharacters.
                            if is_ere_special(next.value) {
                                result.push('\\');
                            }
                        } else {
                            result.push('\\');
                        }
                        result.push(next.value);
                    } else {
                        result.push('\\');
                    }
                    State::Normal
                } else {
                    result.push(c.value);
                    if c.value == '[' {
                        State::BracketStart
                    } else {
                        State::Normal
                    }
                }
            }
            State::BracketClass(delim) => {
                result.push(c.value);
                if c.value == delim
                    && let Some(close) = iter.next_if(|next| next.value == ']')
                {
                    result.push(close.value);
                    State::BracketBody
                } else {
                    State::BracketClass(delim)
                }
            }
            State::BracketStart | State::BracketAfterCaret | State::BracketBody => {
                result.push(c.value);
                if matches!(state, State::BracketStart) && c.value == '^' {
                    State::BracketAfterCaret
                } else if c.value == '['
                    && let Some(delim) = iter.next_if(|next| matches!(next.value, ':' | '.' | '='))
                {
                    result.push(delim.value);
                    State::BracketClass(delim.value)
                } else if matches!(state, State::BracketBody) && c.value == ']' {
                    State::Normal
                } else {
                    State::BracketBody
                }
            }
        };
    }

    result
}

async fn trace_primary<S: Runtime + 'static>(
    env: &mut Env<S>,
    write_expr: impl FnOnce(&mut dyn std::fmt::Write),
) {
    if let Some(mut xtrace) = XTrace::from_options(&env.options) {
        let words = xtrace.words();
        words.write_str("[[ ").unwrap();
        write_expr(words);
        words.write_str(" ]]").unwrap();
        print(env, xtrace).await;
    }
}

/// Executes the `[[ ... ]]` conditional command.
pub async fn execute<S: Runtime + 'static>(env: &mut Env<S>, expr: &CondExpr) -> Result {
    match eval(env, expr).await {
        Ok(true) => {
            env.exit_status = ExitStatus::SUCCESS;
            Continue(())
        }
        Ok(false) => {
            env.exit_status = ExitStatus::FAILURE;
            env.apply_errexit()
        }
        Err(EvalError::Expansion(error)) => error.handle(env).await,
        Err(EvalError::Operator { error, location }) => {
            let mut report = Report::new();
            report.r#type = ReportType::Error;
            report.title = "cannot evaluate the expression".into();
            report.snippets = Snippet::with_primary_span(&location, error.to_string().into());
            print_report(env, &report).await;
            env.exit_status = ExitStatus::ERROR;
            env.apply_errexit()
        }
    }
}

fn eval<'a, S: Runtime + 'static>(
    env: &'a mut Env<S>,
    expr: &'a CondExpr,
) -> Pin<Box<dyn Future<Output = std::result::Result<bool, EvalError>> + 'a>> {
    Box::pin(async move {
        match expr {
            CondExpr::Word(word) => {
                let (field, _exit_status) = expand_word(env, word).await?;
                trace_primary(env, |w| {
                    write!(w, "{}", quoted(&field.value)).unwrap();
                })
                .await;
                Ok(!field.value.is_empty())
            }
            CondExpr::Unary {
                operator, operand, ..
            } => eval_unary(env, *operator, operand).await,
            CondExpr::Binary {
                lhs,
                operator,
                operator_location,
                rhs,
            } => eval_binary(env, lhs, *operator, operator_location, rhs).await,
            CondExpr::Not(inner) => Ok(!eval(env, inner).await?),
            CondExpr::And(lhs, rhs) => {
                if eval(env, lhs).await? {
                    eval(env, rhs).await
                } else {
                    Ok(false)
                }
            }
            CondExpr::Or(lhs, rhs) => {
                if eval(env, lhs).await? {
                    Ok(true)
                } else {
                    eval(env, rhs).await
                }
            }
            CondExpr::Group(inner) => eval(env, inner).await,
        }
    })
}

async fn eval_unary<S: Runtime + 'static>(
    env: &mut Env<S>,
    operator: UnaryOperator,
    operand: &Word,
) -> std::result::Result<bool, EvalError> {
    let (operand_field, _exit_status) = expand_word(env, operand).await?;
    trace_primary(env, |w| {
        write!(w, "{operator} {}", quoted(&operand_field.value)).unwrap();
    })
    .await;
    test_op::evaluate_unary(env, operator, &operand_field.value).map_err(|error| {
        EvalError::Operator {
            error,
            location: operand_field.origin,
        }
    })
}

async fn eval_binary<S: Runtime + 'static>(
    env: &mut Env<S>,
    lhs: &Word,
    operator: BinaryOperator,
    operator_location: &Location,
    rhs: &Word,
) -> std::result::Result<bool, EvalError> {
    match operator {
        BinaryOperator::Integer(comparison) => {
            let (lhs_field, _) = expand_word(env, lhs).await?;
            let (rhs_field, _) = expand_word(env, rhs).await?;
            trace_primary(env, |w| {
                write!(
                    w,
                    "{} {operator} {}",
                    quoted(&lhs_field.value),
                    quoted(&rhs_field.value)
                )
                .unwrap();
            })
            .await;
            let lhs_value = evaluate_value(env, &lhs_field.value, &lhs_field.origin)?;
            let rhs_value = evaluate_value(env, &rhs_field.value, &rhs_field.origin)?;
            Ok(comparison.eval(&lhs_value, &rhs_value))
        }
        BinaryOperator::Other(NonIntegerBinaryOperator::String(
            op @ (StringBinaryOperator::Equal | StringBinaryOperator::NotEqual),
        )) => {
            let (lhs_field, _) = expand_word(env, lhs).await?;
            let (mut rhs_field, _) = expand_word_attr(env, rhs).await?;
            apply_escapes(&mut rhs_field.chars);
            trace_primary(env, |w| {
                let rhs_str: String = rhs_field
                    .chars
                    .iter()
                    .filter(|c| !c.is_quoting)
                    .map(|c| c.value)
                    .collect();
                write!(
                    w,
                    "{} {operator} {}",
                    quoted(&lhs_field.value),
                    quoted(&rhs_str)
                )
                .unwrap();
            })
            .await;
            let matched =
                Pattern::parse_with_config(to_pattern_chars(&rhs_field.chars), pattern_config())
                    .is_ok_and(|pattern| pattern.is_match(&lhs_field.value));
            Ok(match op {
                StringBinaryOperator::Equal => matched,
                StringBinaryOperator::NotEqual => !matched,
                _ => unreachable!(),
            })
        }
        BinaryOperator::Other(NonIntegerBinaryOperator::Regex) => {
            let (lhs_field, _) = expand_word(env, lhs).await?;
            let (rhs_field, _) = expand_word_attr(env, rhs).await?;
            let pattern = to_regex_pattern(&rhs_field.chars);
            trace_primary(env, |w| {
                write!(
                    w,
                    "{} {operator} {}",
                    quoted(&lhs_field.value),
                    quoted(&pattern)
                )
                .unwrap();
            })
            .await;
            test_op::regex_match(&env.system, &lhs_field.value, &pattern).map_err(|error| {
                let location = match &error {
                    RegexOperatorError::NullCharacter => {
                        if lhs_field.value.contains('\0') {
                            lhs_field.origin.clone()
                        } else {
                            rhs_field.origin.clone()
                        }
                    }
                    RegexOperatorError::Failed(_) => rhs_field.origin.clone(),
                    RegexOperatorError::Unsupported => operator_location.clone(),
                };
                EvalError::Operator {
                    error: test_op::Error::Regex(error),
                    location,
                }
            })
        }
        BinaryOperator::Other(op) => {
            let (lhs_field, _) = expand_word(env, lhs).await?;
            let (rhs_field, _) = expand_word(env, rhs).await?;
            trace_primary(env, |w| {
                write!(
                    w,
                    "{} {operator} {}",
                    quoted(&lhs_field.value),
                    quoted(&rhs_field.value)
                )
                .unwrap();
            })
            .await;
            test_op::evaluate_binary(env, &lhs_field.value, op, &rhs_field.value).map_err(|error| {
                EvalError::Operator {
                    error,
                    location: rhs_field.origin,
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command as _;
    use crate::tests::echo_builtin;
    use futures_util::FutureExt as _;
    use std::rc::Rc;
    use yash_env::VirtualSystem;
    use yash_env::system::Concurrent;
    use yash_env::system::r#virtual::Inode;
    use yash_env::test_helper::{assert_stderr, assert_stdout};
    use yash_env::variable::Scope::Global;
    use yash_syntax::syntax::CompoundCommand;

    fn run(env: &mut Env<Rc<Concurrent<VirtualSystem>>>, code: &str) -> ExitStatus {
        let cmd: CompoundCommand = code.parse().unwrap();
        let result = cmd.execute(env).now_or_never().unwrap();
        assert_eq!(result, Continue(()));
        env.exit_status
    }

    #[test]
    fn word_non_empty_and_empty() {
        let mut env = Env::new_virtual();
        assert_eq!(run(&mut env, "[[ hello ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, r#"[[ "" ]]"#), ExitStatus::FAILURE);
    }

    #[test]
    fn unary_string_and_variable_operators() {
        let mut env = Env::new_virtual();
        env.get_or_create_variable("x", Global)
            .assign("val", Location::dummy(""))
            .unwrap();
        assert_eq!(run(&mut env, "[[ -n $x ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ -z $x ]]"), ExitStatus::FAILURE);
        assert_eq!(run(&mut env, "[[ -v x ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ -v unset_var ]]"), ExitStatus::FAILURE);
    }

    #[test]
    fn unary_file_operator() {
        let system = VirtualSystem::new();
        system
            .state
            .borrow_mut()
            .file_system
            .save(
                "/file",
                Rc::new(std::cell::RefCell::new(Inode::new(b"abc"))),
            )
            .unwrap();
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        assert_eq!(run(&mut env, "[[ -f /file ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ -s /file ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ -d /file ]]"), ExitStatus::FAILURE);
    }

    #[test]
    fn pattern_matching_equality() {
        let mut env = Env::new_virtual();
        assert_eq!(run(&mut env, "[[ foobar == foo* ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ foobar = foo?ar ]]"), ExitStatus::SUCCESS);
        assert_eq!(
            run(&mut env, r#"[[ foobar == "foo*" ]]"#),
            ExitStatus::FAILURE
        );
        assert_eq!(
            run(&mut env, r#"[[ 'foo*' == 'foo*' ]]"#),
            ExitStatus::SUCCESS
        );
        assert_eq!(run(&mut env, "[[ foobar != bar* ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ foobar != foo* ]]"), ExitStatus::FAILURE);
    }

    #[test]
    fn string_order_comparison() {
        let mut env = Env::new_virtual();
        assert_eq!(run(&mut env, "[[ abc < abd ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ abc <= abc ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ abd > abc ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ abc >= abc ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ abc <= abb ]]"), ExitStatus::FAILURE);
    }

    #[test]
    fn integer_comparison_uses_arithmetic_evaluation() {
        let mut env = Env::new_virtual();
        env.get_or_create_variable("n", Global)
            .assign("5", Location::dummy(""))
            .unwrap();
        assert_eq!(run(&mut env, "[[ 1+1 -eq 2 ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ n -eq 5 ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ 010 -eq 8 ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ 010 -ne 10 ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ 2 -lt 10 ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ 2 -le 2 ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ 10 -gt 2 ]]"), ExitStatus::SUCCESS);
        assert_eq!(run(&mut env, "[[ 2 -ge 2 ]]"), ExitStatus::SUCCESS);
    }

    #[test]
    fn regex_matching_and_quoting() {
        use std::cell::RefCell;
        use std::ffi::CStr;
        use yash_env::system::regex::MatchError;
        use yash_env::system::r#virtual::RegexMatcher;

        #[derive(Debug)]
        struct RecordingMatcher(RefCell<Vec<(String, String)>>);
        impl RegexMatcher for RecordingMatcher {
            fn regex_match(
                &self,
                regex: &CStr,
                string: &CStr,
            ) -> std::result::Result<bool, MatchError> {
                let regex = regex.to_str().unwrap().to_owned();
                let string = string.to_str().unwrap().to_owned();
                let matched = regex == string;
                self.0.borrow_mut().push((string, regex));
                Ok(matched)
            }
        }

        let matcher = Rc::new(RecordingMatcher(RefCell::new(Vec::new())));
        let system = VirtualSystem::new();
        system.state.borrow_mut().regex_matcher = Some(matcher.clone());
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.get_or_create_variable("p", Global)
            .assign(r"[\]", Location::dummy(""))
            .unwrap();
        env.get_or_create_variable("wb", Global)
            .assign(r"\bfoo\b", Location::dummy(""))
            .unwrap();
        env.get_or_create_variable("bs", Global)
            .assign(r"\", Location::dummy(""))
            .unwrap();
        env.get_or_create_variable("esc_dot", Global)
            .assign(r"a\.b", Location::dummy(""))
            .unwrap();

        assert_eq!(run(&mut env, "[[ abc =~ ^a.c$ ]]"), ExitStatus::FAILURE);
        assert_eq!(run(&mut env, r#"[[ abc =~ "a.c" ]]"#), ExitStatus::FAILURE);
        assert_eq!(
            run(&mut env, r#"[[ 'a\.c' =~ "a.c" ]]"#),
            ExitStatus::SUCCESS
        );
        assert_eq!(run(&mut env, r#"[[ b =~ [a"-"c] ]]"#), ExitStatus::FAILURE);
        assert_eq!(run(&mut env, r#"[[ \\ =~ ["."] ]]"#), ExitStatus::FAILURE);
        assert_eq!(run(&mut env, r"[[ \\ =~ $p ]]"), ExitStatus::FAILURE);
        assert_eq!(
            run(&mut env, r"[[ 'a foo b' =~ $wb ]]"),
            ExitStatus::FAILURE
        );
        assert_eq!(run(&mut env, r#"[[ aa =~ a{2"}" ]]"#), ExitStatus::FAILURE);
        assert_eq!(run(&mut env, r#"[[ . =~ $bs"." ]]"#), ExitStatus::FAILURE);
        assert_eq!(
            run(&mut env, r"[[ bfoo =~ ^$bs'bfoo'$ ]]"),
            ExitStatus::FAILURE
        );
        assert_eq!(run(&mut env, r"[[ '\' =~ ^$bs'\'$ ]]"), ExitStatus::FAILURE);
        assert_eq!(run(&mut env, r"[[ a.b =~ $esc_dot ]]"), ExitStatus::FAILURE);
        assert_eq!(
            *matcher.0.borrow(),
            vec![
                ("abc".to_owned(), "^a.c$".to_owned()),
                ("abc".to_owned(), r"a\.c".to_owned()),
                (r"a\.c".to_owned(), r"a\.c".to_owned()),
                ("b".to_owned(), "[a-c]".to_owned()),
                ("\\".to_owned(), "[.]".to_owned()),
                ("\\".to_owned(), r"[\]".to_owned()),
                ("a foo b".to_owned(), r"\bfoo\b".to_owned()),
                ("aa".to_owned(), r"a{2\}".to_owned()),
                (".".to_owned(), r"\.".to_owned()),
                ("bfoo".to_owned(), "^bfoo$".to_owned()),
                (r"\".to_owned(), r"^\\$".to_owned()),
                ("a.b".to_owned(), r"a\.b".to_owned()),
            ]
        );
    }

    #[test]
    fn logical_operators_and_short_circuit() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.builtins.insert("echo", echo_builtin());

        assert_eq!(
            run(&mut env, r#"[[ "" && $(echo should_not_run) ]]"#),
            ExitStatus::FAILURE
        );
        assert_eq!(
            run(&mut env, r#"[[ non_empty || $(echo should_not_run) ]]"#),
            ExitStatus::SUCCESS
        );
        assert_stdout(&state, |stdout| assert_eq!(stdout, ""));
    }

    #[test]
    fn operator_error_reports_and_returns_status_2() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        assert_eq!(run(&mut env, "[[ -v a[0] ]]"), ExitStatus::ERROR);
        assert_stderr(&state, |stderr| assert!(!stderr.is_empty()));
    }

    #[test]
    fn xtrace_traces_evaluated_primaries() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(
            yash_env::option::Option::XTrace,
            yash_env::option::State::On,
        );

        assert_eq!(
            run(&mut env, r#"[[ foo = f* && "" && $(echo skipped) ]]"#),
            ExitStatus::FAILURE
        );
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "[[ foo = 'f*' ]]\n[[ '' ]]\n");
        });
    }

    #[test]
    fn errexit_applies_to_false_and_operator_error() {
        use std::ops::ControlFlow::Break;
        use yash_env::option::{Option::ErrExit, State::On};
        use yash_env::semantics::Divert;

        let mut env = Env::new_virtual();
        env.options.set(ErrExit, On);

        let cmd: CompoundCommand = r#"[[ "" ]]"#.parse().unwrap();
        let result = cmd.execute(&mut env).now_or_never().unwrap();
        assert_eq!(result, Break(Divert::Exit(None)));
        assert_eq!(env.exit_status, ExitStatus::FAILURE);

        let cmd: CompoundCommand = "[[ -v a[0] ]]".parse().unwrap();
        let result = cmd.execute(&mut env).now_or_never().unwrap();
        assert_eq!(result, Break(Divert::Exit(None)));
        assert_eq!(env.exit_status, ExitStatus::ERROR);
    }
}
