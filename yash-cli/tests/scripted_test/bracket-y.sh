# bracket-y.sh: yash-specific test of the double-bracket command

test_OE -e 1 'single empty string primary'
[[ '' ]]
__IN__

test_OE -e 0 'single normal string primary'
[[ foo ]]
__IN__

test_OE -e 0 'single dash-starting string primary'
[[ -# ]] && [[ -- ]] && [[ -no-such-operator ]]
__IN__

test_OE -e 0 'single quoted-operator string primary'
[[ -\f ]]
__IN__

test_OE -e 0 'single string primary expanding to operator'
op=-f
[[ $op ]]
__IN__

test_OE -e 0 'single unary primary -d'
[[ -d / ]] && ! [[ -d /dev/null ]]
__IN__

test_OE -e 0 'single unary primary -n'
[[ -n -n ]] && ! [[ -n """" ]]
__IN__

test_OE -e 0 'single unary primary with operator-looking operand'
[[ -n -eq ]] && [[ -n ! ]]
__IN__

test_OE -e 0 'single binary primary -eq'
[[ 0 -eq 0 ]] && ! [[ -1 -eq 1 ]]
__IN__

test_OE -e 0 'integer comparison uses arithmetic evaluation'
n=5
[[ 1+1 -eq 2 ]] && [[ n -eq 5 ]] && [[ 010 -eq 8 ]] && [[ 2 -lt 10 ]]
__IN__

test_OE -e 0 'single binary primary -vlt'
[[ 0.2.3 -vlt 0.10 ]] && ! [[ 01.2 -vlt 1.2 ]]
__IN__

test_OE -e 0 'single binary primary <'
[[ 0 < 1 ]] && ! [[ a < a ]]
__IN__

test_OE -e 0 'single binary primary >'
[[ 14.0 > 13.0 ]] && ! [[ foo > foo ]]
__IN__

test_OE -e 0 'string order operators <= and >='
[[ abc <= abc ]] && [[ abc <= abd ]] && [[ abd >= abc ]] && [[ abc >= abc ]]
__IN__

test_OE -e 0 'literal pattern matching with binary primary ='
[[ foobar = f*b?r ]] && ! [[ foobar = "f*b?r" ]]
__IN__

test_OE -e 0 'expanded pattern matching with binary primary ='
lhs='foobar' rhs='f*b?r'
[[ "$lhs" = $rhs ]] && ! [[ "$lhs" = "$rhs" ]]
__IN__

test_OE -e 0 'bracket pattern with binary primary ='
# TODO yash-fnmatch currently treats quoted "-" as a range operator
[[ b = [a"-"c] ]] && ! [[ - = [a"-"c] ]] && ! [[ \\ = ["."] ]]
__IN__

test_OE -e 0 'literal pattern matching with binary primary =='
[[ foobar == f*b?r ]] && ! [[ foobar == "f*b?r" ]]
__IN__

test_OE -e 0 'expanded pattern matching with binary primary =='
lhs='foobar' rhs='f*b?r'
[[ "$lhs" == $rhs ]] && ! [[ "$lhs" == "$rhs" ]]
__IN__

test_OE -e 0 'literal pattern matching with binary primary !='
! [[ foobar != f*b?r ]] && [[ foobar != "f*b?r" ]]
__IN__

test_OE -e 0 'expanded pattern matching with binary primary !='
lhs='foobar' rhs='f*b?r'
! [[ "$lhs" != $rhs ]] && [[ "$lhs" != "$rhs" ]]
__IN__

test_OE -e 0 'unquoted backslash is special in pattern'
bs='\'
[[ $bs = $bs$bs ]] && [[ $bs == $bs$bs ]] && ! [[ $bs != $bs ]]
__IN__

test_OE -e 0 'unary -v and -o'
x=''
set -o noclobber
[[ -v x ]] && ! [[ -v unset_variable ]] &&
    [[ -o noclobber ]] && [[ -o ?noclobber ]] && ! [[ -o ?no_such_option ]]
__IN__

test_OE -e 0 'unary file operator'
: > regular_file
[[ -f regular_file ]] && ! [[ -d regular_file ]]
__IN__

test_oE -e 0 'no field splitting or pathname expansion'
: > match.txt
x='a  b'
[[ $x == 'a  b' ]] && echo no_split
[[ match.* == 'match.*' ]] && echo ok
__IN__
no_split
ok
__OUT__

test_OE -e 0 'literal regex matching with binary primary =~'
[[ abc123xyz =~ c[[:digit:]]*x ]] && ! [[ abc =~ b'*' ]]
__IN__

test_OE -e 0 'expanded pattern matching with binary primary =~'
lhs='abc123xyz' rhs='c[[:digit:]]*x'
[[ "$lhs" =~ $rhs ]] && ! [[ "$lhs" =~ "$rhs" ]]
__IN__

test_OE -e 0 'dollars with binary primary =~'
[[ abc =~ c$ ]] && ! [[ abc =~ ^c$ ]]
__IN__

test_OE -e 0 'vertical bars with binary primary =~'
[[ a =~ a|b ]] && [[ b =~ a|b|c ]]
__IN__

test_OE -e 0 'successive vertical bars with binary primary =~' -n
[[ '' =~ a|| ]]
[[ '' =~ ||a ]]
__IN__

test_OE -e 0 'parentheses with binary primary =~'
[[ a =~ (a) ]] && [[ '  (  ' =~ ( ( \( ) ) ]]
__IN__

test_OE -e 0 'combination of specials with binary primary =~'
a=1 b=2 c=3
[[ 123 =~ $a($b|\\)$c`` ]]
__IN__

test_OE -e 0 'escaping with binary primary =~ (backslash)'
[[ \\ =~ \\ ]] && ! [[ \\ =~ \\\\ ]]
__IN__

test_OE -e 0 'escaping with binary primary =~ (parentheses)'
[[ \(a\) =~ \(a\) ]] && ! [[ a =~ \(a\) ]]
__IN__

test_OE -e 0 'escaping with binary primary =~ (vertical bar)'
[[ \| =~ \| ]] && ! [[ '' =~ \| ]]
__IN__

test_OE -e 0 'escaping with binary primary =~ (braces)'
[[ a\{3\} =~ a\{3\} ]] && ! [[ aaa =~ a\{3\} ]]
__IN__

test_OE -e 0 'quoting with binary primary =~'
[[ ".+" =~ ".+" ]] && ! [[ a =~ ".+" ]]
__IN__

test_OE -e 0 'expanded specials with binary primary =~ (w/o quotes)'
a='*' b='|' bb='\|' p='(a|b)'
[[ abc =~ ab${a}c ]] && [[ a =~ a${b}b ]] && ! [[ a =~ a${bb}b ]] &&
    [[ a =~ $p ]] && [[ a =~ ($(echo a)) ]]
__IN__

test_OE -e 0 'expanded specials with binary primary =~ (w/ quotes)'
a='*' b='|' bb='\|' p='(a|b)'
! [[ abc =~ "ab${a}c" ]] && ! [[ a =~ "a${b}b" ]] && ! [[ a =~ "a${bb}b" ]] &&
    ! [[ a =~ "$p" ]]
__IN__

test_OE -e 0 'bracket pattern with binary primary =~'
[[ b =~ [a"-"c] ]] && ! [[ - =~ [a"-"c] ]] &&
[[ 'a*c' =~ 'a*c' ]] && [[ "a<b" =~ "a<b" ]] &&
! [[ \\ =~ ["."] ]] && [[ \\ =~ [[.\\.]] ]] &&
[[ x] =~ [^"]]]" ]] && [[ a+ =~ [a"[:alnum:]]+" ]]
__IN__

test_OE -e 2 -d 'ill-formed regex with binary primary =~'
[[ foo =~ * ]]
__IN__

test_OE -e 0 'single binary primary with operator-looking operand'
[[ -eq = -eq ]] && [[ \-f = -f ]] && [[ ''= = = ]] && [[ \! = ! ]]
__IN__

test_OE -e 0 'parentheses'
[[ ( foo ) ]] && [[ ( -n -n ) ]] && [[ ( 100 -eq 100 ) ]]
__IN__

test_OE -e 0 'negating empty string primary'
[[ ! '' ]]
__IN__

test_OE -e 1 'negating non-empty string primary'
[[ ! foo ]]
__IN__

test_OE -e 0 'negating unary primary (false -> true)'
[[ ! -n '' ]]
__IN__

test_OE -e 1 'negating unary primary (true -> false)'
[[ ! -n foo ]]
__IN__

test_OE -e 0 'negating binary primary (false -> true)'
[[ ! a = b ]]
__IN__

test_OE -e 1 'negating binary primary (true -> false)'
[[ ! a = a ]]
__IN__

test_OE -e 0 'true && true'
[[ foo && bar = bar ]]
__IN__

test_OE -e 1 'true && false'
[[ foo && bar != bar ]]
__IN__

test_OE -e 1 'false && ...'
[[ foo != foo && $(echo not reached >&2) ]]
__IN__

test_OE -e 0 'true || ...'
[[ foo = foo || $(echo not reached >&2) ]]
__IN__

test_OE -e 0 'false || true'
[[ foo != foo || -n foo ]]
__IN__

test_OE -e 1 'false || false'
[[ foo != foo || '' ]]
__IN__

test_OE -e 1 '! has higher precedence than &&'
[[ ! -z foo && foo != foo ]]
__IN__

test_OE -e 0 '! has higher precedence than ||'
[[ ! -n foo || foo = foo ]]
__IN__

test_OE -e 0 '&& has higher precedence to the left of ||'
[[ -z foo && 0 -eq 0 || bar = bar ]]
__IN__

test_OE -e 0 '&& has higher precedence to the right of ||'
[[ foo = foo || 1 -eq 1 && -z bar ]]
__IN__

test_OE -e 0 'IO_NUMBER is not special between [[ and ]]'
[[ 0<1 ]]
__IN__

test_OE -e 2 -d 'expansion error (string)'
unset v
eval '[[ $(echo ok >&2) || ${v?!!!} || $(echo not reached >&2) ]]'
echo not reached
__IN__

test_OE -e 2 -d 'expansion error (unary)'
unset v
eval '[[ -n ${v?X} ]]'
echo not reached
__IN__

test_OE -e 2 -d 'expansion error (binary, left hand side)'
unset v
eval '[[ ${v?X} = v ]]'
echo not reached
__IN__

test_OE -e 2 -d 'expansion error (binary, right hand side)'
unset v
eval '[[ v = ${v?X} ]]'
echo not reached
__IN__

test_OE -e 2 -d 'operator error returns status 2'
[[ -v a[0] ]]
__IN__

test_OE -e 2 -d 'syntax error: empty [[ ]]'
[[ ]]
__IN__

test_OE -e 2 -d 'syntax error: single unquoted ]]'
[[ ]] ]]
__IN__

test_OE -e 2 -d 'syntax error: EOF after [['
[[
__IN__

test_OE -e 2 -d 'syntax error: newline in [[ ]]'
[[ foo
__IN__

test_OE -e 0 'newlines after operators and non-word primaries'
[[
a &&
b ]] && [[ -n a
]] && [[ ( a = a
) ]]
__IN__

test_oE -e 0 'here-document body after newline in [[ ... ]]'
cat <<E && [[ a &&
body
E
b ]]
__IN__
body
__OUT__

test_oE -e 0 'here-document body after newline right after [['
cat <<E; [[
body
E
a ]]
__IN__
body
__OUT__

test_OE -e 2 -d 'syntax error: newline between ! and ]]'
[[ !
]]
__IN__

test_OE -e 2 -d 'syntax error: angle bracket as unary operand'
[[ -n < ]]
__IN__

test_OE -e 2 -d 'syntax error: angle bracket as unary operand before &&'
[[ -f > && a ]]
__IN__

test_OE -e 0 'expanded backslash preserved in regex'
p='a\.b'
[[ a.b =~ $p ]] && ! [[ axb =~ $p ]]
__IN__

test_OE -e 0 'expanded backslash quotes already-quoted next char in regex'
bs='\'
[[ . =~ $bs"." ]] &&
! [[ x =~ $bs"." ]] &&
! [[ '\.' =~ ^$bs"."$ ]] &&
[[ bfoo =~ ^$bs'bfoo'$ ]] &&
! [[ '\bfoo' =~ ^$bs'bfoo'$ ]] &&
! [[ 'a foo' =~ $bs'bfoo' ]] &&
[[ '\' =~ ^$bs'\'$ ]]
__IN__

test_OE -e 0 'unary operator always takes next word as operand before ||'
[[ -n =~ || a ]] && [[ -n =~ ||a ]]
__IN__

test_OE -e 2 -d 'syntax error: unary operator followed by binary operator and word'
[[ -f = -f ]]
__IN__

test_OE -e 2 -d 'syntax error: -n =~ a is parsed as unary -n =~ followed by a'
[[ -n =~ a ]]
__IN__

test_OE -e 2 -d 'syntax error: -n -eq 1 is parsed as unary -n -eq followed by 1'
[[ -n -eq 1 ]]
__IN__

test_OE -e 2 -d 'syntax error: -n < a is parsed as unary -n < followed by a'
[[ -n < a ]]
__IN__

test_OE -e 2 -d 'syntax error: missing operand for unary primary'
[[ -f ]]
__IN__

test_OE -e 2 -d 'syntax error: missing right-hand-side operand for binary primary'
[[ foo = ]]
__IN__

test_OE -e 2 -d 'syntax error: redundant word'
[[ foo bar ]]
__IN__

test_OE -e 2 -d 'syntax error: -a is not binary primary'
[[ foo -a bar ]]
__IN__

test_OE -e 2 -d 'syntax error: -o is not binary primary'
[[ foo -o bar ]]
__IN__

test_OE -e 2 -d 'syntax error: invalid operator'
[[ ; ]]
__IN__

test_OE -e 2 -d 'syntax error: EOF after ( in [[ ]]'
[[ (
__IN__

test_OE -e 2 -d 'syntax error: newline after string primary in ( in [[ ]]'
[[ ( foo
__IN__

test_OE -e 2 -d 'syntax error: missing ) before ]]'
[[ ( foo ]]
__IN__

test_OE -e 2 -d 'syntax error: empty ( ) in [[ ]]'
[[ ( ) ]]
__IN__

test_OE -e 2 -d 'syntax error: [[ is not supported in portable mode' -o portable
[[ foo ]]
__IN__

test_O -d -e 2 'the ]] reserved word cannot be a command name'
]]
__IN__
