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
