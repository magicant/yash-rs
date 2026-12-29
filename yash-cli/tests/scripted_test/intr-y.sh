# intr-y.sh: yash-specific test suite for interrupt handling

test_o -e 0 'interrupting the shell in interactive mode' -im --norcfile
kill -INT $$; echo 'This should not be printed.'
kill -l $?
__IN__
INT
__OUT__

test_o -e 0 'interrupting an external utility in interactive mode' -im --norcfile
sh -c 'kill -INT $$'; echo 'This should not be printed.'
kill -l $?
__IN__
INT
__OUT__

test_o -e 0 'interrupting a subshell in interactive mode' -im --norcfile
(kill -INT 0); echo 'This should not be printed.'
kill -l $?
__IN__
INT
__OUT__

test_o -e 0 'interrupting a multi-command pipeline in interactive mode' -im --norcfile
sleep 1 | kill -INT 0; echo 'This should not be printed.'
kill -l $?
__IN__
INT
__OUT__

test_o -e 0 'interrupting a redirection in interactive mode' -im --norcfile
> foo$(kill -INT 0); echo 'This should not be printed.'
kill -l $?
test -e foo || echo 'The file was not created.'
__IN__
INT
The file was not created.
__OUT__

test_o -e 0 'interrupting a command substitution in interactive mode' -im --norcfile
echo $(sh -c 'kill -INT $$'); echo 'This should not be printed.'
kill -l $?
__IN__
INT
__OUT__

test_o -e 0 'interrupting a built-in in interactive mode' -im --norcfile
kill -INT $$
kill -l $?
__IN__
INT
__OUT__

test_o -e 0 'interrupting the fg built-in in interactive mode' -im --norcfile
sh -c 'kill -STOP $$; kill -INT $$; echo "This should not be printed."'
fg %1 >/dev/null
kill -l $?
__IN__
INT
__OUT__

test_o -e 0 'interrupting the eval built-in in interactive mode' -im --norcfile
eval 'kill -INT $$; echo "This should not be printed."'
kill -l $?
__IN__
INT
__OUT__

test_o -e 0 'interrupting the source built-in in interactive mode' -im --norcfile
cat > source.sh <<'EOF'
kill -INT $$
echo 'This should not be printed.'
EOF
source ./source.sh
kill -l $?
__IN__
INT
__OUT__

# There is no test for interrupting the wait built-in because there is no
# reliable way to send SIGINT to the shell after the wait built-in has started
# waiting but before it finishes. The unit test in yash-builtin covers this.

(
mkfifo intr_in intr_err
cat >intrrc <<'EOF'
echo $$ >intr_pid
PS1='P1
'
PS2='P2
'
EOF

test_O -e 42 'interrupting multi-line input discards the command and preserves exit status'
(
    exec 3<>intr_err
    IFS= read -r _ <&3
    printf '%s\n' '(exit 42)'
    IFS= read -r _ <&3
    printf '%s\n' 'if true; then'
    IFS= read -r _ <&3
    printf '%s\n' 'echo first-$((1+1))'
    IFS= read -r _ <&3
    kill -s INT "$(cat intr_pid)"
    # Read the newline printed on SIGINT, then the reprinted P1 prompt.
    IFS= read -r _ <&3
    IFS= read -r _ <&3
    printf '%s\n' 'exit'
) >intr_in &
feeder=$!
"$TESTEE" -im --rcfile=intrrc <intr_in 2>intr_err
status=$?
kill "$feeder" 2>/dev/null
wait "$feeder"
exit "$status"
__IN__
)

(
mkfifo trap_in trap_err
cat >traprc <<'EOF'
echo $$ >trap_pid
PS1='P1
'
PS2='P2
'
EOF

test_o -e 0 'SIGINT with trap does not discard multi-line input and runs trap before execution'
(
    exec 3<>trap_err
    IFS= read -r _ <&3
    printf '%s\n' "trap 'echo trapped' INT"
    IFS= read -r _ <&3
    printf '%s\n' 'if true; then'
    IFS= read -r _ <&3
    printf '%s\n' 'echo first-$((1+1))'
    IFS= read -r _ <&3
    kill -s INT "$(cat trap_pid)"
    printf '%s\n' 'fi'
    IFS= read -r _ <&3
    printf '%s\n' 'exit'
) >trap_in &
feeder=$!
"$TESTEE" -im --rcfile=traprc <trap_in 2>trap_err
status=$?
kill "$feeder" 2>/dev/null
wait "$feeder"
exit "$status"
__IN__
trapped
first-2
__OUT__
)

test_o -e 0 'PS1 command substitution exiting with SIGINT status does not interrupt input' -im --norcfile
PS1='$(exit 386)$ '
echo alive
__IN__
alive
__OUT__

test_o -e 0 'interrupting a command substitution in PS2 discards the command' -im --norcfile
PS2='$(exec >&-; kill -INT $$; exec sh -c "kill -INT \$\$")'
if true; then
echo 'This should not be printed.'; fi
echo done
__IN__
done
__OUT__
