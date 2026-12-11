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

//! Parser for the expression of the `test` built-in

use super::{Error, ErrorCause, NonPortable};
use std::str::FromStr as _;
use yash_env::semantics::Field;
use yash_env::test_op::{ParsedBinaryOperator, UnaryOperator};

/// Expression of the `test` built-in
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Expression<'a> {
    /// Expression that is always false (the empty expression)
    False,
    /// Test whether the string is not empty
    Single(&'a Field),
    /// Primary expression with a unary operator
    Unary {
        operator: UnaryOperator,
        operator_field: &'a Field,
        operand: &'a Field,
    },
    /// Primary expression with a binary operator
    Binary {
        lhs: &'a Field,
        operator: ParsedBinaryOperator,
        operator_field: &'a Field,
        rhs: &'a Field,
    },
    /// Negation
    Not(Box<Expression<'a>>),
    /// Logical conjunction
    And(Box<Expression<'a>>, Box<Expression<'a>>),
    /// Logical disjunction
    Or(Box<Expression<'a>>, Box<Expression<'a>>),
}

/// Result of parsing
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parsed<'a> {
    /// Parsed expression
    pub expression: Expression<'a>,
    /// First non-portable construct found in the expression, if any
    pub non_portable: Option<(&'a Field, NonPortable)>,
}

// Spellings of the operators defined in POSIX.1-2024
const POSIX_UNARY_OPERATORS: &[&str] = &[
    "-b", "-c", "-d", "-e", "-f", "-g", "-h", "-L", "-n", "-p", "-r", "-S", "-s", "-t", "-u", "-w",
    "-x", "-z",
];
const POSIX_BINARY_OPERATORS: &[&str] = &[
    "=", "!=", "<", ">", "-eq", "-ne", "-gt", "-ge", "-lt", "-le", "-ef", "-nt", "-ot",
];

#[cfg(test)]
mod experiment;

/// Parser state
struct Parser<'a> {
    non_portable: Option<(&'a Field, NonPortable)>,
}

fn unary_operator(field: &Field) -> Option<UnaryOperator> {
    UnaryOperator::from_str(&field.value).ok()
}

fn binary_operator(field: &Field) -> Option<ParsedBinaryOperator> {
    ParsedBinaryOperator::from_str(&field.value).ok()
}

impl<'a> Parser<'a> {
    fn mark(&mut self, field: &'a Field, kind: NonPortable) {
        self.non_portable.get_or_insert((field, kind));
    }

    fn unary(&mut self, operator_field: &'a Field, operand: &'a Field) -> Option<Expression<'a>> {
        let operator = unary_operator(operator_field)?;
        if !POSIX_UNARY_OPERATORS.contains(&operator_field.value.as_str()) {
            self.mark(operator_field, NonPortable::Operator);
        }
        Some(Expression::Unary {
            operator,
            operator_field,
            operand,
        })
    }

    fn binary(
        &mut self,
        lhs: &'a Field,
        operator_field: &'a Field,
        rhs: &'a Field,
    ) -> Option<Expression<'a>> {
        let operator = binary_operator(operator_field)?;
        if !POSIX_BINARY_OPERATORS.contains(&operator_field.value.as_str()) {
            self.mark(operator_field, NonPortable::Operator);
        }
        Some(Expression::Binary {
            lhs,
            operator,
            operator_field,
            rhs,
        })
    }

    /// Parses two arguments by the POSIX rule.
    fn parse2(&mut self, args: &'a [Field]) -> Result<Expression<'a>, Error> {
        let [first, second] = args else {
            unreachable!()
        };
        if first.value == "!" {
            return Ok(Expression::Not(Box::new(Expression::Single(second))));
        }
        self.unary(first, second)
            .ok_or_else(|| Error::new(ErrorCause::UnaryOperatorExpected, first))
    }

    /// Parses three arguments by the POSIX rule, extended with the binary
    /// `-a` and `-o` and parentheses.
    fn parse3(&mut self, args: &'a [Field]) -> Result<Expression<'a>, Error> {
        let [first, second, third] = args else {
            unreachable!()
        };
        if let Some(expression) = self.binary(first, second, third) {
            return Ok(expression);
        }
        match second.value.as_str() {
            "-a" => {
                self.mark(second, NonPortable::Logical);
                let (l, r) = (Expression::Single(first), Expression::Single(third));
                return Ok(Expression::And(Box::new(l), Box::new(r)));
            }
            "-o" => {
                self.mark(second, NonPortable::Logical);
                let (l, r) = (Expression::Single(first), Expression::Single(third));
                return Ok(Expression::Or(Box::new(l), Box::new(r)));
            }
            _ => {}
        }
        if first.value == "!" {
            return Ok(Expression::Not(Box::new(self.parse2(&args[1..])?)));
        }
        if first.value == "(" && third.value == ")" {
            self.mark(first, NonPortable::Parenthesis);
            return Ok(Expression::Single(second));
        }
        Err(Error::new(ErrorCause::BinaryOperatorExpected, second))
    }

    /// Parses four arguments by the POSIX rule, extended with parentheses.
    fn parse4(&mut self, args: &'a [Field]) -> Result<Expression<'a>, Error> {
        if args[0].value == "!" {
            return Ok(Expression::Not(Box::new(self.parse3(&args[1..])?)));
        }
        if args[0].value == "(" && args[3].value == ")" {
            self.mark(&args[0], NonPortable::Parenthesis);
            return self.parse2(&args[1..3]);
        }
        self.parse_all(args)
    }

    /// Parses the whole arguments with the general grammar.
    fn parse_all(&mut self, args: &'a [Field]) -> Result<Expression<'a>, Error> {
        let mut index = 0;
        let expression = self.parse_or(args, &mut index)?;
        match args.get(index) {
            None => Ok(expression),
            Some(field) => Err(Error::new(ErrorCause::UnexpectedArgument, field)),
        }
    }

    fn parse_or(&mut self, args: &'a [Field], index: &mut usize) -> Result<Expression<'a>, Error> {
        let mut expression = self.parse_and(args, index)?;
        while let Some(field) = args.get(*index).filter(|f| f.value == "-o") {
            self.mark(field, NonPortable::Logical);
            *index += 1;
            let rhs = self.parse_and(args, index)?;
            expression = Expression::Or(Box::new(expression), Box::new(rhs));
        }
        Ok(expression)
    }

    fn parse_and(&mut self, args: &'a [Field], index: &mut usize) -> Result<Expression<'a>, Error> {
        let mut expression = self.parse_not(args, index)?;
        while let Some(field) = args.get(*index).filter(|f| f.value == "-a") {
            self.mark(field, NonPortable::Logical);
            *index += 1;
            let rhs = self.parse_not(args, index)?;
            expression = Expression::And(Box::new(expression), Box::new(rhs));
        }
        Ok(expression)
    }

    fn parse_not(&mut self, args: &'a [Field], index: &mut usize) -> Result<Expression<'a>, Error> {
        let i = *index;
        let is_binary_lhs = i + 2 < args.len() && binary_operator(&args[i + 1]).is_some();
        if args.get(i).is_some_and(|f| f.value == "!") && !is_binary_lhs {
            *index += 1;
            let operand = self.parse_not(args, index)?;
            return Ok(Expression::Not(Box::new(operand)));
        }
        self.parse_primary(args, index)
    }

    fn parse_primary(
        &mut self,
        args: &'a [Field],
        index: &mut usize,
    ) -> Result<Expression<'a>, Error> {
        let i = *index;
        let Some(first) = args.get(i) else {
            let last = args.last().unwrap();
            return Err(Error::new(ErrorCause::MissingOperand, last));
        };

        if let (Some(operator), Some(rhs)) = (args.get(i + 1), args.get(i + 2))
            && let Some(expression) = self.binary(first, operator, rhs)
        {
            *index += 3;
            return Ok(expression);
        }

        if first.value == "(" {
            self.mark(first, NonPortable::Parenthesis);
            *index += 1;
            let expression = self.parse_or(args, index)?;
            return match args.get(*index) {
                Some(field) if field.value == ")" => {
                    *index += 1;
                    Ok(expression)
                }
                _ => Err(Error::new(ErrorCause::UnclosedParenthesis, first)),
            };
        }

        if let Some(operand) = args.get(i + 1)
            && let Some(expression) = self.unary(first, operand)
        {
            *index += 2;
            return Ok(expression);
        }

        *index += 1;
        Ok(Expression::Single(first))
    }
}

/// Parses the arguments of the `test` built-in.
///
/// Up to four arguments are parsed by the rules POSIX defines for each number
/// of arguments. Longer expressions are parsed by a general grammar in which
/// `!` binds tighter than `-a`, which binds tighter than `-o`.
pub fn parse(args: &[Field]) -> Result<Parsed<'_>, Error> {
    let mut parser = Parser { non_portable: None };
    let expression = match args {
        [] => Expression::False,
        [arg] => Expression::Single(arg),
        [_, _] => parser.parse2(args)?,
        [_, _, _] => parser.parse3(args)?,
        [_, _, _, _] => parser.parse4(args)?,
        [_, _, _, _, fifth, ..] => {
            parser.mark(fifth, NonPortable::TooManyArguments);
            parser.parse_all(args)?
        }
    };
    Ok(Parsed {
        expression,
        non_portable: parser.non_portable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use assert_matches::assert_matches;
    use yash_env::test_op::{
        BinaryOperator, FileUnaryOperator, StringBinaryOperator, StringUnaryOperator,
    };

    fn parse_ok(args: &[Field]) -> Parsed<'_> {
        parse(args).unwrap()
    }

    #[test]
    fn no_arguments() {
        let parsed = parse_ok(&[]);
        assert_eq!(parsed.expression, Expression::False);
        assert_eq!(parsed.non_portable, None);
    }

    #[test]
    fn one_argument() {
        let args = Field::dummies(["-n"]);
        let parsed = parse_ok(&args);
        assert_eq!(parsed.expression, Expression::Single(&args[0]));
    }

    #[test]
    fn two_arguments_with_unary_operator() {
        let args = Field::dummies(["-f", "file"]);
        let parsed = parse_ok(&args);
        assert_eq!(
            parsed.expression,
            Expression::Unary {
                operator: UnaryOperator::File(FileUnaryOperator::Regular),
                operator_field: &args[0],
                operand: &args[1],
            }
        );
        assert_eq!(parsed.non_portable, None);
    }

    #[test]
    fn two_arguments_with_negation() {
        let args = Field::dummies(["!", "-f"]);
        let parsed = parse_ok(&args);
        let single = Expression::Single(&args[1]);
        assert_eq!(parsed.expression, Expression::Not(Box::new(single)));
    }

    #[test]
    fn two_arguments_without_unary_operator() {
        let args = Field::dummies(["-q", "x"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::UnaryOperatorExpected);
    }

    #[test]
    fn non_posix_unary_operator_is_non_portable() {
        let args = Field::dummies(["-N", "file"]);
        let parsed = parse_ok(&args);
        assert_eq!(parsed.non_portable, Some((&args[0], NonPortable::Operator)));
    }

    #[test]
    fn three_arguments_with_binary_operator() {
        let args = Field::dummies(["!", "=", "!"]);
        let parsed = parse_ok(&args);
        assert_eq!(
            parsed.expression,
            Expression::Binary {
                lhs: &args[0],
                operator: ParsedBinaryOperator::Other(BinaryOperator::String(
                    StringBinaryOperator::Equal
                )),
                operator_field: &args[1],
                rhs: &args[2],
            }
        );
        assert_eq!(parsed.non_portable, None);
    }

    #[test]
    fn non_posix_binary_operator_is_non_portable() {
        let args = Field::dummies(["a", "==", "b"]);
        let parsed = parse_ok(&args);
        assert_eq!(parsed.non_portable, Some((&args[1], NonPortable::Operator)));
    }

    #[test]
    fn three_arguments_with_logical_operators() {
        let args = Field::dummies(["a", "-a", ""]);
        let parsed = parse_ok(&args);
        let (l, r) = (Expression::Single(&args[0]), Expression::Single(&args[2]));
        assert_eq!(parsed.expression, Expression::And(Box::new(l), Box::new(r)));
        assert_eq!(parsed.non_portable, Some((&args[1], NonPortable::Logical)));

        let args = Field::dummies(["a", "-o", ""]);
        let parsed = parse_ok(&args);
        assert_matches!(parsed.expression, Expression::Or(_, _));
        assert_eq!(parsed.non_portable, Some((&args[1], NonPortable::Logical)));
    }

    #[test]
    fn three_arguments_with_negation() {
        let args = Field::dummies(["!", "-z", "x"]);
        let parsed = parse_ok(&args);
        let unary = Expression::Unary {
            operator: UnaryOperator::String(StringUnaryOperator::Empty),
            operator_field: &args[1],
            operand: &args[2],
        };
        assert_eq!(parsed.expression, Expression::Not(Box::new(unary)));
    }

    #[test]
    fn three_arguments_with_parentheses() {
        let args = Field::dummies(["(", "-n", ")"]);
        let parsed = parse_ok(&args);
        assert_eq!(parsed.expression, Expression::Single(&args[1]));
        assert_eq!(
            parsed.non_portable,
            Some((&args[0], NonPortable::Parenthesis))
        );
    }

    #[test]
    fn three_arguments_without_binary_operator() {
        let args = Field::dummies(["a", "b", "c"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::BinaryOperatorExpected);
    }

    #[test]
    fn four_arguments_with_negation() {
        let args = Field::dummies(["!", "a", "=", "b"]);
        let parsed = parse_ok(&args);
        assert_matches!(parsed.expression, Expression::Not(e) => {
            assert_matches!(*e, Expression::Binary { lhs, rhs, .. } => {
                assert_eq!(lhs, &args[1]);
                assert_eq!(rhs, &args[3]);
            });
        });
        assert_eq!(parsed.non_portable, None);
    }

    #[test]
    fn four_arguments_with_parentheses() {
        let args = Field::dummies(["(", "-n", "x", ")"]);
        let parsed = parse_ok(&args);
        assert_matches!(parsed.expression, Expression::Unary { operand, .. } => {
            assert_eq!(operand, &args[2]);
        });
        assert_eq!(
            parsed.non_portable,
            Some((&args[0], NonPortable::Parenthesis))
        );
    }

    #[test]
    fn five_or_more_arguments_are_non_portable() {
        let args = Field::dummies(["a", "=", "a", "-a", "b"]);
        let parsed = parse_ok(&args);
        assert_matches!(parsed.expression, Expression::And(_, _));
        assert_eq!(
            parsed.non_portable,
            Some((&args[4], NonPortable::TooManyArguments))
        );
    }

    #[test]
    fn and_binds_tighter_than_or() {
        let args = Field::dummies(["a", "-o", "b", "-a", ""]);
        let parsed = parse_ok(&args);
        assert_matches!(parsed.expression, Expression::Or(l, r) => {
            assert_eq!(*l, Expression::Single(&args[0]));
            assert_matches!(*r, Expression::And(_, _));
        });
    }

    #[test]
    fn negation_binds_tighter_than_and() {
        let args = Field::dummies(["!", "", "-a", "", "x"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::UnexpectedArgument);
        assert_eq!(error.location, args[4].origin);

        let args = Field::dummies(["!", "", "-a", "!", ""]);
        let parsed = parse_ok(&args);
        assert_matches!(parsed.expression, Expression::And(l, r) => {
            assert_matches!(*l, Expression::Not(_));
            assert_matches!(*r, Expression::Not(_));
        });
    }

    #[test]
    fn negation_followed_by_binary_operator_is_operand() {
        let args = Field::dummies(["!", "=", "!", "-a", "x"]);
        let parsed = parse_ok(&args);
        assert_matches!(parsed.expression, Expression::And(l, _) => {
            assert_matches!(*l, Expression::Binary { .. });
        });
    }

    #[test]
    fn nested_parentheses() {
        let args = Field::dummies(["(", "(", "a", ")", "-o", "b", ")"]);
        let parsed = parse_ok(&args);
        assert_matches!(parsed.expression, Expression::Or(l, r) => {
            assert_eq!(*l, Expression::Single(&args[2]));
            assert_eq!(*r, Expression::Single(&args[5]));
        });
    }

    #[test]
    fn unclosed_parenthesis() {
        let args = Field::dummies(["(", "a", "-o", "b", "c"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::UnclosedParenthesis);
        assert_eq!(error.location, args[0].origin);
    }

    #[test]
    fn missing_operand() {
        let args = Field::dummies(["a", "-a", "b", "-o", "!"]);
        let error = parse(&args).unwrap_err();
        assert_eq!(error.cause, ErrorCause::MissingOperand);
        assert_eq!(error.location, args[4].origin);
    }
}
