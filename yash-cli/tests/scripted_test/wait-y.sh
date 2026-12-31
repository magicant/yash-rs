# wait-y.sh: yash-specific test of the wait built-in

test_O -d -e 2 'lone % rejected under the portable option' -o portable
wait %
__IN__

test_O -d -e 1 'ambiguous job ID reported as a runtime failure' -m
trap 'kill -s KILL %1 %2' EXIT
sleep 10 & sleep 11 &
wait %sleep
__IN__

test_oE -e 0 'help option prints help'
wait --help
__IN__
wait: wait for jobs to finish

Usage:
  wait [JOB_ID_OR_PROCESS_ID...]

Options:
      --help  print this help

See <https://magicant.github.io/yash-rs/builtins/wait.html> for details.
__OUT__

test_O -d -e 2 'help option with another operand'
wait --help %1
__IN__

mkfifo err_fifo started_fifo run_gate done_gate
cat >empty_ps1rc <<'RC'
PS1=''
PS2=''
RC

test_oE -e 0 'interrupted wait preserves finished job (running first)'
{
    IFS= read -r shell_pid <started_fifo
    : >done_gate
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    kill -s USR1 "$shell_pid"
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc 2>err_fifo <<'END'
trap 'echo trapped >&2' USR1
{ cat run_gate & } 2>/dev/null
{ { cat done_gate; exit 3; } & p_done=$!; } 2>/dev/null
printf '%s\n' "$$" >started_fifo
wait
echo "wait_interrupted=$(( $? > 128 ))" >&2
wait "$p_done"
echo "done:$?" >&2
: >run_gate
wait
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[2] - Done(3)              { cat done_gate; exit 3; }
trapped
wait_interrupted=1
done:3
[1] + Done                 cat run_gate
__OUT__

test_oE -e 0 'interrupted wait preserves finished job (finished first)'
{
    IFS= read -r shell_pid <started_fifo
    : >done_gate
    IFS= read -r line
    printf 'notified:%s\n' "$line"
    kill -s USR1 "$shell_pid"
    cat
} <err_fifo &
watcher=$!
"$TESTEE" -imb --rcfile=empty_ps1rc 2>err_fifo <<'END'
trap 'echo trapped >&2' USR1
{ { cat done_gate; exit 3; } & p_done=$!; } 2>/dev/null
{ cat run_gate & } 2>/dev/null
printf '%s\n' "$$" >started_fifo
wait
echo "wait_interrupted=$(( $? > 128 ))" >&2
wait "$p_done"
echo "done:$?" >&2
: >run_gate
wait
END
status=$?
wait "$watcher"
exit "$status"
__IN__
notified:[1] + Done(3)              { cat done_gate; exit 3; }
trapped
wait_interrupted=1
done:3
[2] + Done                 cat run_gate
__OUT__
