# test-y.sh: yash-specific test of the test built-in

>file
mkdir dir
chmod +t dir
>accessed
touch -m -t 200001010000 accessed
>modified
touch -a -t 200001010000 modified

test_OE -e 0 'binary -a with true operands'
test a -a b
__IN__

test_OE -e 1 'binary -a with false operand'
test a -a ''
__IN__

test_OE -e 0 'binary -o with true operand'
test '' -o b
__IN__

test_OE -e 1 'binary -o with false operands'
test '' -o ''
__IN__

test_OE -e 1 'parentheses around single argument'
test '(' '' ')'
__IN__

test_OE -e 0 'parentheses around two arguments'
test '(' -n x ')'
__IN__

test_OE -e 0 'operator -a binds tighter than -o'
test x -o '' -a ''
__IN__

test_OE -e 0 '! with four arguments negates the rest'
test ! '' -a ''
__IN__

test_OE -e 1 '! binds tighter than -a with five or more arguments'
test ! '' -a '' -a x
__IN__

test_OE -e 1 'parentheses change precedence'
test '(' x -o '' ')' -a ''
__IN__

test_OE -e 0 'five or more arguments'
test a = a -a b != c
__IN__

test_OE -e 1 'operator -a does not evaluate right-hand side if left is false'
test '' -a '(' x -eq 0 ')'
__IN__

test_OE -e 0 'operator -o does not evaluate right-hand side if left is true'
test y -o '(' x -eq 0 ')'
__IN__

test_OE -e 0 'operator == with equal strings'
test abc == abc
__IN__

test_OE -e 1 'operator == with different strings'
test abc == abd
__IN__

test_OE -e 0 'operator === with equal strings'
test abc === abc
__IN__

test_OE -e 0 'operator !== with different strings'
test abc !== abd
__IN__

test_OE -e 0 'operator <= with equal strings'
test a '<=' a
__IN__

test_OE -e 1 'operator <= with greater string'
test b '<=' a
__IN__

test_OE -e 0 'operator >= with greater string'
test b '>=' a
__IN__

test_OE -e 1 'operator >= with smaller string'
test a '>=' b
__IN__

(
# Regular expressions are not available on some platforms. Skip the test cases
# that need them where the testee reports that they are not supported. Any
# other result, including other errors, is tested below.
if "$TESTEE" -c 'test a =~ a' 2>&1 >/dev/null | grep -q 'not supported'; then
    skip="true"
fi

test_OE -e 0 'operator =~ with matching string'
test abc =~ 'b+c$'
__IN__

test_OE -e 1 'operator =~ with non-matching string'
test abc =~ '^b'
__IN__

)

test_OE -e 0 'operator -veq with equivalent versions'
test 0.1.2-3 -veq 00.001.02-3
__IN__

test_OE -e 0 'operator -vne with different versions'
test 1.0 -vne 1
__IN__

test_OE -e 0 'operator -vlt compares numbers numerically'
test 0.2.1 -vlt 0.10.0
__IN__

test_OE -e 1 'operator -vle with greater version'
test 1.10 -vle 1.9
__IN__

test_OE -e 0 'operator -vgt with letter suffix'
test 1a -vgt 1
__IN__

test_OE -e 0 'operator -vge with equal versions'
test 2 -vge 2
__IN__

test_OE -e 0 'operator -k with sticky directory'
test -k dir
__IN__

test_OE -e 1 'operator -k with regular file'
test -k file
__IN__

test_OE -e 0 'operator -O with own file'
test -O file
__IN__

test_OE -e 1 'operator -O with missing file'
test -O nonexistent
__IN__

test_OE -e 1 'operator -G with missing file'
test -G nonexistent
__IN__

test_OE -e 0 'operator -N with file modified after access'
test -N modified
__IN__

test_OE -e 1 'operator -N with file accessed after modification'
test -N accessed
__IN__

test_OE -e 1 'operator -o with disabled option'
test -o allexport
__IN__

test_OE -e 0 'operator -o with enabled option'
set -a
test -o allexport
__IN__

test_OE -e 0 'operator -o with negated option name'
test -o noallexport
__IN__

test_OE -e 0 'operator -o with abbreviated option name'
set -a
test -o allex
__IN__

test_OE -e 1 'operator -o with unknown option name'
test -o no_such_option
__IN__

test_OE -e 0 'operator -o ? with valid option name'
test -o '?allexport'
__IN__

test_OE -e 1 'operator -o ? with invalid option name'
test -o '?no_such_option'
__IN__

test_OE -e 0 'operator -v with set variable'
x=
test -v x
__IN__

test_OE -e 1 'operator -v with unset variable'
unset x
test -v x
__IN__

test_OE -e 1 'operator -v with variable without value'
typeset x
test -v x
__IN__

test_OE -e 1 'operator -t with invalid file descriptor'
test -t x
__IN__

test_OE -e 1 'leading zeros in integer'
test 0010 -eq 8
__IN__

test_OE -e 0 'plus sign in integer'
test +1 -eq 1
__IN__

test_OE -e 0 'large integer'
test 9223372036854775807 -gt -9223372036854775808
__IN__

test_O -d -e 2 'unknown unary operator'
test -q x
__IN__

test_O -d -e 2 'three arguments without binary operator'
test a b c
__IN__

test_O -d -e 2 'invalid integer'
test 1x -eq 1
__IN__

test_O -d -e 2 'empty integer'
test '' -eq 0
__IN__

test_O -d -e 2 'integer with trailing space'
test '1 ' -eq 1
__IN__

test_O -d -e 2 'integer out of range'
test 9223372036854775808 -gt 0
__IN__

test_O -d -e 2 'unclosed parenthesis'
test '(' a -o b c
__IN__

test_O -d -e 2 'extra argument'
test a b c d e
__IN__

test_O -d -e 2 'invalid regular expression'
test a =~ 'a('
__IN__

test_O -d -e 2 'operator -v with array subscript'
test -v 'a[1]'
__IN__

test_OE -e 0 'operator as operand in expression with only one parse'
test '(' -n ')' -a !
__IN__

test_O -d -e 2 'ambiguous expression'
test -n -a -o x
__IN__

test_O -d -e 2 '[ without ]'
[ a = a
__IN__

test_O -d -e 2 'binary -a is rejected with portable option' -o portable
test a -a b
__IN__

test_O -d -e 2 'parentheses is rejected with portable option' -o portable
test '(' a ')'
__IN__

test_O -d -e 2 'four arguments in other forms is rejected with portable option' \
    -o portable
test -n a -o b
__IN__

test_O -d -e 2 'five arguments is rejected with portable option' -o portable
test ! ! ! ! x
__IN__

test_O -d -e 2 'operator == operator is rejected with portable option' -o portable
test a == a
__IN__

test_O -d -e 2 'operator -k operator is rejected with portable option' -o portable
test -k dir
__IN__

test_O -d -e 2 'operator -o operator is rejected with portable option' -o portable
test -o allexport
__IN__

test_O -d -e 2 'operator -v operator is rejected with portable option' -o portable
test -v x
__IN__

test_O -d -e 2 'operator =~ operator is rejected with portable option' -o portable
test a =~ a
__IN__

test_O -d -e 2 'operator -veq operator is rejected with portable option' -o portable
test 1 -veq 1
__IN__

test_OE -e 0 'POSIX expression is accepted with portable option' -o portable
test ! a = b
__IN__
