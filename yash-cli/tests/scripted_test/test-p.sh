# test-p.sh: test of the test built-in for any POSIX-compliant shell

posix="true"

>empty
echo foo >nonempty
mkdir dir
ln -s nonempty symlink
ln -s nonexistent dangling
mkfifo fifo
>executable
chmod a+x executable
>old
touch -t 200001010000 old
>new
ln nonempty hardlink

test_OE -e 1 'no arguments is false'
test
__IN__

test_OE -e 1 'empty string is false'
test ''
__IN__

test_OE -e 0 'non-empty string is true'
test x
__IN__

test_OE -e 0 'single operator-like argument is a string'
test -n
__IN__

test_OE -e 0 'single ! is a string'
test !
__IN__

test_OE -e 0 '! negates empty string'
test ! ''
__IN__

test_OE -e 1 '! negates non-empty string'
test ! x
__IN__

test_OE -e 1 'operator -n with empty string'
test -n ''
__IN__

test_OE -e 0 'operator -n with non-empty string'
test -n x
__IN__

test_OE -e 0 'operator -z with empty string'
test -z ''
__IN__

test_OE -e 1 'operator -z with non-empty string'
test -z x
__IN__

test_OE -e 0 'operator -e with existing file'
test -e empty
__IN__

test_OE -e 1 'operator -e with missing file'
test -e nonexistent
__IN__

test_OE -e 1 'operator -e with dangling symbolic link'
test -e dangling
__IN__

test_OE -e 0 'operator -f with regular file'
test -f empty
__IN__

test_OE -e 1 'operator -f with directory'
test -f dir
__IN__

test_OE -e 0 'operator -f with symbolic link to regular file'
test -f symlink
__IN__

test_OE -e 0 'operator -d with directory'
test -d dir
__IN__

test_OE -e 1 'operator -d with regular file'
test -d empty
__IN__

test_OE -e 0 'operator -h with symbolic link'
test -h symlink
__IN__

test_OE -e 0 'operator -h with dangling symbolic link'
test -h dangling
__IN__

test_OE -e 1 'operator -h with regular file'
test -h empty
__IN__

test_OE -e 0 'operator -L with symbolic link'
test -L symlink
__IN__

test_OE -e 1 'operator -L with regular file'
test -L nonempty
__IN__

test_OE -e 0 'operator -p with FIFO'
test -p fifo
__IN__

test_OE -e 1 'operator -p with regular file'
test -p empty
__IN__

test_OE -e 1 'operator -S with regular file'
test -S empty
__IN__

test_OE -e 1 'operator -b with regular file'
test -b empty
__IN__

test_OE -e 1 'operator -c with regular file'
test -c empty
__IN__

test_OE -e 1 'operator -s with empty file'
test -s empty
__IN__

test_OE -e 0 'operator -s with non-empty file'
test -s nonempty
__IN__

test_OE -e 1 'operator -s with missing file'
test -s nonexistent
__IN__

test_OE -e 0 'operator -r with readable file'
test -r nonempty
__IN__

test_OE -e 1 'operator -r with missing file'
test -r nonexistent
__IN__

test_OE -e 0 'operator -w with writable file'
test -w nonempty
__IN__

test_OE -e 0 'operator -x with executable file'
test -x executable
__IN__

test_OE -e 0 'operator -x with directory'
test -x dir
__IN__

test_OE -e 1 'operator -x with missing file'
test -x nonexistent
__IN__

test_OE -e 1 'operator -u with file without set-user-ID bit'
test -u empty
__IN__

test_OE -e 1 'operator -g with file without set-group-ID bit'
test -g empty
__IN__

test_OE -e 1 'operator -t with non-terminal'
test -t 0 </dev/null
__IN__

test_OE -e 0 'operator -nt with newer file'
test new -nt old
__IN__

test_OE -e 1 'operator -nt with older file'
test old -nt new
__IN__

test_OE -e 0 'operator -nt with missing right file'
test old -nt nonexistent
__IN__

test_OE -e 1 'operator -nt with missing left file'
test nonexistent -nt old
__IN__

test_OE -e 0 'operator -ot with older file'
test old -ot new
__IN__

test_OE -e 1 'operator -ot with newer file'
test new -ot old
__IN__

test_OE -e 0 'operator -ot with missing left file'
test nonexistent -ot old
__IN__

test_OE -e 1 'operator -ot with missing right file'
test old -ot nonexistent
__IN__

test_OE -e 0 'operator -ef with hard link'
test nonempty -ef hardlink
__IN__

test_OE -e 0 'operator -ef with symbolic link'
test nonempty -ef symlink
__IN__

test_OE -e 1 'operator -ef with different files'
test nonempty -ef empty
__IN__

test_OE -e 1 'operator -ef with missing files'
test nonexistent -ef nonexistent
__IN__

test_OE -e 0 'operator = with equal strings'
test abc = abc
__IN__

test_OE -e 1 'operator = with different strings'
test abc = abd
__IN__

test_OE -e 1 'operator != with equal strings'
test abc != abc
__IN__

test_OE -e 0 'operator != with different strings'
test abc != abd
__IN__

test_OE -e 0 'operator < with smaller string'
test a '<' b
__IN__

test_OE -e 1 'operator < with greater string'
test b '<' a
__IN__

test_OE -e 0 'operator > with greater string'
test b '>' a
__IN__

test_OE -e 1 'operator > with equal strings'
test a '>' a
__IN__

test_OE -e 0 'operator -eq with equal integers'
test 1 -eq 1
__IN__

test_OE -e 1 'operator -eq with different integers'
test 1 -eq 2
__IN__

test_OE -e 0 'operator -eq with leading zero'
test 010 -eq 10
__IN__

test_OE -e 0 'operator -eq with plus sign'
test +1 -eq 1
__IN__

test_OE -e 0 'operator -ne with different integers'
test 1 -ne 2
__IN__

test_OE -e 1 'operator -ne with equal integers'
test 1 -ne 1
__IN__

test_OE -e 0 'operator -lt with smaller integer'
test -1 -lt 0
__IN__

test_OE -e 1 'operator -lt with equal integers'
test 0 -lt 0
__IN__

test_OE -e 0 'operator -le with equal integers'
test 0 -le 0
__IN__

test_OE -e 1 'operator -le with greater integer'
test 1 -le 0
__IN__

test_OE -e 0 'operator -gt with greater integer'
test 10 -gt 9
__IN__

test_OE -e 1 'operator -gt with equal integers'
test 9 -gt 9
__IN__

test_OE -e 0 'operator -ge with equal integers'
test 9 -ge 9
__IN__

test_OE -e 1 'operator -ge with smaller integer'
test 8 -ge 9
__IN__

test_OE -e 0 'binary operator takes precedence over ! in three arguments'
test ! = !
__IN__

test_OE -e 0 'binary operator takes precedence over unary in three arguments'
test -n = -n
__IN__

test_OE -e 0 '! with two arguments'
test ! -n ''
__IN__

test_OE -e 1 '! with three arguments'
test ! a = a
__IN__

test_OE -e 0 '! with ! and two arguments'
test ! ! -z ''
__IN__

test_OE -e 0 '[ with true expression'
[ a = a ]
__IN__

test_OE -e 1 '[ with false expression'
[ a = b ]
__IN__

test_OE -e 1 '[ with empty expression'
[ ]
__IN__

test_OE -e 0 '[ with single argument'
[ x ]
__IN__
