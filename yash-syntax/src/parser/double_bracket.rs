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

//! Syntax parser for the `[[ ... ]]` conditional command

use super::core::Parser;
use super::core::Result;
use super::error::Error;
use super::error::SyntaxError;
use super::lex::Keyword::{Bang, CloseBracketBracket, OpenBracketBracket};
use super::lex::Operator::{AndAnd, BarBar, CloseParen, Greater, Less, Newline, OpenParen};
use super::lex::Token;
use super::lex::TokenId::{EndOfInput, IoLocation, IoNumber, Operator};
use crate::syntax::{CompoundCommand, CondExpr, MaybeLiteral as _, Word};
use yash_env::test_op::{BinaryOperator, NonIntegerBinaryOperator, UnaryOperator};

/// Tests whether the token ends a conditional primary or subexpression.
fn is_cond_delimiter(token: &Token) -> bool {
    matches!(
        token.id,
        super::lex::TokenId::Token(Some(CloseBracketBracket))
            | Operator(AndAnd | BarBar | CloseParen | Newline)
            | EndOfInput
    )
}

/// Tests whether the token can serve as an operand word inside `[[ ... ]]`.
fn is_cond_word(token: &Token) -> bool {
    match token.id {
        super::lex::TokenId::Token(Some(CloseBracketBracket)) => false,
        super::lex::TokenId::Token(_) | IoNumber | IoLocation => true,
        Operator(_) | EndOfInput => false,
    }
}

/// Parses an unquoted word as a unary conditional operator, if possible.
fn parse_unary_operator(word: &Word) -> Option<UnaryOperator> {
    word.to_string_if_literal()?.parse().ok()
}

impl Parser<'_, '_> {
    /// Consumes the current token and returns a
    /// [`SyntaxError::MissingCondOperand`] if it is a delimiter, or
    /// [`SyntaxError::UnexpectedCondToken`] otherwise.
    async fn take_cond_operand_error(&mut self) -> Result<Error> {
        let token = self.take_token_raw().await?;
        let cause = if is_cond_delimiter(&token) {
            SyntaxError::MissingCondOperand
        } else {
            SyntaxError::UnexpectedCondToken
        };
        Ok(Error {
            cause: cause.into(),
            location: token.word.location,
        })
    }

    /// Consumes the current token as a binary conditional operator, if it is one.
    async fn take_cond_binary_operator(&mut self) -> Result<Option<(BinaryOperator, Token)>> {
        use yash_env::test_op::StringBinaryOperator as S;
        let next = self.peek_token().await?;
        let operator = match next.id {
            Operator(Less | Greater) => {
                let token = self.take_cond_token().await?;
                let op = match (token.id, token.word.units.len()) {
                    (Operator(Less), 1) => S::Less,
                    (Operator(Less), _) => S::LessEqual,
                    (Operator(Greater), 1) => S::Greater,
                    _ => S::GreaterEqual,
                };
                return Ok(Some((
                    BinaryOperator::Other(NonIntegerBinaryOperator::String(op)),
                    token,
                )));
            }
            super::lex::TokenId::Token(_) => {
                let Some(s) = next.word.to_string_if_literal() else {
                    return Ok(None);
                };
                let Ok(op) = s.parse() else {
                    return Ok(None);
                };
                op
            }
            _ => return Ok(None),
        };
        let token = self.take_token_raw().await?;
        Ok(Some((operator, token)))
    }

    /// Parses the right-hand side of `=~`, returning an error if none is present.
    async fn take_cond_regex_rhs(&mut self) -> Result<Word> {
        if let Some(word) = self.take_cond_regex_word().await? {
            Ok(word)
        } else {
            Err(self.take_cond_operand_error().await?)
        }
    }

    /// Parses a `[[ ... ]]` conditional command.
    ///
    /// This function must be called when the current token is `[[`.
    pub async fn double_bracket(&mut self) -> Result<CompoundCommand> {
        let open = self.take_token_raw().await?;
        debug_assert_eq!(
            open.id,
            super::lex::TokenId::Token(Some(OpenBracketBracket))
        );

        if self.mode().portable {
            return Err(Error {
                cause: SyntaxError::NonPortableDoubleBracketCommand.into(),
                location: open.word.location,
            });
        }

        let opening_location = open.word.location;
        while self.newline_and_here_doc_contents().await? {}
        if self.peek_token().await?.id == super::lex::TokenId::Token(Some(CloseBracketBracket)) {
            let close = self.take_token_raw().await?;
            return Err(Error {
                cause: SyntaxError::EmptyDoubleBracket.into(),
                location: close.word.location,
            });
        }

        let expr = self.cond_or().await?;

        let close = self.take_token_raw().await?;
        if close.id != super::lex::TokenId::Token(Some(CloseBracketBracket)) {
            return Err(Error {
                cause: SyntaxError::UnclosedDoubleBracket { opening_location }.into(),
                location: close.word.location,
            });
        }

        Ok(CompoundCommand::DoubleBracket(expr))
    }

    /// Parses an `||` expression inside `[[ ... ]]`.
    async fn cond_or(&mut self) -> Result<CondExpr> {
        let mut expr = self.cond_and().await?;
        loop {
            if self.peek_token().await?.id != Operator(BarBar) {
                return Ok(expr);
            }
            self.take_token_raw().await?;
            let rhs = self.cond_and().await?;
            expr = CondExpr::Or(Box::new(expr), Box::new(rhs));
        }
    }

    /// Parses an `&&` expression inside `[[ ... ]]`.
    async fn cond_and(&mut self) -> Result<CondExpr> {
        let mut expr = self.cond_not().await?;
        loop {
            if self.peek_token().await?.id != Operator(AndAnd) {
                return Ok(expr);
            }
            self.take_token_raw().await?;
            let rhs = self.cond_not().await?;
            expr = CondExpr::And(Box::new(expr), Box::new(rhs));
        }
    }

    /// Parses a `!` expression or primary expression inside `[[ ... ]]`.
    async fn cond_not(&mut self) -> Result<CondExpr> {
        let mut negations = 0;
        let mut expr = loop {
            while self.newline_and_here_doc_contents().await? {}
            if self.peek_token().await?.id == super::lex::TokenId::Token(Some(Bang)) {
                self.take_token_raw().await?;
                negations += 1;
            } else {
                let expr = self.cond_primary().await?;
                if !matches!(expr, CondExpr::Word(_)) {
                    while self.newline_and_here_doc_contents().await? {}
                }
                break expr;
            }
        };
        for _ in 0..negations {
            expr = CondExpr::Not(Box::new(expr));
        }
        Ok(expr)
    }

    /// Parses a parenthesized, unary, binary, or single-word expression.
    async fn cond_primary(&mut self) -> Result<CondExpr> {
        let next = self.peek_token().await?;

        if next.id == Operator(OpenParen) {
            let open = self.take_token_raw().await?;
            let inner = Box::pin(self.cond_or()).await?;
            let close = self.take_token_raw().await?;
            if close.id != Operator(CloseParen) {
                return Err(Error {
                    cause: SyntaxError::UnclosedCondParen {
                        opening_location: open.word.location,
                    }
                    .into(),
                    location: close.word.location,
                });
            }
            return Ok(CondExpr::Group(Box::new(inner)));
        }

        if !is_cond_word(next) {
            return Err(self.take_cond_operand_error().await?);
        }

        let first = self.take_token_raw().await?.word;

        // A unary operator followed by a binary operator is parsed as a binary
        // expression (e.g. `-f = -f`) unless the second token is a word
        // immediately followed by a delimiter (e.g. `-n -eq ]]`).
        if let Some(unary_op) = parse_unary_operator(&first) {
            if let Some((operator, second_token)) = self.take_cond_binary_operator().await? {
                let second_is_word = is_cond_word(&second_token);
                let second = second_token.word;
                if operator == BinaryOperator::Other(NonIntegerBinaryOperator::Regex) {
                    return match self.take_cond_regex_word().await? {
                        Some(rhs) => Ok(CondExpr::Binary {
                            lhs: first,
                            operator,
                            operator_location: second.location,
                            rhs,
                        }),
                        None => Ok(CondExpr::Unary {
                            operator: unary_op,
                            operator_location: first.location,
                            operand: second,
                        }),
                    };
                }
                let after_second = self.peek_token().await?;
                if is_cond_delimiter(after_second) {
                    if second_is_word {
                        return Ok(CondExpr::Unary {
                            operator: unary_op,
                            operator_location: first.location,
                            operand: second,
                        });
                    }
                    return Err(self.take_cond_operand_error().await?);
                }
                if !is_cond_word(after_second) {
                    return Err(self.take_cond_operand_error().await?);
                }
                let rhs = self.take_token_raw().await?.word;
                return Ok(CondExpr::Binary {
                    lhs: first,
                    operator,
                    operator_location: second.location,
                    rhs,
                });
            }
            if !is_cond_word(self.peek_token().await?) {
                return Err(self.take_cond_operand_error().await?);
            }
            let operand = self.take_token_raw().await?.word;
            return Ok(CondExpr::Unary {
                operator: unary_op,
                operator_location: first.location,
                operand,
            });
        }

        if is_cond_delimiter(self.peek_token().await?) {
            return Ok(CondExpr::Word(first));
        }

        if let Some((operator, operator_token)) = self.take_cond_binary_operator().await? {
            let rhs = if operator == BinaryOperator::Other(NonIntegerBinaryOperator::Regex) {
                self.take_cond_regex_rhs().await?
            } else {
                if !is_cond_word(self.peek_token().await?) {
                    return Err(self.take_cond_operand_error().await?);
                }
                self.take_token_raw().await?.word
            };
            return Ok(CondExpr::Binary {
                lhs: first,
                operator,
                operator_location: operator_token.word.location,
                rhs,
            });
        }

        let token = self.take_token_raw().await?;
        Err(Error {
            cause: SyntaxError::UnexpectedCondToken.into(),
            location: token.word.location,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::error::ErrorCause;
    use super::super::lex::Lexer;
    use super::*;
    use assert_matches::assert_matches;
    use futures_util::FutureExt as _;

    fn parse(code: &str) -> Result<CompoundCommand> {
        let mut lexer = Lexer::with_code(code);
        let mut parser = Parser::new(&mut lexer);
        parser.double_bracket().now_or_never().unwrap()
    }

    #[test]
    fn single_word() {
        let cmd = parse("[[ foo ]]").unwrap();
        assert_eq!(cmd.to_string(), "[[ foo ]]");
        assert_matches!(cmd, CompoundCommand::DoubleBracket(CondExpr::Word(_)));
    }

    #[test]
    fn unary_operator() {
        let cmd = parse("[[ -f file ]]").unwrap();
        assert_eq!(cmd.to_string(), "[[ -f file ]]");
        assert_matches!(cmd, CompoundCommand::DoubleBracket(CondExpr::Unary { .. }));
    }

    #[test]
    fn unary_operator_without_operand_is_error() {
        let err = parse("[[ -f ]]").unwrap_err();
        assert_eq!(
            err.cause,
            ErrorCause::Syntax(SyntaxError::MissingCondOperand)
        );
    }

    #[test]
    fn unary_operator_rejects_angle_bracket_operator_as_operand() {
        for input in [
            "[[ -n < ]]",
            "[[ -f > && a ]]",
            "[[ -n <= ]]",
            "[[ -n >= ]]",
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(
                err.cause,
                ErrorCause::Syntax(SyntaxError::MissingCondOperand),
                "for input {input}"
            );
        }
    }

    #[test]
    fn unary_operator_as_lhs_of_binary() {
        let cmd = parse("[[ -f = -f ]]").unwrap();
        assert_matches!(cmd, CompoundCommand::DoubleBracket(CondExpr::Binary { lhs, operator, rhs, .. }) => {
            assert_eq!(lhs.to_string(), "-f");
            assert_eq!(
                operator,
                BinaryOperator::Other(NonIntegerBinaryOperator::String(
                    yash_env::test_op::StringBinaryOperator::Equal
                ))
            );
            assert_eq!(rhs.to_string(), "-f");
        });
    }

    #[test]
    fn binary_comparison_operators() {
        use yash_env::test_op::{Comparison, StringBinaryOperator as S};
        for (input, expected_op) in [
            (
                "[[ a = b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::Equal)),
            ),
            (
                "[[ a == b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::Equal)),
            ),
            (
                "[[ a != b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::NotEqual)),
            ),
            (
                "[[ a < b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::Less)),
            ),
            (
                "[[ a <= b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::LessEqual)),
            ),
            (
                "[[ a<=b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::LessEqual)),
            ),
            (
                "[[ a > b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::Greater)),
            ),
            (
                "[[ a >= b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::GreaterEqual)),
            ),
            (
                "[[ a>=b ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::GreaterEqual)),
            ),
            (
                "[[ 1<2 ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::Less)),
            ),
            (
                "[[ 1<=2 ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::String(S::LessEqual)),
            ),
            ("[[ a -eq b ]]", BinaryOperator::Integer(Comparison::Equal)),
            (
                "[[ a =~ ^foo$ ]]",
                BinaryOperator::Other(NonIntegerBinaryOperator::Regex),
            ),
        ] {
            let cmd = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
            assert_matches!(cmd, CompoundCommand::DoubleBracket(CondExpr::Binary { operator, .. }) => {
                assert_eq!(operator, expected_op, "for input {input}");
            });
        }
    }

    #[test]
    fn quoted_operator_is_not_binary_operator() {
        let err = parse("[[ a '=' b ]]").unwrap_err();
        assert_eq!(
            err.cause,
            ErrorCause::Syntax(SyntaxError::UnexpectedCondToken)
        );
    }

    #[test]
    fn precedence_not_and_or() {
        let cmd = parse("[[ ! a && b || c ]]").unwrap();
        assert_eq!(cmd.to_string(), "[[ ! a && b || c ]]");
        assert_matches!(cmd, CompoundCommand::DoubleBracket(CondExpr::Or(lhs, rhs)) => {
            assert_matches!(*lhs, CondExpr::And(a, b) => {
                assert_matches!(*a, CondExpr::Not(_));
                assert_matches!(*b, CondExpr::Word(_));
            });
            assert_matches!(*rhs, CondExpr::Word(_));
        });
    }

    #[test]
    fn grouping_overrides_precedence() {
        let cmd = parse("[[ a && ( b || c ) ]]").unwrap();
        assert_eq!(cmd.to_string(), "[[ a && ( b || c ) ]]");
        assert_matches!(cmd, CompoundCommand::DoubleBracket(CondExpr::And(_, rhs)) => {
            assert_matches!(*rhs, CondExpr::Group(inner) => {
                assert_matches!(*inner, CondExpr::Or(_, _));
            });
        });
    }

    #[test]
    fn newline_positions_match_bash() {
        for (input, expected) in [
            ("[[\nfoo ]]", "[[ foo ]]"),
            ("[[ !\nfoo ]]", "[[ ! foo ]]"),
            ("[[ a &&\nb ]]", "[[ a && b ]]"),
            ("[[ a ||\nb ]]", "[[ a || b ]]"),
            ("[[ (\na ) ]]", "[[ ( a ) ]]"),
            ("[[ -n a\n]]", "[[ -n a ]]"),
            ("[[ a = a\n]]", "[[ a = a ]]"),
            ("[[ a =~ a\n]]", "[[ a =~ a ]]"),
            ("[[ a = a\n&& b ]]", "[[ a = a && b ]]"),
            ("[[ ( a )\n]]", "[[ ( a ) ]]"),
            ("[[ ( a )\n&& b ]]", "[[ ( a ) && b ]]"),
            ("[[ ( a = a\n) ]]", "[[ ( a = a ) ]]"),
        ] {
            let cmd = parse(input).unwrap_or_else(|e| panic!("{input:?}: {e}"));
            assert_eq!(cmd.to_string(), expected, "for input {input:?}");
        }

        for input in [
            "[[ a\n]]",
            "[[ a\n&& b ]]",
            "[[ ( a\n) ]]",
            "[[ -n\na ]]",
            "[[ a =\na ]]",
            "[[ !\n]]",
        ] {
            assert!(parse(input).is_err(), "expected error for {input:?}");
        }
    }

    #[test]
    fn newline_reads_pending_here_doc_contents() {
        for (input, expected) in [
            (
                "cat <<E && [[ a &&\nbody\nE\nb ]]",
                "cat <<E && [[ a && b ]]",
            ),
            ("cat <<E; [[\nbody\nE\na ]]", "cat <<E; [[ a ]]"),
            ("cat <<E && [[ -n a\nbody\nE\n]]", "cat <<E && [[ -n a ]]"),
        ] {
            let mut lexer = Lexer::with_code(input);
            let mut parser = Parser::new(&mut lexer);
            let list = parser
                .command_line()
                .now_or_never()
                .unwrap()
                .unwrap()
                .unwrap();
            assert_eq!(list.to_string(), expected, "for input {input:?}");
            let first = &list.0[0].and_or.first.commands[0];
            assert_matches!(first.as_ref(), crate::syntax::Command::Simple(s) => {
                assert_matches!(&s.redirs[0].body, crate::syntax::RedirBody::HereDoc(hd) => {
                    assert_eq!(hd.content.get().unwrap().to_string(), "body\n");
                });
            });
        }
    }

    #[test]
    fn regex_rhs_allows_alternation_and_grouping() {
        for (input, expected_rhs) in [
            ("[[ a =~ a|b ]]", "a|b"),
            ("[[ '' =~ a|| ]]", "a||"),
            ("[[ '' =~ ||a ]]", "||a"),
            ("[[ a =~ (a) ]]", "(a)"),
            (r"[[ '  (  ' =~ ( ( \( ) ) ]]", r"( ( \( ) )"),
            ("[[ 'é x ' =~ ( x ) ]]", "( x )"),
            ("[[ a =~ (\\\na) ]]", "(a)"),
            ("[[ -n =~ -n ]]", "-n"),
            ("[[ -n =~ (a) ]]", "(a)"),
            ("[[ -n =~ a|b ]]", "a|b"),
            ("[[ -n =~ ||$((x=1)) ]]", "||$((x=1))"),
        ] {
            let cmd = parse(input).unwrap_or_else(|e| panic!("{input}: {e}"));
            assert_matches!(cmd, CompoundCommand::DoubleBracket(CondExpr::Binary { rhs, .. }) => {
                assert_eq!(rhs.to_string(), expected_rhs, "for input {input}");
            });
        }
    }

    #[test]
    fn unary_operator_with_regex_operator_as_operand() {
        let cmd = parse("[[ -n =~ ]]").unwrap();
        assert_matches!(
            cmd,
            CompoundCommand::DoubleBracket(CondExpr::Unary {
                operator: UnaryOperator::String(yash_env::test_op::StringUnaryOperator::NonEmpty),
                operand,
                ..
            }) => {
                assert_eq!(operand.to_string(), "=~");
            }
        );
    }

    #[test]
    fn regex_rhs_does_not_recognize_non_leading_tilde() {
        let cmd = parse("[[ '~' =~ (~) ]]").unwrap();
        assert_matches!(cmd, CompoundCommand::DoubleBracket(CondExpr::Binary { rhs, .. }) => {
            assert_eq!(rhs.to_string(), "(~)");
            assert!(
                rhs.units
                    .iter()
                    .all(|unit| !matches!(unit, crate::syntax::WordUnit::Tilde { .. }))
            );
        });
    }

    #[test]
    fn bang_alone_is_error() {
        let err = parse("[[ ! ]]").unwrap_err();
        assert_eq!(
            err.cause,
            ErrorCause::Syntax(SyntaxError::MissingCondOperand)
        );
    }

    #[test]
    fn empty_expression_is_error() {
        let err = parse("[[ ]]").unwrap_err();
        assert_eq!(
            err.cause,
            ErrorCause::Syntax(SyntaxError::EmptyDoubleBracket)
        );
    }

    #[test]
    fn unclosed_double_bracket_is_error() {
        let err = parse("[[ a").unwrap_err();
        assert_matches!(
            err.cause,
            ErrorCause::Syntax(SyntaxError::UnclosedDoubleBracket { .. })
        );
    }

    #[test]
    fn unclosed_parenthesis_is_error() {
        let err = parse("[[ ( a ]]").unwrap_err();
        assert_matches!(
            err.cause,
            ErrorCause::Syntax(SyntaxError::UnclosedCondParen { .. })
        );
    }

    #[test]
    fn missing_rhs_is_error() {
        let err = parse("[[ a = ]]").unwrap_err();
        assert_eq!(
            err.cause,
            ErrorCause::Syntax(SyntaxError::MissingCondOperand)
        );
    }

    #[test]
    fn portable_mode_rejects_double_bracket() {
        let mut lexer = Lexer::with_code("[[ a ]]");
        let mut mode = yash_env::parser::Mode::default();
        mode.portable = true;
        lexer.set_mode(mode);
        let mut parser = Parser::new(&mut lexer);
        let err = parser.double_bracket().now_or_never().unwrap().unwrap_err();
        assert_eq!(
            err.cause,
            ErrorCause::Syntax(SyntaxError::NonPortableDoubleBracketCommand)
        );
    }
}
