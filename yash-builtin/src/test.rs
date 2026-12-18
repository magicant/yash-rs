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

//! Test built-in
//!
//! This module implements the [`test` built-in], which evaluates a conditional
//! expression. The built-in is also available under the name `[`, in which
//! case the last argument must be `]`.
//!
//! The operators in the expression are defined in [`yash_env::test_op`].
//!
//! [`test` built-in]: https://magicant.github.io/yash-rs/builtins/test.html

use crate::Result;
use crate::common::help::{BuiltinHelp, Help};
use crate::common::report::{report_error, report_simple_error};
use std::borrow::Cow;
use std::num::ParseIntError;
use thiserror::Error;
use yash_env::Env;
use yash_env::option::Option::Portable;
use yash_env::option::State::On;
use yash_env::semantics::{ExitStatus, Field};
use yash_env::source::Location;
use yash_env::source::pretty::{Footnote, FootnoteType, Report, ReportType, Snippet};
use yash_env::system::concurrency::WriteAll;
use yash_env::system::regex;
use yash_env::system::{Access, Fstat, GetUid, Isatty};
use yash_env::test_op::{self, BinaryOperator, RegexOperatorError};

mod syntax;

pub use self::syntax::{Node, Parsed, parse};

/// Help information of the `test` and `[` built-ins
///
/// These built-ins do not accept the `--help` option, so the help is available
/// only from the `help` built-in.
pub const HELP: &dyn Help = &BuiltinHelp {
    summary: "evaluate a conditional expression",
    usage: &["test [EXPRESSION]", "[ [EXPRESSION] ]"],
    options: &[],
    manual_page_name: "test",
};

/// Construct in an expression that POSIX does not specify
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum NonPortable {
    /// Operator that POSIX does not define
    Operator,
    /// Binary `-a` or `-o`
    Logical,
    /// Parenthesis for grouping
    Parenthesis,
    /// Four arguments that do not start with `!`
    ///
    /// Four arguments enclosed in parentheses are reported as
    /// [`Parenthesis`](Self::Parenthesis) instead.
    FourArguments,
    /// More than four arguments
    TooManyArguments,
}

/// Role of an argument in an expression
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Role {
    /// Operand of an operator, or a string tested for emptiness
    Operand,
    /// Unary operator such as `-n`
    UnaryOperator,
    /// Binary operator such as `=`
    BinaryOperator,
    /// `!` for negation
    Not,
    /// Binary `-a`
    And,
    /// Binary `-o`
    Or,
    /// `(` for grouping
    OpeningParenthesis,
    /// `)` for grouping
    ClosingParenthesis,
}

impl std::fmt::Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Role::Operand => "an operand",
            Role::UnaryOperator => "a unary operator",
            Role::BinaryOperator => "a binary operator",
            Role::Not => "the `!` operator",
            Role::And => "the `-a` operator",
            Role::Or => "the `-o` operator",
            Role::OpeningParenthesis => "an opening parenthesis",
            Role::ClosingParenthesis => "a closing parenthesis",
        })
    }
}

/// Details of an ambiguous expression
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct AmbiguousExpression {
    /// Two roles that the argument pointed to by the error can have
    pub roles: [Role; 2],
    /// Smallest part of the expression found to have more than one parse,
    /// with the arguments quoted and separated by spaces
    pub subexpression: String,
    /// Two parses of the subexpression, written like the subexpression with
    /// parentheses added to show the grouping
    pub readings: [String; 2],
}

/// Cause of an error in the `test` built-in
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum ErrorCause {
    /// Two arguments that do not start with a unary operator or `!`
    #[error("unary operator expected")]
    UnaryOperatorExpected,
    /// Three arguments that do not form a valid expression
    #[error("binary operator expected")]
    BinaryOperatorExpected,
    /// An operand is missing at the end of the expression.
    #[error("operand missing")]
    MissingOperand,
    /// `(` without a matching `)`
    #[error("unclosed parenthesis")]
    UnclosedParenthesis,
    /// Argument remaining after a complete expression
    #[error("unexpected argument")]
    UnexpectedArgument,
    /// Expression that can be parsed in more than one way
    #[error("ambiguous expression")]
    AmbiguousExpression(Box<AmbiguousExpression>),
    /// Operand of an integer comparison that is not a valid integer
    #[error("invalid integer")]
    InvalidInteger(ParseIntError),
    /// Construct that POSIX does not specify, used while the `portable` shell
    /// option is on
    #[error("non-portable expression")]
    NonPortable(NonPortable),
    /// Error in evaluating a primary expression
    #[error(transparent)]
    Evaluation(#[from] test_op::Error),
}

impl ErrorCause {
    /// Returns a label for annotating the error location.
    #[must_use]
    pub fn label(&self) -> Cow<'static, str> {
        use ErrorCause::*;
        match self {
            UnaryOperatorExpected => "not a unary operator".into(),
            BinaryOperatorExpected => "not a binary operator".into(),
            MissingOperand => "an operand is expected after this".into(),
            UnclosedParenthesis => "no matching `)`".into(),
            UnexpectedArgument => "this argument is not part of the expression".into(),
            AmbiguousExpression(ambiguity) => {
                let [role1, role2] = ambiguity.roles;
                format!("can be {role1} or {role2}").into()
            }
            InvalidInteger(e) => e.to_string().into(),
            NonPortable(self::NonPortable::Operator) => {
                "this operator may not work in other shells".into()
            }
            NonPortable(self::NonPortable::Logical) => {
                "binary `-a` and `-o` may not work in other shells".into()
            }
            NonPortable(self::NonPortable::Parenthesis) => {
                "parentheses may not work in other shells".into()
            }
            NonPortable(self::NonPortable::FourArguments) => {
                "this form of four arguments may not work in other shells".into()
            }
            NonPortable(self::NonPortable::TooManyArguments) => {
                "more than four arguments may not work in other shells".into()
            }
            Evaluation(e) => e.to_string().into(),
        }
    }
}

/// Error in the `test` built-in
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("{cause}")]
pub struct Error {
    /// Cause of the error
    pub cause: ErrorCause,
    /// Location of the argument that caused the error
    pub location: Location,
}

impl Error {
    /// Creates an error located at the given argument.
    #[must_use]
    pub fn new(cause: ErrorCause, field: &Field) -> Self {
        let location = field.origin.clone();
        Error { cause, location }
    }

    /// Returns a report for the error.
    #[must_use]
    pub fn to_report(&self) -> Report<'_> {
        let mut report = Report::new();
        report.r#type = ReportType::Error;
        report.title = match &self.cause {
            ErrorCause::Evaluation(_) => "cannot evaluate the expression".into(),
            cause => cause.to_string().into(),
        };
        report.snippets = Snippet::with_primary_span(&self.location, self.cause.label());
        match &self.cause {
            ErrorCause::NonPortable(_) => report.footnotes.push(Footnote {
                r#type: FootnoteType::Note,
                label: "this error is reported because the `portable` shell option is enabled"
                    .into(),
            }),
            ErrorCause::AmbiguousExpression(ambiguity) => {
                let AmbiguousExpression {
                    subexpression,
                    readings: [reading1, reading2],
                    ..
                } = &**ambiguity;
                report.footnotes.extend([
                    Footnote {
                        r#type: FootnoteType::Note,
                        label: format!("`{subexpression}` can be parsed as `{reading1}`").into(),
                    },
                    Footnote {
                        r#type: FootnoteType::Note,
                        label: format!("`{subexpression}` can also be parsed as `{reading2}`")
                            .into(),
                    },
                ]);
            }
            _ => {}
        }
        report
    }
}

/// Converts the error into a report by calling [`Error::to_report`].
impl<'a> From<&'a Error> for Report<'a> {
    #[inline(always)]
    fn from(error: &'a Error) -> Self {
        error.to_report()
    }
}

/// Parses an operand of an integer comparison.
fn parse_integer(field: &Field) -> std::result::Result<i64, Error> {
    field
        .value
        .parse()
        .map_err(|e| Error::new(ErrorCause::InvalidInteger(e), field))
}

/// Evaluates the expression.
///
/// The expression is a vector of nodes as described in [`Node`]. `-a` and `-o`
/// do not evaluate the right-hand side if the left-hand side determines the
/// result.
pub fn evaluate<S>(env: &Env<S>, expression: &[Node]) -> std::result::Result<bool, Error>
where
    S: Access + Fstat + GetUid + Isatty + regex::Match,
{
    if expression.is_empty() {
        Ok(false)
    } else {
        evaluate_nodes(env, expression)
    }
}

/// Evaluates a non-empty expression.
fn evaluate_nodes<S>(env: &Env<S>, mut nodes: &[Node]) -> std::result::Result<bool, Error>
where
    S: Access + Fstat + GetUid + Isatty + regex::Match,
{
    // The last operand of a node is evaluated in this loop rather than by
    // recursion, so that a long chain of `!`, or of `-a` or `-o` grouped to
    // the right, does not deepen the recursion.
    let mut negated = false;
    loop {
        let (last, operands) = nodes.split_last().unwrap();
        let result = match last {
            Node::Single(field) => !field.value.is_empty(),
            Node::Unary {
                operator, operand, ..
            } => test_op::evaluate_unary(env, *operator, &operand.value)
                .map_err(|e| Error::new(e.into(), operand))?,
            Node::Binary {
                lhs,
                operator,
                operator_field,
                rhs,
            } => evaluate_binary(env, lhs, *operator, operator_field, rhs)?,
            Node::Not => {
                negated = !negated;
                nodes = operands;
                continue;
            }
            Node::And { rhs_len } | Node::Or { rhs_len } => {
                let (lhs, rhs) = operands.split_at(operands.len() - rhs_len);
                let lhs_result = evaluate_nodes(env, lhs)?;
                // The left-hand side determines the result of `-a` if false
                // and that of `-o` if true.
                if lhs_result == matches!(last, Node::Or { .. }) {
                    lhs_result
                } else {
                    nodes = rhs;
                    continue;
                }
            }
        };
        return Ok(result != negated);
    }
}

/// Evaluates a primary expression with a binary operator.
fn evaluate_binary<S>(
    env: &Env<S>,
    lhs: &Field,
    operator: BinaryOperator,
    operator_field: &Field,
    rhs: &Field,
) -> std::result::Result<bool, Error>
where
    S: Access + Fstat + GetUid + Isatty + regex::Match,
{
    match operator {
        BinaryOperator::Integer(comparison) => {
            let lhs = parse_integer(lhs)?;
            let rhs = parse_integer(rhs)?;
            Ok(comparison.eval(&lhs, &rhs))
        }
        BinaryOperator::Other(operator) => {
            test_op::evaluate_binary(env, &lhs.value, operator, &rhs.value).map_err(|e| {
                // Point to the operand that caused the error
                let field = match &e {
                    test_op::Error::Regex(RegexOperatorError::NullCharacter)
                        if lhs.value.contains('\0') =>
                    {
                        lhs
                    }
                    test_op::Error::Regex(RegexOperatorError::Unsupported) => operator_field,
                    _ => rhs,
                };
                Error::new(e.into(), field)
            })
        }
    }
}

/// Parses and evaluates the arguments.
fn parse_and_evaluate<S>(env: &Env<S>, args: &[Field]) -> std::result::Result<bool, Error>
where
    S: Access + Fstat + GetUid + Isatty + regex::Match,
{
    let parsed = parse(args)?;
    if env.options.get(Portable) == On
        && let Some((field, non_portable)) = parsed.non_portable
    {
        return Err(Error::new(ErrorCause::NonPortable(non_portable), field));
    }
    evaluate(env, &parsed.expression)
}

/// Converts the result of evaluation into the result of the built-in.
async fn finish<S>(env: &mut Env<S>, result: std::result::Result<bool, Error>) -> Result
where
    S: Isatty + WriteAll,
{
    match result {
        Ok(true) => Result::default(),
        Ok(false) => Result::new(ExitStatus::FAILURE),
        Err(error) => report_error(env, &error).await,
    }
}

/// Executes the `test` built-in.
///
/// This is the main entry point for the `test` built-in.
pub async fn main<S>(env: &mut Env<S>, args: Vec<Field>) -> Result
where
    S: Access + Fstat + GetUid + Isatty + regex::Match + WriteAll,
{
    let result = parse_and_evaluate(env, &args);
    finish(env, result).await
}

/// Executes the `[` built-in.
///
/// This is the main entry point for the `[` built-in. It works like [`main`],
/// but requires the last argument to be `]`, which is not part of the
/// expression.
pub async fn main_bracket<S>(env: &mut Env<S>, mut args: Vec<Field>) -> Result
where
    S: Access + Fstat + GetUid + Isatty + regex::Match + WriteAll,
{
    if args.pop_if(|arg| arg.value == "]").is_none() {
        return report_simple_error(env, "missing `]` at the end of the expression").await;
    }
    let result = parse_and_evaluate(env, &args);
    finish(env, result).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt as _;
    use std::rc::Rc;
    use yash_env::VirtualSystem;
    use yash_env::system::Concurrent;
    use yash_env::test_helper::assert_stderr;

    fn env_with_state() -> (Env<Rc<Concurrent<VirtualSystem>>>, VirtualSystem) {
        let system = VirtualSystem::new();
        let env = Env::with_system(Rc::new(Concurrent::new(system.clone())));
        (env, system)
    }

    fn run(env: &mut Env<Rc<Concurrent<VirtualSystem>>>, args: &[&str]) -> Result {
        main(env, Field::dummies(args.iter().copied()))
            .now_or_never()
            .unwrap()
    }

    #[test]
    fn main_returns_success_for_true_expression() {
        let (mut env, _system) = env_with_state();
        assert_eq!(run(&mut env, &["x"]), Result::default());
        assert_eq!(run(&mut env, &["a", "=", "a"]), Result::default());
    }

    #[test]
    fn main_returns_failure_for_false_expression() {
        let (mut env, _system) = env_with_state();
        let failure = Result::new(ExitStatus::FAILURE);
        assert_eq!(run(&mut env, &[]), failure);
        assert_eq!(run(&mut env, &[""]), failure);
        assert_eq!(run(&mut env, &["a", "!=", "a"]), failure);
    }

    #[test]
    fn main_reports_syntax_error() {
        let (mut env, system) = env_with_state();

        let result = run(&mut env, &["-q", "x"]);

        assert_eq!(result.exit_status(), ExitStatus::ERROR);
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("unary operator expected"), "{stderr:?}")
        });
    }

    #[test]
    fn main_reports_readings_of_ambiguous_expression() {
        let (mut env, system) = env_with_state();

        let result = run(&mut env, &["-n", "-a", "-o", "x"]);

        assert_eq!(result.exit_status(), ExitStatus::ERROR);
        assert_stderr(&system.state, |stderr| {
            assert!(
                stderr.contains("can be a unary operator or an operand"),
                "{stderr:?}"
            );
            assert!(
                stderr.contains("`-n -a -o x` can be parsed as `( -n -a ) -o x`"),
                "{stderr:?}"
            );
            assert!(
                stderr.contains("`-n -a -o x` can also be parsed as `-n -a ( -o x )`"),
                "{stderr:?}"
            );
        });
    }

    #[test]
    fn main_compares_integers() {
        let (mut env, _system) = env_with_state();
        assert_eq!(run(&mut env, &["10", "-gt", "9"]), Result::default());
        assert_eq!(run(&mut env, &["+1", "-eq", "1"]), Result::default());
        assert_eq!(run(&mut env, &["010", "-eq", "10"]), Result::default());
        let failure = Result::new(ExitStatus::FAILURE);
        assert_eq!(run(&mut env, &["-1", "-ge", "0"]), failure);
    }

    #[test]
    fn main_rejects_invalid_integers() {
        let (mut env, system) = env_with_state();
        for operand in [" 1", "1 ", "", "1x", "0x10", "9223372036854775808"] {
            let result = run(&mut env, &[operand, "-eq", "1"]);
            assert_eq!(result.exit_status(), ExitStatus::ERROR, "{operand:?}");
        }
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("invalid integer"), "{stderr:?}")
        });
    }

    #[test]
    fn evaluate_empty_expression_is_false() {
        let (env, _system) = env_with_state();
        assert_eq!(evaluate(&env, &[]), Ok(false));
    }

    #[test]
    fn evaluate_negated_conjunction() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x"]);
        // ! ( "" -a x )
        let nodes = [
            Node::Single(&args[0]),
            Node::Single(&args[1]),
            Node::And { rhs_len: 1 },
            Node::Not,
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(true));
    }

    #[test]
    fn evaluate_disjunction_with_compound_operands() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x", "", "y"]);
        // ( "" -o x ) -a ( "" -o ! y )
        let nodes = [
            Node::Single(&args[0]),
            Node::Single(&args[1]),
            Node::Or { rhs_len: 1 },
            Node::Single(&args[2]),
            Node::Single(&args[3]),
            Node::Not,
            Node::Or { rhs_len: 2 },
            Node::And { rhs_len: 4 },
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(false));
    }

    /// Returns a primary node that fails to evaluate because its
    /// right-hand side is not an integer.
    fn erroneous_primary(args: &[Field; 3]) -> Node<'_> {
        let [lhs, operator_field, rhs] = args;
        Node::Binary {
            lhs,
            operator: BinaryOperator::Integer(test_op::Comparison::Less),
            operator_field,
            rhs,
        }
    }

    #[test]
    fn evaluate_primaries() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x", "-n", "-z", "a", "=", "b"]);
        let cases = [
            (Node::Single(&args[0]), false),
            (Node::Single(&args[1]), true),
            (
                Node::Unary {
                    operator: test_op::UnaryOperator::String(
                        test_op::StringUnaryOperator::NonEmpty,
                    ),
                    operator_field: &args[2],
                    operand: &args[1],
                },
                true,
            ),
            (
                Node::Unary {
                    operator: test_op::UnaryOperator::String(test_op::StringUnaryOperator::Empty),
                    operator_field: &args[3],
                    operand: &args[1],
                },
                false,
            ),
            (
                Node::Binary {
                    lhs: &args[4],
                    operator: "=".parse().unwrap(),
                    operator_field: &args[5],
                    rhs: &args[4],
                },
                true,
            ),
            (
                Node::Binary {
                    lhs: &args[4],
                    operator: "=".parse().unwrap(),
                    operator_field: &args[5],
                    rhs: &args[6],
                },
                false,
            ),
        ];
        for (node, expected) in cases {
            assert_eq!(
                evaluate(&env, std::slice::from_ref(&node)),
                Ok(expected),
                "{node:?}"
            );
        }
    }

    #[test]
    fn evaluate_repeated_negation() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x"]);
        for (count, expected_for_empty) in [(1, true), (2, false), (3, true), (4, false)] {
            for (arg, expected) in [
                (&args[0], expected_for_empty),
                (&args[1], !expected_for_empty),
            ] {
                let mut nodes = vec![Node::Single(arg)];
                nodes.extend(std::iter::repeat_n(Node::Not, count));
                assert_eq!(evaluate(&env, &nodes), Ok(expected), "{nodes:?}");
            }
        }
    }

    #[test]
    fn evaluate_conjunction_and_disjunction_truth_tables() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x"]);
        let operand = |value: bool| Node::Single(&args[usize::from(value)]);
        for lhs in [false, true] {
            for rhs in [false, true] {
                let and = [operand(lhs), operand(rhs), Node::And { rhs_len: 1 }];
                assert_eq!(evaluate(&env, &and), Ok(lhs && rhs), "{and:?}");
                let or = [operand(lhs), operand(rhs), Node::Or { rhs_len: 1 }];
                assert_eq!(evaluate(&env, &or), Ok(lhs || rhs), "{or:?}");
            }
        }
    }

    #[test]
    fn evaluate_skips_right_hand_side_determined_by_left() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x", "1", "-lt", "y"]);
        let error = erroneous_primary(args[2..].try_into().unwrap());
        // "" -a ( 1 -lt y )
        let nodes = [
            Node::Single(&args[0]),
            error.clone(),
            Node::And { rhs_len: 1 },
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(false));
        // x -o ( 1 -lt y )
        let nodes = [
            Node::Single(&args[1]),
            error.clone(),
            Node::Or { rhs_len: 1 },
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(true));
        // ! ( "" -a ( 1 -lt y ) )
        let nodes = [
            Node::Single(&args[0]),
            error.clone(),
            Node::And { rhs_len: 1 },
            Node::Not,
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(true));
    }

    #[test]
    fn evaluate_reports_error_in_either_operand() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x", "1", "-lt", "y"]);
        let error = erroneous_primary(args[2..].try_into().unwrap());
        let cases = [
            // ( 1 -lt y ) -a x
            [
                error.clone(),
                Node::Single(&args[1]),
                Node::And { rhs_len: 1 },
            ],
            // ( 1 -lt y ) -o x
            [
                error.clone(),
                Node::Single(&args[1]),
                Node::Or { rhs_len: 1 },
            ],
            // x -a ( 1 -lt y )
            [
                Node::Single(&args[1]),
                error.clone(),
                Node::And { rhs_len: 1 },
            ],
            // "" -o ( 1 -lt y )
            [
                Node::Single(&args[0]),
                error.clone(),
                Node::Or { rhs_len: 1 },
            ],
        ];
        for nodes in cases {
            let result = evaluate(&env, &nodes);
            let error = result.expect_err(&format!("{nodes:?}"));
            assert_eq!(error.location, args[4].origin, "{nodes:?}");
        }
    }

    #[test]
    fn evaluate_negation_in_left_hand_side_does_not_leak() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x"]);
        // ( ! "" ) -a x
        let nodes = [
            Node::Single(&args[0]),
            Node::Not,
            Node::Single(&args[1]),
            Node::And { rhs_len: 1 },
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(true));
        // ( ! x ) -o x
        let nodes = [
            Node::Single(&args[1]),
            Node::Not,
            Node::Single(&args[1]),
            Node::Or { rhs_len: 1 },
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(true));
    }

    #[test]
    fn evaluate_chain_grouped_to_the_right() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["", "x"]);
        // x -a ( x -a ( x -o "" ) )
        let nodes = [
            Node::Single(&args[1]),
            Node::Single(&args[1]),
            Node::Single(&args[1]),
            Node::Single(&args[0]),
            Node::Or { rhs_len: 1 },
            Node::And { rhs_len: 3 },
            Node::And { rhs_len: 5 },
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(true));
        // x -a ( x -a ( "" -a x ) )
        let nodes = [
            Node::Single(&args[1]),
            Node::Single(&args[1]),
            Node::Single(&args[0]),
            Node::Single(&args[1]),
            Node::And { rhs_len: 1 },
            Node::And { rhs_len: 3 },
            Node::And { rhs_len: 5 },
        ];
        assert_eq!(evaluate(&env, &nodes), Ok(false));
    }

    #[test]
    fn invalid_integer_error_points_to_operand() {
        let (env, _system) = env_with_state();
        let args = Field::dummies(["1", "-lt", "x"]);
        let parsed = parse(&args).unwrap();

        let error = evaluate(&env, &parsed.expression).unwrap_err();

        assert_matches::assert_matches!(error.cause, ErrorCause::InvalidInteger(_));
        assert_eq!(error.location, args[2].origin);
    }

    #[test]
    fn logical_operators_short_circuit() {
        let (mut env, _system) = env_with_state();
        // The invalid integer on the right is not evaluated.
        let args = ["x", "-o", "(", "y", "-eq", "1", ")"];
        assert_eq!(run(&mut env, &args), Result::default());
        let args = ["", "-a", "(", "y", "-eq", "1", ")"];
        assert_eq!(run(&mut env, &args), Result::new(ExitStatus::FAILURE));
    }

    #[test]
    fn main_reports_evaluation_error() {
        let (mut env, system) = env_with_state();

        let result = run(&mut env, &["a", "=~", "a"]);

        assert_eq!(result.exit_status(), ExitStatus::ERROR);
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("not supported"), "{stderr:?}")
        });
    }

    #[test]
    fn main_accepts_non_posix_expression_by_default() {
        let (mut env, _system) = env_with_state();
        let args = ["(", "a", "==", "a", ")", "-a", "x"];
        assert_eq!(run(&mut env, &args), Result::default());
    }

    #[test]
    fn main_rejects_non_posix_expression_under_portable_option() {
        for args in [
            &["a", "==", "a"][..],
            &["-v", "x"],
            &["a", "-a", "b"],
            &["(", "a", ")"],
            &["-n", "a", "-a", "b"],
            &["!", "!", "!", "!", "x"],
        ] {
            let (mut env, system) = env_with_state();
            env.options.set(Portable, On);
            let result = run(&mut env, args);
            assert_eq!(result.exit_status(), ExitStatus::ERROR, "{args:?}");
            assert_stderr(&system.state, |stderr| {
                assert!(
                    stderr.contains("non-portable expression"),
                    "{args:?}: {stderr:?}"
                )
            });
        }
    }

    #[test]
    fn main_accepts_posix_expression_under_portable_option() {
        let (mut env, _system) = env_with_state();
        env.options.set(Portable, On);
        assert_eq!(run(&mut env, &["!", "a", "=", "b"]), Result::default());
        assert_eq!(run(&mut env, &["-d", "/"]), Result::default());
    }

    #[test]
    fn main_bracket_ignores_closing_bracket() {
        let (mut env, _system) = env_with_state();
        let args = Field::dummies(["a", "=", "a", "]"]);
        let result = main_bracket(&mut env, args).now_or_never().unwrap();
        assert_eq!(result, Result::default());

        let args = Field::dummies(["]"]);
        let result = main_bracket(&mut env, args).now_or_never().unwrap();
        assert_eq!(result, Result::new(ExitStatus::FAILURE));
    }

    #[test]
    fn main_bracket_requires_closing_bracket() {
        let (mut env, system) = env_with_state();
        let args = Field::dummies(["a", "=", "a"]);

        let result = main_bracket(&mut env, args).now_or_never().unwrap();

        assert_eq!(result.exit_status(), ExitStatus::ERROR);
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("missing `]`"), "{stderr:?}")
        });
    }
}
