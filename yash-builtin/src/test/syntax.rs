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
use yash_env::test_op::{BinaryOperator, UnaryOperator};

mod earley;

/// Node of an expression of the `test` built-in
///
/// A whole expression is a vector of nodes in reverse Polish notation: a node
/// that has operands immediately follows its last operand. If a node has two
/// operands, the left-hand-side operand precedes the right-hand-side one. The
/// empty vector is the empty expression, which is false.
///
/// For example, `! a -a -n b` is represented as `[Single(a), Not, Unary(-n b),
/// And { rhs_len: 1 }]`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Node<'a> {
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
        operator: BinaryOperator,
        operator_field: &'a Field,
        rhs: &'a Field,
    },
    /// Negation of the preceding operand
    Not,
    /// Logical conjunction of the two preceding operands
    And {
        /// Number of nodes of the right-hand-side operand
        rhs_len: usize,
    },
    /// Logical disjunction of the two preceding operands
    Or {
        /// Number of nodes of the right-hand-side operand
        rhs_len: usize,
    },
}

/// Result of parsing
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parsed<'a> {
    /// Parsed expression, as described in [`Node`]
    pub expression: Vec<Node<'a>>,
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

/// Parser state
struct Parser<'a> {
    nodes: Vec<Node<'a>>,
    non_portable: Option<(&'a Field, NonPortable)>,
}

fn unary_operator(field: &Field) -> Option<UnaryOperator> {
    UnaryOperator::from_str(&field.value).ok()
}

fn binary_operator(field: &Field) -> Option<BinaryOperator> {
    BinaryOperator::from_str(&field.value).ok()
}

impl<'a> Parser<'a> {
    /// Records that the argument uses a syntax POSIX does not specify.
    ///
    /// Only the first call takes effect. In the portable mode, the error is
    /// reported for the argument recorded first.
    fn mark(&mut self, field: &'a Field, kind: NonPortable) {
        self.non_portable.get_or_insert((field, kind));
    }

    /// Pushes a unary primary if the operator is a unary operator.
    fn unary(&mut self, operator_field: &'a Field, operand: &'a Field) -> bool {
        let Some(operator) = unary_operator(operator_field) else {
            return false;
        };
        if !POSIX_UNARY_OPERATORS.contains(&operator_field.value.as_str()) {
            self.mark(operator_field, NonPortable::Operator);
        }
        self.nodes.push(Node::Unary {
            operator,
            operator_field,
            operand,
        });
        true
    }

    /// Pushes a binary primary if the operator is a binary operator.
    fn binary(&mut self, lhs: &'a Field, operator_field: &'a Field, rhs: &'a Field) -> bool {
        let Some(operator) = binary_operator(operator_field) else {
            return false;
        };
        if !POSIX_BINARY_OPERATORS.contains(&operator_field.value.as_str()) {
            self.mark(operator_field, NonPortable::Operator);
        }
        self.nodes.push(Node::Binary {
            lhs,
            operator,
            operator_field,
            rhs,
        });
        true
    }

    /// Parses two arguments by the POSIX rule.
    fn parse2(&mut self, args: &'a [Field; 2]) -> Result<(), Error> {
        let [first, second] = args;
        if first.value == "!" {
            self.nodes.extend([Node::Single(second), Node::Not]);
            return Ok(());
        }
        if self.unary(first, second) {
            Ok(())
        } else {
            Err(Error::new(ErrorCause::UnaryOperatorExpected, first))
        }
    }

    /// Parses three arguments by the POSIX rule, extended with the binary
    /// `-a` and `-o` and parentheses.
    fn parse3(&mut self, args: &'a [Field; 3]) -> Result<(), Error> {
        let [first, second, third] = args;
        if self.binary(first, second, third) {
            return Ok(());
        }
        let logical = match second.value.as_str() {
            "-a" => Some(Node::And { rhs_len: 1 }),
            "-o" => Some(Node::Or { rhs_len: 1 }),
            _ => None,
        };
        if let Some(logical) = logical {
            self.mark(second, NonPortable::Logical);
            self.nodes
                .extend([Node::Single(first), Node::Single(third), logical]);
            return Ok(());
        }
        if first.value == "!" {
            let [_, rest @ ..] = args;
            self.parse2(rest)?;
            self.nodes.push(Node::Not);
            return Ok(());
        }
        if first.value == "(" && third.value == ")" {
            self.mark(first, NonPortable::Parenthesis);
            self.nodes.push(Node::Single(second));
            return Ok(());
        }
        Err(Error::new(ErrorCause::BinaryOperatorExpected, second))
    }

    /// Parses four arguments by the POSIX rule, extended with parentheses.
    fn parse4(&mut self, args: &'a [Field; 4]) -> Result<(), Error> {
        let [first, rest @ ..] = args;
        if first.value == "!" {
            self.parse3(rest)?;
            self.nodes.push(Node::Not);
            return Ok(());
        }
        let [first, middle @ .., last] = args;
        if first.value == "(" && last.value == ")" {
            self.mark(first, NonPortable::Parenthesis);
            return self.parse2(middle);
        }
        // POSIX does not specify the result in the other cases.
        self.mark(first, NonPortable::FourArguments);
        self.nodes = earley::parse(args)?;
        Ok(())
    }
}

/// Parses the arguments of the `test` built-in.
///
/// Up to four arguments are parsed by the rules POSIX defines for each number
/// of arguments, extended with parentheses and the binary `-a` and `-o`, which
/// POSIX no longer specifies. Longer expressions, and four-argument expressions for which
/// POSIX defines no rule, are parsed by a general grammar in which `!` binds
/// tighter than `-a`, which binds tighter than `-o`. If an argument can be
/// read either as an operator or as an operand so that the expression has more
/// than one parse, it is an error.
pub fn parse(args: &[Field]) -> Result<Parsed<'_>, Error> {
    let mut parser = Parser {
        nodes: Vec::new(),
        non_portable: None,
    };
    if let Some(args) = args.as_array() {
        parser.parse2(args)?;
    } else if let Some(args) = args.as_array() {
        parser.parse3(args)?;
    } else if let Some(args) = args.as_array() {
        parser.parse4(args)?;
    } else if let [_, _, _, _, fifth, ..] = args {
        parser.mark(fifth, NonPortable::TooManyArguments);
        parser.nodes = earley::parse(args)?;
    } else if let [arg] = args {
        parser.nodes.push(Node::Single(arg));
    }
    // An empty expression has no nodes, which means false.
    Ok(Parsed {
        expression: parser.nodes,
        non_portable: parser.non_portable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use yash_env::test_op::{
        FileUnaryOperator, NonIntegerBinaryOperator, StringBinaryOperator, StringUnaryOperator,
    };

    fn parse_ok(args: &[Field]) -> Parsed<'_> {
        parse(args).unwrap()
    }

    #[test]
    fn no_arguments() {
        let parsed = parse_ok(&[]);
        assert_eq!(parsed.expression, []);
        assert_eq!(parsed.non_portable, None);
    }

    #[test]
    fn one_argument() {
        let args = Field::dummies(["-n"]);
        let parsed = parse_ok(&args);
        assert_eq!(parsed.expression, [Node::Single(&args[0])]);
    }

    #[test]
    fn two_arguments_with_unary_operator() {
        let args = Field::dummies(["-f", "file"]);
        let parsed = parse_ok(&args);
        assert_eq!(
            parsed.expression,
            [Node::Unary {
                operator: UnaryOperator::File(FileUnaryOperator::Regular),
                operator_field: &args[0],
                operand: &args[1],
            }]
        );
        assert_eq!(parsed.non_portable, None);
    }

    #[test]
    fn two_arguments_with_negation() {
        let args = Field::dummies(["!", "-f"]);
        let parsed = parse_ok(&args);
        assert_eq!(parsed.expression, [Node::Single(&args[1]), Node::Not]);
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
            [Node::Binary {
                lhs: &args[0],
                operator: BinaryOperator::Other(NonIntegerBinaryOperator::String(
                    StringBinaryOperator::Equal
                )),
                operator_field: &args[1],
                rhs: &args[2],
            }]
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
        assert_eq!(
            parsed.expression,
            [
                Node::Single(&args[0]),
                Node::Single(&args[2]),
                Node::And { rhs_len: 1 },
            ]
        );
        assert_eq!(parsed.non_portable, Some((&args[1], NonPortable::Logical)));

        let args = Field::dummies(["a", "-o", ""]);
        let parsed = parse_ok(&args);
        assert_eq!(
            parsed.expression,
            [
                Node::Single(&args[0]),
                Node::Single(&args[2]),
                Node::Or { rhs_len: 1 },
            ]
        );
        assert_eq!(parsed.non_portable, Some((&args[1], NonPortable::Logical)));
    }

    #[test]
    fn three_arguments_with_negation() {
        let args = Field::dummies(["!", "-z", "x"]);
        let parsed = parse_ok(&args);
        assert_eq!(
            parsed.expression,
            [
                Node::Unary {
                    operator: UnaryOperator::String(StringUnaryOperator::Empty),
                    operator_field: &args[1],
                    operand: &args[2],
                },
                Node::Not,
            ]
        );
    }

    #[test]
    fn three_arguments_with_parentheses() {
        let args = Field::dummies(["(", "-n", ")"]);
        let parsed = parse_ok(&args);
        assert_eq!(parsed.expression, [Node::Single(&args[1])]);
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
        assert_eq!(
            parsed.expression,
            [
                Node::Binary {
                    lhs: &args[1],
                    operator: BinaryOperator::Other(NonIntegerBinaryOperator::String(
                        StringBinaryOperator::Equal
                    )),
                    operator_field: &args[2],
                    rhs: &args[3],
                },
                Node::Not,
            ]
        );
        assert_eq!(parsed.non_portable, None);
    }

    #[test]
    fn four_arguments_with_parentheses() {
        let args = Field::dummies(["(", "-n", "x", ")"]);
        let parsed = parse_ok(&args);
        assert_eq!(
            parsed.expression,
            [Node::Unary {
                operator: UnaryOperator::String(StringUnaryOperator::NonEmpty),
                operator_field: &args[1],
                operand: &args[2],
            }]
        );
        assert_eq!(
            parsed.non_portable,
            Some((&args[0], NonPortable::Parenthesis))
        );
    }

    #[test]
    fn four_arguments_in_other_forms_are_parsed_by_general_grammar() {
        let args = Field::dummies(["-N", "x", "-a", "y"]);
        let parsed = parse_ok(&args);
        assert_eq!(
            parsed.expression,
            [
                Node::Unary {
                    operator: UnaryOperator::File(FileUnaryOperator::ModifiedSinceAccessed),
                    operator_field: &args[0],
                    operand: &args[1],
                },
                Node::Single(&args[3]),
                Node::And { rhs_len: 1 },
            ]
        );
        assert_eq!(
            parsed.non_portable,
            Some((&args[0], NonPortable::FourArguments))
        );
    }

    #[test]
    fn four_arguments_in_other_forms_may_be_ambiguous() {
        let args = Field::dummies(["-n", "-a", "-o", "x"]);
        let error = parse(&args).unwrap_err();
        assert_matches::assert_matches!(error.cause, ErrorCause::AmbiguousExpression(_));
    }

    #[test]
    fn five_or_more_arguments_are_parsed_by_general_grammar() {
        let args = Field::dummies(["a", "-a", "b", "-o", "c"]);
        let parsed = parse_ok(&args);
        assert_eq!(
            parsed.expression,
            [
                Node::Single(&args[0]),
                Node::Single(&args[2]),
                Node::And { rhs_len: 1 },
                Node::Single(&args[4]),
                Node::Or { rhs_len: 1 },
            ]
        );
        assert_eq!(
            parsed.non_portable,
            Some((&args[4], NonPortable::TooManyArguments))
        );
    }
}
