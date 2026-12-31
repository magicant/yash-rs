# job-y.sh: yash-specific test of job control

# This test case first creates a background job that immediately exits, then
# waits for the job to finish, sending a null signal to the job to poll if the
# job is still running. A subshell starts another job and waits for it to finish
# to make sure the main shell process receives the SIGCHLD signal and examines
# the latest job status. The test case checks if the job is reported as done
# before the prompt for the next line is displayed. The rcfile sets PS1 so that
# the prompt does not depend on whether the user is root.
echo "PS1='\$ '" >ps1rc

test_e 'interactive shell reports job status before prompt' -im --rcfile=ps1rc
echo >&2; { sleep 0& } 2>/dev/null; while kill -0 $! 2>/dev/null; do :; done; (sleep 0& wait)
echo done >&2; exit
__IN__
$ 
[1] + Done                 sleep 0
$ done
__ERR__

(
mkfifo notify_in notify_prompt notify_exit
echo 'PS1='\''$(echo prompt >notify_prompt)!!$ '\''' >notifyrc

test_Oe -e 0 'interactive shell reports job completion immediately while waiting for input (-b)'
(
    # Keep the FIFO open for reading and writing. If it were reopened for each
    # read, it could be opened before the previous writer closes it, in which
    # case the read would return an EOF without waiting for the next prompt.
    exec 3<>notify_prompt
    IFS= read -r _ <&3
    printf '%s\n' '{ cat notify_exit & } 2>/dev/null'
    IFS= read -r _ <&3
    : >notify_exit
    IFS= read -r _ <&3
    printf '%s\n' 'echo >&2; exit'
) >notify_in &
feeder=$!
"$TESTEE" -imb --rcfile=notifyrc <notify_in
status=$?
kill "$feeder" 2>/dev/null
wait "$feeder"
exit "$status"
__IN__
!$ !$ 
[1] + Done                 cat notify_exit
!$ 
__ERR__
)

printf "PS1='' PS2=''\n" >empty_ps1rc
mkfifo bg_gate fg_gate err_fifo

test_oE -e 0 'interactive shell reports job completion while waiting for foreground command (-b)'
{
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    : >fg_gate
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc 2>err_fifo <<'END'
{ cat bg_gate & } 2>/dev/null
sh -c ': >bg_gate; cat fg_gate; echo after_fg'
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[1] + Done                 cat bg_gate
after_fg
__OUT__

test_oE -e 0 'interactive shell reports job completion while waiting for foreground subshell (-b)'
{
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    : >fg_gate
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc 2>err_fifo <<'END'
{ cat bg_gate & } 2>/dev/null
(: >bg_gate; cat fg_gate; echo after_subshell)
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[1] + Done                 cat bg_gate
after_subshell
__OUT__

test_oE -e 0 'interactive shell reports job completion while waiting for command substitution (-b)'
{
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    : >fg_gate
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc 2>err_fifo <<'END'
{ cat bg_gate & } 2>/dev/null
out=$(: >bg_gate; cat fg_gate; echo subst_done)
printf '%s\n' "$out"
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[1] + Done                 cat bg_gate
subst_done
__OUT__

test_oE -e 0 'job completion notification follows redirected stderr (-b)'
{
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    : >fg_gate
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc <<'END'
{ cat bg_gate & } 2>/dev/null
{ sh -c ': >bg_gate; cat fg_gate'; } 2>err_fifo
echo after_redir
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[1] + Done                 cat bg_gate
after_redir
__OUT__

mkfifo read_in wait_started fg_started job1_gate job2_gate

test_oE -e 0 'interactive shell reports job completion while read built-in waits (-b)'
{
    exec 4>read_in
    : >bg_gate
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    echo hello >&4
    exec 4>&-
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc 2>err_fifo <<'END'
{ cat bg_gate & } 2>/dev/null
IFS= read -r v <read_in
printf 'read:%s\n' "$v"
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[1] + Done                 cat bg_gate
read:hello
__OUT__

test_oE -e 0 'interactive shell reports other job completion while wait built-in waits (-b)'
{
    cat wait_started >/dev/null
    : >job2_gate
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    : >job1_gate
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc 2>err_fifo <<'END'
{ cat job1_gate & } 2>/dev/null
{ cat job2_gate & } 2>/dev/null
: >wait_started
wait %1
echo after_wait >&2
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[2] - Done                 cat job2_gate
[1] + Done                 cat job1_gate
after_wait
__OUT__

test_oE -e 0 'interactive shell reports other job completion while fg built-in waits (-b)'
{
    cat fg_started >/dev/null
    : >job2_gate
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    : >job1_gate
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc 2>err_fifo <<'END'
{ cat job1_gate & } 2>/dev/null
{ cat job2_gate & } 2>/dev/null
: >fg_started
fg %1 >/dev/null
echo after_fg_builtin
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[2] - Done                 cat job2_gate
after_fg_builtin
__OUT__

test_oe -e 0 'job completion is not reported immediately when monitor is off (-ib +m)' -ib +m --rcfile=empty_ps1rc
{ sleep 0 & } 2>/dev/null
while kill -0 $! 2>/dev/null; do :; done
(sleep 0 & wait)
echo after_fg
__IN__
after_fg
__OUT__
__ERR__

test_oe -e 0 'job completion is not reported immediately in subshell (-imb)' -imb --rcfile=empty_ps1rc
(
    { sleep 0 & } 2>/dev/null
    while kill -0 $! 2>/dev/null; do :; done
    (sleep 0 & wait)
    echo after_sub
)
__IN__
after_sub
__OUT__
__ERR__

mkfifo sync

# According to POSIX, a shell may, but is not required to, forget the job
# when the -b option is on. Yash forgets it.
test_x -e 17 'job result is not lost when reported automatically (-b)' -bim
exec >sync && exit 17 &
pid=$!
cat sync
:
:
:
wait $pid
__IN__

macos_kill_workaround

# This is a POSIX requirement, but this test case depends on the shell's
# behavior that runs subshells in child processes.
test_o -e 0 'discard remaining commands when a command suspends' -im
(kill -STOP 0; kill -STOP 0; echo resumed); \
    echo not printed 1; echo not printed 2&
fg >/dev/null; echo not printed 3; echo not printed 4&
fg >/dev/null
__IN__
resumed
__OUT__
