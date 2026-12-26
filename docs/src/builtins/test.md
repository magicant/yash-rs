# Test built-in

(Since 3.9.0) The **`test`** built-in evaluates a conditional expression. It is also available as the **`[`** built-in.

## Synopsis

```sh
test [EXPRESSION]
```

```sh
[ [EXPRESSION] ]
```

## Description

The built-in evaluates the expression given as its arguments and returns an exit status of 0 if the expression is true and 1 if it is false. The expression is formed of the operators described below, each of which is a separate argument.

When invoked as `[`, the built-in requires the last argument to be `]`, which is not part of the expression.

The built-in does not accept any options. An argument that starts with `-` is an operator or an operand of the expression. In particular, `--` is not special.

### File operators

The following unary operators examine the file named by the operand. They are false if the file does not exist or its information cannot be obtained, for example because of a missing permission to search a directory in its path. Symbolic links are followed except for `-h` and `-L`.

| Operator | True if the file… |
|----------|-------------------|
| `-b FILE` | is a block special file |
| `-c FILE` | is a character special file |
| `-d FILE` | is a directory |
| `-e FILE` | exists |
| `-f FILE` | is a regular file |
| `-G FILE` | has the group ID equal to the effective group ID of the shell |
| `-g FILE` | has the set-group-ID bit |
| `-h FILE` | is a symbolic link |
| `-k FILE` | has the sticky bit |
| `-L FILE` | is a symbolic link |
| `-N FILE` | has been modified since it was last read, that is, its modification time is newer than its access time |
| `-O FILE` | is owned by the effective user ID of the shell |
| `-p FILE` | is a FIFO (named pipe) |
| `-r FILE` | is readable by the shell |
| `-S FILE` | is a socket |
| `-s FILE` | is not empty |
| `-u FILE` | has the set-user-ID bit |
| `-w FILE` | is writable by the shell |
| `-x FILE` | is executable by the shell (or searchable if it is a directory) |

The `-r`, `-w`, and `-x` operators check the permissions with the effective user and group IDs of the shell.

The following binary operators examine two files. Symbolic links are followed.

| Operator | True if… |
|----------|----------|
| `FILE1 -nt FILE2` | *file1* is newer than *file2*, that is, both files exist and *file1* has a newer modification time, or *file1* exists and *file2* does not |
| `FILE1 -ot FILE2` | *file1* is older than *file2*, that is, both files exist and *file1* has an older modification time, or *file2* exists and *file1* does not |
| `FILE1 -ef FILE2` | both paths resolve to the same file |

A file whose information cannot be obtained, for example because a directory in its path cannot be searched, is treated as if it did not exist. Therefore, a true result of `-nt` or `-ot` does not prove that the other file does not exist.

### String operators

| Operator | True if… |
|----------|----------|
| `-n STRING` | *string* is not empty |
| `-z STRING` | *string* is empty |
| `STRING1 = STRING2` | the strings are identical |
| `STRING1 == STRING2` | the strings are identical |
| `STRING1 != STRING2` | the strings are not identical |
| `STRING1 === STRING2` | the strings are equal in the collating order |
| `STRING1 !== STRING2` | the strings are not equal in the collating order |
| `STRING1 < STRING2` | *string1* sorts before *string2* |
| `STRING1 <= STRING2` | *string1* sorts before *string2* or they are equal |
| `STRING1 > STRING2` | *string1* sorts after *string2* |
| `STRING1 >= STRING2` | *string1* sorts after *string2* or they are equal |
| `STRING =~ REGEX` | *string* matches the extended regular expression *regex* |

Remember to quote `<` and `>` so that the shell does not take them as [redirection operators](../language/redirections/index.html).

The collating order is currently the order of Unicode code points, so `===` and `!==` give the same results as `=` and `!=`.

For `=~`, the regular expression is a POSIX extended regular expression interpreted by the system's C library. A match anywhere in the string makes the operator true; use `^` and `$` to anchor the expression. The operator is not available on some platforms.

### Integer operators

| Operator | True if… |
|----------|----------|
| `INTEGER1 -eq INTEGER2` | the integers are equal |
| `INTEGER1 -ne INTEGER2` | the integers are not equal |
| `INTEGER1 -lt INTEGER2` | *integer1* is less than *integer2* |
| `INTEGER1 -le INTEGER2` | *integer1* is less than or equal to *integer2* |
| `INTEGER1 -gt INTEGER2` | *integer1* is greater than *integer2* |
| `INTEGER1 -ge INTEGER2` | *integer1* is greater than or equal to *integer2* |

The operands are decimal integers optionally preceded by `+` or `-`, in the range of 64-bit signed integers. Leading zeros do not make an octal number: `010` is ten. By contrast, the [`[[ ... ]]` command](../language/commands/double_bracket.md#primary-expressions) evaluates integer comparison operands as [arithmetic expressions](../arithmetic.md).

### Version number operators

| Operator | True if… |
|----------|----------|
| `VERSION1 -veq VERSION2` | the versions are equal |
| `VERSION1 -vne VERSION2` | the versions are not equal |
| `VERSION1 -vlt VERSION2` | *version1* is less than *version2* |
| `VERSION1 -vle VERSION2` | *version1* is less than or equal to *version2* |
| `VERSION1 -vgt VERSION2` | *version1* is greater than *version2* |
| `VERSION1 -vge VERSION2` | *version1* is greater than or equal to *version2* |

Version numbers are compared from the beginning, character by character:

- Where both versions have a sequence of ASCII digits, the sequences are compared as decimal integers, so `0.10.0` is greater than `0.2.1` and `01` equals `1`.
- Otherwise, where only one version has an ASCII digit, that version is greater.
- Otherwise, where only one version has an ASCII letter or digit, that version is greater. The end of a version counts as neither, so `1a` is greater than `1`.
- Otherwise, if the characters differ, the rest of the versions are compared in the order of Unicode code points.

### Other operators

| Operator | True if… |
|----------|----------|
| `-o OPTION` | the [shell option](../environment/options.md) named *option* is enabled |
| `-o ?OPTION` | *option* is a valid shell option name |
| `-t FD` | the file descriptor *fd* is associated with a terminal |
| `-v NAME` | the [variable] named *name* is set |

Option names for `-o` are interpreted in the same way as [long option names](../environment/options.md) given to the [`set` built-in](set.md): case and non-alphanumeric characters are ignored, a name may be abbreviated as long as it is unambiguous, and the prefix `no` negates the option. For example, `test -o noclobber` is true if the `clobber` option is disabled. An invalid or ambiguous option name makes `-o` false.

`-t` is false if *fd* is not a decimal integer that is a valid file descriptor number.

`-v` is false for a variable that has been declared without a value, and true for a variable whose value is an empty string or an empty array. The name is not interpreted as a positional or special parameter, so `test -v 1` is false unless a variable named `1` exists. A name with an array subscript, such as `a[1]`, is an error.

### Combining expressions

The following operators combine expressions:

| Operator | True if… |
|----------|----------|
| `! EXPRESSION` | *expression* is false |
| `EXPRESSION1 -a EXPRESSION2` | both expressions are true |
| `EXPRESSION1 -o EXPRESSION2` | either expression is true |
| `( EXPRESSION )` | *expression* is true |

`!` binds tighter than `-a`, which binds tighter than `-o`. Parentheses can be used to change the grouping; quote them so that the shell does not take them as [grouping](../language/commands/grouping.md). `-a` does not evaluate the right-hand expression if the left-hand expression is false, and `-o` does not if the left-hand expression is true.

A single argument that does not form any of the above expressions is a string, and the expression is true if the string is not empty. An empty expression is false.

### Number of arguments

The interpretation of the arguments depends on their number, so that a string operand that looks like an operator is handled as expected:

- With no arguments, the expression is false.
- With one argument, the expression is true if the argument is not empty, even if the argument looks like an operator.
- With two arguments, if the first is `!`, the expression is the negation of the one-argument expression of the second. Otherwise, the first argument must be a unary operator.
- With three arguments, if the second is a binary operator (including `-a` and `-o`), the expression is the binary operation. Otherwise, if the first is `!`, the expression is the negation of the two-argument expression of the rest. Otherwise, if the first and the last are `(` and `)`, the expression is the one-argument expression of the second.
- With four arguments, if the first is `!`, the expression is the negation of the three-argument expression of the rest. Otherwise, if the first and the last are `(` and `)`, the expression is the two-argument expression inside them. Otherwise, the arguments are parsed as with five or more arguments.
- With five or more arguments, the arguments are parsed by the precedence described in [Combining expressions](#combining-expressions). If the arguments can be parsed in more than one way because an operand looks like an operator, the expression is an error. For example, `test -n -a -o x` is an error because it can mean both `( -n -a ) -o x` and `-n -a ( -o x )`.

For example, `test ! = !` compares two `!` strings, and `test -n = -n` compares two `-n` strings.

## Errors

It is an error if:

- the expression is not well formed or is ambiguous,
- an operand of an integer operator is not a valid integer,
- the regular expression of `=~` is invalid, or regular expressions are not available on the platform,
- an operand of `=~` contains a null character,
- the operand of `-v` has an array subscript, or
- the last argument to `[` is not `]`.

The [`portable` option](../environment/options.md#portable) causes additional errors; see [Compatibility](#compatibility).

## Exit status

0 if the expression is true, 1 if it is false, and 2 if an error occurs.

## Examples

```shell
$ test -d /
$ echo $?
0
$ [ abc = abd ]
$ echo $?
1
$ x=10
$ if [ "$x" -gt 9 ]; then echo "two digits"; fi
two digits
$ if test 1.10 -vgt 1.9; then echo newer; fi
newer
$ if [ ! -e /nonexistent ] && [ -n "$x" ]; then echo ok; fi
ok
```

## Compatibility

The `test` utility is specified by POSIX.1-2024. The following features are extensions that POSIX does not require:

- The operators `-G`, `-k`, `-N`, `-O`, `-o`, `-v`, `==`, `===`, `!==`, `<=`, `>=`, `=~`, and the version number operators
- The binary `-a` and `-o` operators and the parentheses for grouping, which POSIX.1-2024 removed
- Expressions with four arguments that do not start with `!`, and expressions with more than four arguments, whose results POSIX does not specify

Scripts should combine conditions with the shell syntax, such as `&&`, `||`, and [grouping](../language/commands/grouping.md), rather than with the `-a` and `-o` operators and the parentheses. The shell syntax works in all POSIX shells, and it does not suffer from the ambiguity that arises when an operand looks like an operator:

```shell
$ x='!' y=foo
$ [ "$x" = '!' ] && [ -n "$y" ] && echo yes
yes
$ { [ -d / ] || [ -d /nonexistent ]; } && [ "$y" != bar ] && echo yes
yes
```

Other shells resolve an ambiguous expression in their own ways instead of reporting an error, so the same expression may give different results in different shells.

POSIX requires `<` and `>` to compare strings in the collating order of the current locale. The built-in currently compares them in the order of Unicode code points. This may change when locale support is added in the future.

POSIX does not specify how integer operands are written. Some shells accept spaces around the integer, and some evaluate the operand as an arithmetic expression.

POSIX allows the built-in to return any exit status greater than 1 on an error, so portable scripts should not expect exactly 2.

When the [`portable` option](../environment/options.md#portable) is set, the built-in rejects the extensions listed above.

[variable]: ../language/parameters/variables.md
