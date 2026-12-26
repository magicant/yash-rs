# Double-bracket commands

(Since 3.9.0) The **double-bracket command** (`[[ ... ]]`) evaluates a conditional expression and sets the exit status to 0 if the expression is true, 1 if it is false, or 2 if an operator error occurs. Unlike the [`test` built-in](../../builtins/test.md), `[[ ... ]]` is a compound command delimited by the `[[` and `]]` [reserved words](../words/keywords.md), so its operators are recognized during parsing rather than after expansion.

## Syntax

```sh
[[ EXPRESSION ]]
```

An empty expression (`[[ ]]`) is a syntax error.

`EXPRESSION` is built from primary expressions combined with the following operators, listed from highest to lowest precedence:

| Operator | Meaning |
|----------|---------|
| `( EXPRESSION )` | Grouping |
| `! EXPRESSION` | Logical negation |
| `EXPRESSION && EXPRESSION` | Logical AND (short-circuiting) |
| `EXPRESSION \|\| EXPRESSION` | Logical OR (short-circuiting) |

The `-a` and `-o` operators are not logical operators inside `[[ ... ]]`. In particular, `-o` is always the unary shell option operator.

## Primary expressions

A single word without an operator is true if it is non-empty after expansion.

The unary and binary primary operators are the same as those documented for the [`test` built-in](../../builtins/test.md), with the following differences:

- **No field splitting or pathname expansion**: Operands undergo tilde expansion, parameter expansion, command substitution, arithmetic expansion, and quote removal, but not field splitting or pathname expansion.
- **Unquoted unary operators**: If the first word of a primary expression is an unquoted unary operator (such as `-f` or `-n`), the next word is always parsed as its operand, even if it has the same spelling as a binary operator. To compare a literal string matching a unary operator on the left-hand side of a binary operator, quote it (for example, `[[ '-f' = -f ]]` rather than `[[ -f = -f ]]`, which is a syntax error). By contrast, the [`test` built-in](../../builtins/test.md) determines operators from the argument count, so `test -f = -f` is treated as a binary comparison.
- **Pattern matching for `=`, `==`, and `!=`**: The right-hand side is interpreted as a [shell pattern](../../patterns.md) when unquoted; quoted characters match literally.
- **Quoting in `=~`**: Quoted characters on the right-hand side of `=~` outside bracket expressions (`[...]`) are escaped so that extended regular expression metacharacters match literally. Unbalanced unquoted `(` and `)` inside a bracket expression (such as `[[ '(' =~ [(] ]]` or `[[ ')' =~ [)] ]]`) cause a syntax error; quote them (for example, `[[ '(' =~ ["("] ]]`) or pass the pattern through a variable.
- **String ordering operators without redirection**: `<`, `<=`, `>`, and `>=` are parsed as binary comparison operators inside `[[ ... ]]` without needing to be quoted.
- **Arithmetic evaluation for integer comparisons**: The operands of `-eq`, `-ne`, `-lt`, `-le`, `-gt`, and `-ge` are evaluated as [arithmetic expressions](../../arithmetic.md) instead of strict decimal integers.

Because `[[ ... ]]` evaluates integer comparison operands as arithmetic expressions, expressions such as `1+1` and variable names are accepted, and leading zeros denote octal numbers. By contrast, the [`test` built-in](../../builtins/test.md#integer-operators) parses them strictly as decimal integers:

```shell
$ [[ 1+1 -eq 2 ]] && echo yes
yes
$ [[ 010 -eq 8 ]] && echo octal
octal
$ test 010 -eq 8 || echo decimal
decimal
```

## Exit status

0 if the expression is true, 1 if it is false, and 2 if an operator error occurs. If an operand expansion or arithmetic evaluation fails, execution is interrupted with a non-zero exit status instead of returning normally.

## Examples

```shell
$ name=foobar
$ [[ $name == foo* ]] && echo matched
matched
$ [[ $name == "foo*" ]] || echo literal
literal
$ [[ abc < abd ]] && echo ordered
ordered
$ [[ "" && $(echo skipped) ]] || echo short-circuited
short-circuited
```

## Compatibility

The `[[ ... ]]` command is not specified by POSIX. Enabling the [`portable` option](../../environment/options.md#portable) rejects it as a syntax error.

The syntax originates from KornShell and is also implemented in shells such as Bash and Zsh, but behavior varies in several details:

- **Regular expression captures**: `=~` only tests whether the string matches; it does not currently set a capture variable such as `BASH_REMATCH` (Bash) or `match` (Zsh).
- **Quoting in `=~`**: Quoted characters on the right-hand side of `=~` outside bracket expressions (`[...]`) are escaped to match literally, matching Bash 3.2+. By contrast, ksh and Zsh pass quoted characters directly to the regular expression engine (for example, `[[ abc =~ "a.c" ]]` succeeds in ksh and Zsh, but fails in Bash and yash-rs).
- **Expanded backslash before a quoted character in `=~`**: Outside bracket expressions (`[...]`), an unquoted backslash produced by expansion quotes the following character even if that character is already quoted, matching `case` and `=` (for example, with `bs='\'`, `[[ bfoo =~ ^$bs'bfoo'$ ]]` succeeds and `[[ 'a foo' =~ $bs'bfoo' ]]` fails). In yash 2, Bash, ksh, and Zsh, both of these commands give the opposite result.
- **Additional operators**: `===`, `!==`, `<=`, `>=`, and the version comparison operators (`-veq`, `-vne`, `-vlt`, `-vle`, `-vgt`, `-vge`) are not supported in all other shells.
- **Collating order**: `<`, `<=`, `>`, `>=`, `===`, and `!==` currently compare strings in the order of Unicode code points rather than the collating order of the current locale.
- **Patterns**: Pattern matching for `=`, `==`, and `!=` does not support extended glob patterns such as `@(a|b)`.
- **Array subscripts**: `-v` rejects names with an array subscript (such as `a[0]`).
- **Arithmetic errors**: An empty or invalid operand in an integer comparison (such as `[[ $unset -eq 0 ]]`) fails as an arithmetic evaluation error and interrupts execution. Bash, ksh, and Zsh treat an empty operand as `0`, and yash 2 reports an error with exit status 2 without interrupting execution.
- **Tilde expansion in patterns and regexes**: The result of tilde expansion on the right-hand side of `=`, `==`, `!=`, or `=~` is interpreted as a pattern or regular expression, matching yash 2 and ksh. Bash and Zsh treat the expanded value literally.
- **Newlines**: Unquoted newlines are allowed after `[[`, `!`, `&&`, `||`, `(`, unary primary expressions, binary primary expressions, and `)`, matching Bash. Other positions inside `[[ ... ]]` (such as after a bare word primary or after a unary or binary operator) are syntax errors. Zsh allows newlines elsewhere inside `[[ ... ]]` as well.
- **Unquoted unary operators**: Always treating an unquoted unary operator's following word as its operand matches Bash, ksh, and yash 2 (so `[[ -f = -f ]]` is a syntax error, while `[[ -n =~ || a ]]` is parsed as `[[ -n =~ ]] || [[ a ]]`). Zsh parses `[[ -f = -f ]]` as a binary comparison instead.
