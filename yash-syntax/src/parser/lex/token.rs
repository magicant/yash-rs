// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2020 WATANABE Yuki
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

//! Part of the lexer that parses backquotes

use super::core::Lexer;
use super::core::Token;
use super::core::TokenId;
use super::core::WordContext;
use super::core::WordLexer;
use super::core::is_blank;
use super::op::is_operator_char;
use crate::parser::core::Result;
use crate::syntax::MaybeLiteral as _;
use crate::syntax::TextUnit;
use crate::syntax::Word;
use crate::syntax::WordUnit;

/// Tests whether the given character is a token delimiter.
///
/// A character is a token delimiter if it is either a whitespace or [operator](is_operator_char).
pub fn is_token_delimiter_char(c: char) -> bool {
    is_operator_char(c) || is_blank(c)
}

impl Lexer<'_> {
    /// Determines the token ID for the word.
    ///
    /// This is a helper function used by [`Lexer::token`] and does not support
    /// operators.
    async fn token_id(&mut self, word: &Word) -> Result<TokenId> {
        if word.units.is_empty() {
            return Ok(TokenId::EndOfInput);
        }

        if let Some(literal) = word.to_string_if_literal() {
            // keyword?
            if let Ok(keyword) = literal.parse() {
                return Ok(TokenId::Token(Some(keyword)));
            }

            // IO_NUMBER?
            if literal.chars().all(|c| c.is_ascii_digit())
                && matches!(self.peek_char().await?, Some('<' | '>'))
            {
                return Ok(TokenId::IoNumber);
            }
        }

        // IO_LOCATION?
        if word.units.first() == Some(&WordUnit::Unquoted(TextUnit::Literal('{'))) {
            let braced = match word.units.last() {
                Some(WordUnit::Unquoted(TextUnit::Literal('}'))) => word.units.len() >= 3,
                Some(WordUnit::Unquoted(TextUnit::Backslashed('}'))) => true,
                Some(WordUnit::Unquoted(TextUnit::BracedParam(_))) => true,
                _ => false,
            };
            if braced && matches!(self.peek_char().await?, Some('<' | '>')) {
                return Ok(TokenId::IoLocation);
            }
        }

        Ok(TokenId::Token(None))
    }

    /// Parses a token.
    ///
    /// If there is no more token that can be parsed, the result is a token with an empty word and
    /// [`EndOfInput`](TokenId::EndOfInput) token identifier.
    pub async fn token(&mut self) -> Result<Token> {
        if let Some(op) = self.operator().await? {
            return Ok(op);
        }

        let index = self.index();

        let mut word_lexer = WordLexer {
            lexer: self,
            context: WordContext::Word,
        };
        let mut word = word_lexer.word(is_token_delimiter_char).await?;
        word.parse_tilde_front();

        let id = self.token_id(&word).await?;

        Ok(Token { word, id, index })
    }

    /// Parses the right-hand side of `=~` inside `[[ ... ]]`.
    ///
    /// Unquoted `|`, `(`, and matched `)` are included as part of the word,
    /// and blanks inside parentheses are preserved. Line continuations are
    /// removed by the lexer, and tilde expansion is recognized only at the
    /// start of the assembled word.
    ///
    /// Returns `Ok(None)` if no regex word starts at the current position
    /// (including when the next token is `]]`).
    pub(crate) async fn cond_regex_word(&mut self) -> Result<Option<Word>> {
        use crate::syntax::MaybeLiteral as _;

        let index = self.index();
        let mut units = Vec::new();
        let mut paren_depth: usize = 0;

        loop {
            let mut word_lexer = WordLexer {
                lexer: self,
                context: WordContext::Word,
            };
            while let Some(unit) = word_lexer
                .word_unit(|c| {
                    if paren_depth > 0 {
                        matches!(c, '\n' | '(' | ')')
                    } else {
                        is_token_delimiter_char(c)
                    }
                })
                .await?
            {
                units.push(unit);
            }

            match self.peek_char().await? {
                Some('(') => {
                    self.consume_char();
                    paren_depth += 1;
                    units.push(WordUnit::Unquoted(TextUnit::Literal('(')));
                }
                Some(')') if paren_depth > 0 => {
                    self.consume_char();
                    paren_depth -= 1;
                    units.push(WordUnit::Unquoted(TextUnit::Literal(')')));
                }
                Some('|') => {
                    self.consume_char();
                    units.push(WordUnit::Unquoted(TextUnit::Literal('|')));
                }
                _ => break,
            }
        }

        if units.is_empty() {
            return Ok(None);
        }

        let location = self.location_range(index..self.index());
        let mut word = Word { units, location };
        if paren_depth == 0 && word.to_string_if_literal().as_deref() == Some("]]") {
            self.rewind(index);
            return Ok(None);
        }
        word.parse_tilde_front();
        Ok(Some(word))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::Source;
    use futures_util::FutureExt as _;

    #[test]
    fn lexer_token_empty() {
        // If there's no word unit that can be parsed, it is the end of input.
        let mut lexer = Lexer::with_code("");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(*t.word.location.code.value.borrow(), "");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 0..0);
        assert_eq!(t.id, TokenId::EndOfInput);
        assert_eq!(t.index, 0);
    }

    #[test]
    fn lexer_token_non_empty() {
        let mut lexer = Lexer::with_code("abc ");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.word.units.len(), 3);
        assert_eq!(t.word.units[0], WordUnit::Unquoted(TextUnit::Literal('a')));
        assert_eq!(t.word.units[1], WordUnit::Unquoted(TextUnit::Literal('b')));
        assert_eq!(t.word.units[2], WordUnit::Unquoted(TextUnit::Literal('c')));
        assert_eq!(*t.word.location.code.value.borrow(), "abc ");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 0..3);
        assert_eq!(t.id, TokenId::Token(None));
        assert_eq!(t.index, 0);

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some(' ')));
    }

    #[test]
    fn lexer_token_tilde() {
        let mut lexer = Lexer::with_code("~a:~");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(
            t.word.units,
            [WordUnit::Tilde {
                name: "a:~".to_string(),
                followed_by_slash: false
            }]
        );
    }

    #[test]
    fn lexer_token_io_number_delimited_by_less() {
        let mut lexer = Lexer::with_code("12<");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.word.units.len(), 2);
        assert_eq!(t.word.units[0], WordUnit::Unquoted(TextUnit::Literal('1')));
        assert_eq!(t.word.units[1], WordUnit::Unquoted(TextUnit::Literal('2')));
        assert_eq!(*t.word.location.code.value.borrow(), "12<");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 0..2);
        assert_eq!(t.id, TokenId::IoNumber);
        assert_eq!(t.index, 0);

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some('<')));
    }

    #[test]
    fn lexer_token_io_number_delimited_by_greater() {
        let mut lexer = Lexer::with_code("0>>");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.word.units.len(), 1);
        assert_eq!(t.word.units[0], WordUnit::Unquoted(TextUnit::Literal('0')));
        assert_eq!(*t.word.location.code.value.borrow(), "0>>");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 0..1);
        assert_eq!(t.id, TokenId::IoNumber);
        assert_eq!(t.index, 0);

        assert_eq!(
            lexer.location().now_or_never().unwrap().unwrap().range,
            1..2
        );
    }

    #[test]
    fn lexer_token_digit_followed_by_semicolon() {
        let mut lexer = Lexer::with_code("12;");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.word.units.len(), 2);
        assert_eq!(t.word.units[0], WordUnit::Unquoted(TextUnit::Literal('1')));
        assert_eq!(t.word.units[1], WordUnit::Unquoted(TextUnit::Literal('2')));
        assert_eq!(*t.word.location.code.value.borrow(), "12;");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 0..2);
        assert_eq!(t.id, TokenId::Token(None));
        assert_eq!(t.index, 0);

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some(';')));
    }

    #[test]
    fn lexer_token_digit_followed_by_blank() {
        // A digit is recognized as an IO_NUMBER only when `<` or `>` immediately
        // follows it; an intervening blank prevents the recognition.
        let mut lexer = Lexer::with_code("1 <");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.word.units.len(), 1);
        assert_eq!(t.word.units[0], WordUnit::Unquoted(TextUnit::Literal('1')));
        assert_eq!(*t.word.location.code.value.borrow(), "1 <");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 0..1);
        assert_eq!(t.id, TokenId::Token(None));
        assert_eq!(t.index, 0);

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some(' ')));
    }

    #[test]
    fn lexer_token_io_location_delimited_by_less() {
        let mut lexer = Lexer::with_code("{n}<");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.word.units.len(), 3);
        assert_eq!(t.word.units[0], WordUnit::Unquoted(TextUnit::Literal('{')));
        assert_eq!(t.word.units[1], WordUnit::Unquoted(TextUnit::Literal('n')));
        assert_eq!(t.word.units[2], WordUnit::Unquoted(TextUnit::Literal('}')));
        assert_eq!(*t.word.location.code.value.borrow(), "{n}<");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 0..3);
        assert_eq!(t.id, TokenId::IoLocation);
        assert_eq!(t.index, 0);

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some('<')));
    }

    #[test]
    fn lexer_token_io_location_delimited_by_greater() {
        let mut lexer = Lexer::with_code("{n}>");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.id, TokenId::IoLocation);

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some('>')));
    }

    #[test]
    fn lexer_token_io_location_ending_with_backslashed_brace() {
        let mut lexer = Lexer::with_code(r"{\}<");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.id, TokenId::IoLocation);

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some('<')));
    }

    #[test]
    fn lexer_token_io_location_ending_with_braced_parameter() {
        let mut lexer = Lexer::with_code("{${n}<");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.id, TokenId::IoLocation);

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some('<')));
    }

    #[test]
    fn lexer_token_empty_braces_followed_by_less() {
        let mut lexer = Lexer::with_code("{}<");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.id, TokenId::Token(None));

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some('<')));
    }

    #[test]
    fn lexer_token_braced_word_not_followed_by_less_or_greater() {
        let mut lexer = Lexer::with_code("{n};");

        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(t.id, TokenId::Token(None));

        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some(';')));
    }

    #[test]
    fn lexer_token_after_blank() {
        let mut lexer = Lexer::with_code(" a  ");

        lexer.skip_blanks().now_or_never().unwrap().unwrap();
        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(*t.word.location.code.value.borrow(), " a  ");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 1..2);
        assert_eq!(t.id, TokenId::Token(None));
        assert_eq!(t.index, 1);

        lexer.skip_blanks().now_or_never().unwrap().unwrap();
        let t = lexer.token().now_or_never().unwrap().unwrap();
        assert_eq!(*t.word.location.code.value.borrow(), " a  ");
        assert_eq!(t.word.location.code.start_line_number.get(), 1);
        assert_eq!(*t.word.location.code.source, Source::Unknown);
        assert_eq!(t.word.location.range, 4..4);
        assert_eq!(t.id, TokenId::EndOfInput);
        assert_eq!(t.index, 4);
    }

    #[test]
    fn cond_regex_word_empty_and_closing_bracket() {
        let mut lexer = Lexer::with_code("");
        assert_eq!(lexer.cond_regex_word().now_or_never().unwrap(), Ok(None));

        let mut lexer = Lexer::with_code("]]");
        assert_eq!(lexer.cond_regex_word().now_or_never().unwrap(), Ok(None));
        assert_eq!(lexer.peek_char().now_or_never().unwrap(), Ok(Some(']')));
    }

    #[test]
    fn cond_regex_word_alternation_and_grouping() {
        for (input, expected) in [
            ("a|b ", "a|b"),
            ("a|| ", "a||"),
            ("||a ", "||a"),
            (r"( ( \( ) ) ", r"( ( \( ) )"),
            ("(a))", "(a)"),
        ] {
            let mut lexer = Lexer::with_code(input);
            let word = lexer
                .cond_regex_word()
                .now_or_never()
                .unwrap()
                .unwrap()
                .unwrap();
            assert_eq!(word.to_string(), expected, "for input {input:?}");
        }
    }

    #[test]
    fn cond_regex_word_skips_line_continuation() {
        let mut lexer = Lexer::with_code("(\\\na)");
        let word = lexer
            .cond_regex_word()
            .now_or_never()
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(word.to_string(), "(a)");
    }

    #[test]
    fn cond_regex_word_recognizes_leading_tilde_only() {
        let mut lexer = Lexer::with_code("~");
        let word = lexer
            .cond_regex_word()
            .now_or_never()
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(matches!(word.units.as_slice(), [WordUnit::Tilde { .. }]));

        let mut lexer = Lexer::with_code("(~)");
        let word = lexer
            .cond_regex_word()
            .now_or_never()
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(word.to_string(), "(~)");
        assert!(
            word.units
                .iter()
                .all(|unit| !matches!(unit, WordUnit::Tilde { .. }))
        );
    }
}
