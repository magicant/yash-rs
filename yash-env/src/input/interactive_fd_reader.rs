// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2026 WATANABE Yuki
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

//! Defines the [`InteractiveFdReader`] input function.

use super::fd_reader_2::decode_line;
use super::{Context, Input, Result};
use crate::io::Fd;
use crate::prompt::GetPrompt;
use crate::system::concurrency::{Select, WaitForSignals, WriteAll};
use crate::system::{Read, Signals, Wait};
use crate::trap::SignalSystem;
use crate::{Env, ReadEvent};
use std::cell::RefCell;
use std::io::ErrorKind;
use std::slice::from_mut;

/// [Input function](Input) that reads from a file descriptor and immediately
/// reports job status changes while waiting for input
///
/// This is the counterpart of [`FdReader2`](super::FdReader2) for the main
/// input of an interactive shell. When [`Env::notifies_job_status`] is true and
/// a job's status changes while this object is waiting for input, it prints a
/// newline followed by the status report to standard error, and re-prints the
/// prompt if a [`GetPrompt`] hook is registered in [`Env::any`].
///
/// If `SIGINT` is caught while waiting for input in an interactive shell and
/// the `SIGINT` trap action is [`Action::Default`](crate::trap::Action::Default),
/// this reader prints a newline to standard error and returns an error of kind
/// [`ErrorKind::Interrupted`], discarding any bytes read so far for the current
/// line.
// This is not a decorator for another `Input` because it needs `&mut Env` to
// respond to signals before a line is complete. By reading by itself, it can
// keep the partial line while no read operation is in progress.
#[derive(Debug)]
#[must_use = "InteractiveFdReader does nothing unless used by a parser"]
pub struct InteractiveFdReader<'a, 'b, S> {
    fd: Fd,
    env: &'a RefCell<&'b mut Env<S>>,
}

impl<'a, 'b, S> InteractiveFdReader<'a, 'b, S> {
    /// Creates a new `InteractiveFdReader` that reads from the given file
    /// descriptor.
    pub fn new(fd: Fd, env: &'a RefCell<&'b mut Env<S>>) -> Self {
        Self { fd, env }
    }
}

// Not derived automatically because S may not implement Clone.
impl<S> Clone for InteractiveFdReader<'_, '_, S> {
    fn clone(&self) -> Self {
        Self {
            fd: self.fd,
            env: self.env,
        }
    }
}

impl<S> Input for InteractiveFdReader<'_, '_, S>
where
    S: Read + Select + Signals + SignalSystem + Wait + WaitForSignals + WriteAll + 'static,
{
    #[allow(
        clippy::await_holding_refcell_ref,
        reason = "other decorators, the parser, or the executor do not run concurrently with this method"
    )]
    async fn next_line(&mut self, context: &Context) -> Result {
        let env = &mut **self.env.borrow_mut();

        // Check for a default-action SIGINT that arrived before reading
        // started (either pending in the system or consumed during prompt
        // expansion) before reading any ready input.
        check_default_sigint(env).await?;

        let notifies = env.notifies_job_status();
        if notifies {
            // Enable SIGCHLD before checking statuses so that no change is
            // missed between the check and the wait.
            env.traps
                .enable_internal_disposition_for_sigchld(&env.system)
                .await
                .ok();
            notify(env, context).await?;
        }

        let mut bytes = Vec::new();
        loop {
            let mut byte = 0;
            match env
                .read_or_wait_for_signals(self.fd, from_mut(&mut byte))
                .await
            {
                ReadEvent::Signals(signals) => {
                    if signals.contains(&S::SIGINT)
                        && env.is_interactive()
                        && env.sigint_has_default_action()
                    {
                        env.traps.take_signal_if_caught(S::SIGINT);
                        env.system.print_error("\n").await;
                        return Err(ErrorKind::Interrupted.into());
                    }
                    if notifies && signals.contains(&S::SIGCHLD) {
                        notify(env, context).await?;
                    }
                }

                // End of input
                ReadEvent::Read(Ok(0)) => break,

                ReadEvent::Read(Ok(_)) => {
                    bytes.push(byte);
                    if byte == b'\n' {
                        break;
                    }
                }

                ReadEvent::Read(Err(errno)) => return Err(errno.into()),
            }
        }
        Ok(decode_line(bytes))
    }
}

/// Checks for a pending default-action `SIGINT`, polling the system first.
///
/// If a default-action `SIGINT` is pending in an interactive shell, clears its
/// pending flag, prints a newline to standard error, and returns
/// `Err(ErrorKind::Interrupted)`.
async fn check_default_sigint<S>(env: &mut Env<S>) -> std::io::Result<()>
where
    S: Select + Signals + WaitForSignals + WriteAll,
{
    env.poll_signals();
    if env.is_interactive()
        && env.sigint_has_default_action()
        && env.traps.take_signal_if_caught(S::SIGINT).is_some()
    {
        env.system.print_error("\n").await;
        return Err(ErrorKind::Interrupted.into());
    }
    Ok(())
}

/// Reports job status changes and shows the prompt again if there are any.
///
/// Returns `Err(ErrorKind::Interrupted)` if a default-action `SIGINT` is caught
/// while re-printing the prompt (for example, during a command substitution in
/// `PS1`).
async fn notify<S>(env: &mut Env<S>, context: &Context) -> std::io::Result<()>
where
    S: Select + Signals + Wait + WaitForSignals + WriteAll + 'static,
{
    loop {
        env.update_all_subshell_statuses();
        if !env.jobs.iter().any(|(_, job)| job.state_changed) {
            break;
        }
        env.system.print_error("\n").await;
        if !env.report_job_status_changes().await {
            break;
        }
        if !reprint_prompt(env, context).await {
            break;
        }
        check_default_sigint(env).await?;
    }
    Ok(())
}

async fn reprint_prompt<S: WriteAll + 'static>(env: &mut Env<S>, context: &Context) -> bool {
    if let Some(&GetPrompt(get_prompt)) = env.any.get::<GetPrompt<S>>() {
        let prompt = get_prompt(env, context).await;
        env.system.print_error(&prompt).await;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::{Job, Pid, ProcessState};
    use crate::option::{Interactive, Monitor, Notify, On};
    use crate::source::Location;
    use crate::stack::Frame;
    use crate::system::r#virtual::{Process, SIGCHLD, SIGINT, SystemState, VirtualSystem};
    use crate::system::{Concurrent, Pipe as _};
    use crate::test_helper::assert_stderr;
    use crate::trap::Action;
    use futures_util::FutureExt as _;
    use std::pin::pin;
    use std::rc::Rc;
    use std::task::{Context as TaskContext, Poll, Waker};

    type TestSystem = Rc<Concurrent<VirtualSystem>>;

    /// Creates an environment that has a running job `sleep 1` with PID 42.
    fn env_with_running_job_42() -> (Env<TestSystem>, Rc<RefCell<SystemState>>) {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.any.insert(Box::new(GetPrompt::<TestSystem>(|_, _| {
            Box::pin(async { "$ ".to_owned() })
        })));
        let mut job = Job::new(Pid(42));
        job.state_changed = false;
        job.name = "sleep 1".to_string();
        env.jobs.insert(job);
        (env, state)
    }

    /// Makes the job with PID 42 exit and delivers SIGCHLD to the shell.
    fn finish_job_42(state: &RefCell<SystemState>, system: &TestSystem, shell_pid: Pid) {
        let mut child = Process::with_parent_and_group(shell_pid, Pid(42));
        let _ = child.set_state(ProcessState::exited(0));
        let mut state = state.borrow_mut();
        state.processes.insert(Pid(42), child);
        let _ = state
            .processes
            .get_mut(&shell_pid)
            .unwrap()
            .raise_signal(SIGCHLD);
        drop(state);
        system.peek();
    }

    fn write(system: &TestSystem, fd: Fd, bytes: &[u8]) {
        system.write_all(fd, bytes).now_or_never().unwrap().unwrap();
        system.peek();
    }

    #[test]
    fn reads_one_line_at_a_time() {
        let mut env = Env::new_virtual();
        let system = Rc::clone(&env.system);
        let (reader_fd, writer_fd) = system.pipe().unwrap();
        write(&system, writer_fd, b"echo 1\necho 2\n");
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();

        let line = reader.next_line(&context).now_or_never().unwrap();
        assert_eq!(line.unwrap(), "echo 1\n");
        let line = reader.next_line(&context).now_or_never().unwrap();
        assert_eq!(line.unwrap(), "echo 2\n");
    }

    #[test]
    fn job_completion_is_reported_with_partial_line_kept() {
        let (mut env, state) = env_with_running_job_42();
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, writer_fd) = system.pipe().unwrap();
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();
        let mut cx = TaskContext::from_waker(Waker::noop());
        let mut future = pin!(reader.next_line(&context));

        write(&system, writer_fd, b"echo");
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| assert_eq!(stderr, ""));

        finish_job_42(&state, &system, shell_pid);
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "\n[1] + Done                 sleep 1\n$ ");
        });

        write(&system, writer_fd, b" ok\n");
        let Poll::Ready(line) = future.poll(&mut cx) else {
            panic!("the line should be complete");
        };
        assert_eq!(line.unwrap(), "echo ok\n");
    }

    #[test]
    fn job_completion_is_reported_without_get_prompt_registered() {
        let (mut env, state) = env_with_running_job_42();
        env.any.remove::<GetPrompt<TestSystem>>();
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, _writer_fd) = system.pipe().unwrap();
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();
        let mut cx = TaskContext::from_waker(Waker::noop());
        let mut future = pin!(reader.next_line(&context));

        assert!(future.as_mut().poll(&mut cx).is_pending());
        finish_job_42(&state, &system, shell_pid);
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "\n[1] + Done                 sleep 1\n");
        });
    }

    #[test]
    fn job_completion_is_not_reported_with_notify_option_off() {
        let (mut env, state) = env_with_running_job_42();
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        // Make sure SIGCHLD interrupts the wait even though `notify` is off.
        env.traps
            .enable_internal_disposition_for_sigchld(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, _writer_fd) = system.pipe().unwrap();
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();
        let mut cx = TaskContext::from_waker(Waker::noop());
        let mut future = pin!(reader.next_line(&context));

        assert!(future.as_mut().poll(&mut cx).is_pending());
        finish_job_42(&state, &system, shell_pid);
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| assert_eq!(stderr, ""));
    }

    #[test]
    fn job_completion_is_not_reported_with_monitor_option_off() {
        let (mut env, state) = env_with_running_job_42();
        env.options.set(Interactive, On);
        env.options.set(Notify, On);
        env.traps
            .enable_internal_disposition_for_sigchld(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, _writer_fd) = system.pipe().unwrap();
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();
        let mut cx = TaskContext::from_waker(Waker::noop());
        let mut future = pin!(reader.next_line(&context));

        assert!(future.as_mut().poll(&mut cx).is_pending());
        finish_job_42(&state, &system, shell_pid);
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| assert_eq!(stderr, ""));
    }

    #[test]
    fn job_completion_is_not_reported_with_interactive_option_off() {
        let (mut env, state) = env_with_running_job_42();
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        env.traps
            .enable_internal_disposition_for_sigchld(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, _writer_fd) = system.pipe().unwrap();
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();
        let mut cx = TaskContext::from_waker(Waker::noop());
        let mut future = pin!(reader.next_line(&context));

        assert!(future.as_mut().poll(&mut cx).is_pending());
        finish_job_42(&state, &system, shell_pid);
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| assert_eq!(stderr, ""));
    }

    #[test]
    fn job_exiting_during_prompt_expansion_is_also_reported() {
        let (mut env, state) = env_with_running_job_42();
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        let mut second_job = Job::new(Pid(43));
        second_job.state_changed = false;
        second_job.name = "sleep 2".to_string();
        env.jobs.insert(second_job);

        // Simulate a prompt command substitution during which the second job
        // exits and its SIGCHLD is consumed before returning.
        env.any.insert(Box::new(Rc::clone(&state)));
        env.any.insert(Box::new(GetPrompt::<TestSystem>(|env, _| {
            Box::pin(async move {
                let mut child = Process::with_parent_and_group(env.main_pid, Pid(43));
                let _ = child.set_state(ProcessState::exited(0));
                let state = env.any.get::<Rc<RefCell<SystemState>>>().unwrap();
                state.borrow_mut().processes.entry(Pid(43)).or_insert(child);
                "$ ".to_owned()
            })
        })));

        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, _writer_fd) = system.pipe().unwrap();
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();
        let mut cx = TaskContext::from_waker(Waker::noop());
        let mut future = pin!(reader.next_line(&context));

        assert!(future.as_mut().poll(&mut cx).is_pending());
        finish_job_42(&state, &system, shell_pid);
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| {
            assert_eq!(
                stderr,
                "\n[1] + Done                 sleep 1\n$ \
                 \n[2] - Done                 sleep 2\n$ "
            );
        });
    }

    #[test]
    fn sigint_with_default_action_interrupts_reading() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(Interactive, On);
        env.traps
            .enable_internal_dispositions_for_terminators(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, writer_fd) = system.pipe().unwrap();
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();
        let mut cx = TaskContext::from_waker(Waker::noop());
        let mut future = pin!(reader.next_line(&context));

        write(&system, writer_fd, b"echo");
        assert!(future.as_mut().poll(&mut cx).is_pending());

        let _ = state
            .borrow_mut()
            .processes
            .get_mut(&shell_pid)
            .unwrap()
            .raise_signal(SIGINT);
        system.peek();

        let Poll::Ready(Err(error)) = future.poll(&mut cx) else {
            panic!("expected Interrupted error");
        };
        assert_eq!(error.kind(), ErrorKind::Interrupted);
        assert_stderr(&state, |stderr| assert_eq!(stderr, "\n"));
    }

    #[test]
    fn sigint_with_trap_action_does_not_interrupt_reading() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(Interactive, On);
        env.traps
            .set_action(
                &env.system,
                SIGINT,
                Action::Command("echo trapped".into()),
                Location::dummy(""),
                false,
            )
            .now_or_never()
            .unwrap()
            .unwrap();
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, writer_fd) = system.pipe().unwrap();

        {
            let ref_env = RefCell::new(&mut env);
            let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
            let context = Context::default();
            let mut cx = TaskContext::from_waker(Waker::noop());
            let mut future = pin!(reader.next_line(&context));

            write(&system, writer_fd, b"echo");
            assert!(future.as_mut().poll(&mut cx).is_pending());

            let _ = state
                .borrow_mut()
                .processes
                .get_mut(&shell_pid)
                .unwrap()
                .raise_signal(SIGINT);
            system.peek();

            assert!(future.as_mut().poll(&mut cx).is_pending());
            assert_stderr(&state, |stderr| assert_eq!(stderr, ""));

            write(&system, writer_fd, b" ok\n");
            let Poll::Ready(line) = future.poll(&mut cx) else {
                panic!("the line should be complete");
            };
            assert_eq!(line.unwrap(), "echo ok\n");
        }
        assert!(env.traps.get_state(SIGINT).0.unwrap().pending);
    }

    #[test]
    fn sigint_consumed_during_prompt_reprint_interrupts_reading() {
        let (mut env, state) = env_with_running_job_42();
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        env.traps
            .enable_internal_dispositions_for_terminators(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        // Simulate a prompt command substitution that consumes SIGINT during
        // its nested wait, leaving SIGINT pending in env.traps.
        env.any.insert(Box::new(GetPrompt::<TestSystem>(|env, _| {
            Box::pin(async move {
                env.traps.catch_signal(SIGINT);
                "$ ".to_owned()
            })
        })));

        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, writer_fd) = system.pipe().unwrap();

        {
            let ref_env = RefCell::new(&mut env);
            let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
            let context = Context::default();
            let mut cx = TaskContext::from_waker(Waker::noop());
            let mut future = pin!(reader.next_line(&context));

            write(&system, writer_fd, b"echo");
            assert!(future.as_mut().poll(&mut cx).is_pending());

            finish_job_42(&state, &system, shell_pid);
            let Poll::Ready(Err(error)) = future.poll(&mut cx) else {
                panic!("expected Interrupted error");
            };
            assert_eq!(error.kind(), ErrorKind::Interrupted);
            assert_stderr(&state, |stderr| {
                assert_eq!(stderr, "\n[1] + Done                 sleep 1\n$ \n");
            });
        }
        assert!(!env.traps.get_state(SIGINT).0.unwrap().pending);
    }

    #[test]
    fn sigint_pending_from_prompt_expansion_interrupts_reading() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(Interactive, On);
        env.traps
            .enable_internal_dispositions_for_terminators(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        // Simulate SIGINT consumed during prompt command substitution before
        // next_line starts.
        env.traps.catch_signal(SIGINT);
        let system = Rc::clone(&env.system);
        let (reader_fd, writer_fd) = system.pipe().unwrap();
        write(&system, writer_fd, b"echo in\n");

        {
            let ref_env = RefCell::new(&mut env);
            let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
            let error = reader
                .next_line(&Context::default())
                .now_or_never()
                .unwrap()
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Interrupted);
            assert_stderr(&state, |stderr| assert_eq!(stderr, "\n"));
        }
        assert!(!env.traps.get_state(SIGINT).0.unwrap().pending);

        // The input that was already ready in the pipe was not consumed.
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let line = reader
            .next_line(&Context::default())
            .now_or_never()
            .unwrap()
            .unwrap();
        assert_eq!(line, "echo in\n");
    }

    #[test]
    fn pending_sigint_is_handled_before_reading_ready_input() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(Interactive, On);
        env.traps
            .enable_internal_dispositions_for_terminators(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, writer_fd) = system.pipe().unwrap();

        // Both SIGINT (still pending in the system, not yet peeked) and input
        // bytes are present before next_line is called.
        write(&system, writer_fd, b"echo first\n");
        let _ = state
            .borrow_mut()
            .processes
            .get_mut(&shell_pid)
            .unwrap()
            .raise_signal(SIGINT);

        {
            let ref_env = RefCell::new(&mut env);
            let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
            let error = reader
                .next_line(&Context::default())
                .now_or_never()
                .unwrap()
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Interrupted);
            assert_stderr(&state, |stderr| assert_eq!(stderr, "\n"));
        }
        assert!(!env.traps.get_state(SIGINT).0.unwrap().pending);

        // The typed-ahead line is preserved and read on the next call.
        let ref_env = RefCell::new(&mut env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let line = reader
            .next_line(&Context::default())
            .now_or_never()
            .unwrap()
            .unwrap();
        assert_eq!(line, "echo first\n");
    }

    #[test]
    fn job_completion_is_not_reported_in_subshell() {
        let (mut env, state) = env_with_running_job_42();
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        let shell_pid = env.main_pid;
        let system = Rc::clone(&env.system);
        let (reader_fd, _writer_fd) = system.pipe().unwrap();
        let mut cx = TaskContext::from_waker(Waker::noop());

        let mut env = env.push_frame(Frame::Subshell);
        let ref_env = RefCell::new(&mut *env);
        let mut reader = InteractiveFdReader::new(reader_fd, &ref_env);
        let context = Context::default();
        let mut future = pin!(reader.next_line(&context));
        assert!(future.as_mut().poll(&mut cx).is_pending());

        finish_job_42(&state, &system, shell_pid);
        assert!(future.poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| assert_eq!(stderr, ""));
    }
}
