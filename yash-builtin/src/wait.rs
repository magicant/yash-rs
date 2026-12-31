// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2022 WATANABE Yuki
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

//! Wait built-in
//!
//! This module implements the [`wait` built-in], which waits for asynchronous
//! jobs to finish.
//!
//! [`wait` built-in]: https://magicant.github.io/yash-rs/builtins/wait.html
//!
//! # Implementation notes
//!
//! The built-in expects that an instance of
//! [`RunSignalTrapIfCaught`](yash_env::trap::RunSignalTrapIfCaught) is stored
//! in [`Env::any`] to handle trapped signals while waiting for jobs. If there
//! is no such instance, the built-in will ignore all signals.

use crate::common::help::{BuiltinHelp, Help, WithHelp, print_help_of_current_builtin};
use crate::common::report::{
    group_errors_by_kind, merge_reports, report, report_error, report_simple_failure,
};
use itertools::Itertools as _;
use yash_env::Env;
use yash_env::job::Pid;
use yash_env::option::Option::Portable;
use yash_env::option::State::Off;
use yash_env::semantics::ExitStatus;
use yash_env::semantics::Field;
use yash_env::system::concurrency::{WaitForSignals, WriteAll};
use yash_env::system::{Isatty, Wait};
use yash_env::trap::SignalSystem;

/// Job specification (job ID or process ID)
///
/// Each operand of the `wait` built-in is parsed into a `JobSpec` value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JobSpec {
    /// Process ID (non-negative decimal integer)
    ProcessId(Pid),

    /// Job ID (string of the form `%…`)
    JobId(Field),
}

/// Parsed command line arguments to the `wait` built-in
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Command {
    /// Operands that specify which jobs to wait for
    ///
    /// If empty, the built-in waits for all existing asynchronous jobs.
    pub jobs: Vec<JobSpec>,
}

pub mod core;
pub mod search;
pub mod status;
pub mod syntax;

impl Command {
    /// Waits for jobs specified by the indexes.
    ///
    /// If `indexes` is empty, waits for all jobs.
    async fn await_jobs<S, I>(env: &mut Env<S>, indexes: I) -> Result<ExitStatus, core::Error>
    where
        S: SignalSystem + Wait + WaitForSignals + WriteAll + 'static,
        I: IntoIterator<Item = Option<usize>>,
    {
        // Currently, we ignore the job control option as required by POSIX.
        // TODO: Add some way to specify this option
        let job_control = Off; // env.options.get(Monitor);

        // Await jobs specified by the indexes
        let mut exit_status = None;
        for index in indexes {
            exit_status = Some(match index {
                None => ExitStatus::NOT_FOUND,
                Some(index) => {
                    status::wait_while_running(env, &mut status::job_status(index, job_control))
                        .await?
                }
            });
        }
        if let Some(exit_status) = exit_status {
            return Ok(exit_status);
        }

        // If there were no indexes, await all jobs
        status::wait_while_running(env, &mut status::any_job_is_running(job_control)).await
    }

    /// Executes the `wait` built-in.
    pub async fn execute<S>(self, env: &mut Env<S>) -> crate::Result
    where
        S: Isatty + SignalSystem + Wait + WaitForSignals + WriteAll + 'static,
    {
        // Resolve job specifications to indexes
        let portable = env.options.get(Portable);
        let jobs = self.jobs.into_iter();
        let (indexes, errors): (Vec<_>, Vec<_>) = jobs
            .map(|spec| search::resolve(&env.jobs, spec, portable))
            .partition_result();
        if !errors.is_empty() {
            let mut result = crate::Result::default();
            for (_, group) in group_errors_by_kind(&errors) {
                let exit_status = group[0].exit_status();
                if let Some(merged) = merge_reports(group) {
                    result = result.max(report(env, merged, exit_status).await);
                }
            }
            return result;
        }

        // Await jobs specified by the indexes
        match Self::await_jobs(env, indexes).await {
            Ok(exit_status) => exit_status.into(),
            Err(core::Error::Trapped(signal, divert)) => {
                crate::Result::with_exit_status_and_divert(ExitStatus::from(signal), divert)
            }
            Err(error) => report_simple_failure(env, &error.to_string()).await,
        }
    }
}

/// Help information of the `wait` built-in
pub const HELP: &dyn Help = &BuiltinHelp {
    summary: "wait for jobs to finish",
    usage: &["wait [JOB_ID_OR_PROCESS_ID...]"],
    options: syntax::OPTION_SPECS.get(),
    manual_page_name: "wait",
};

/// Entry point for executing the `wait` built-in
pub async fn main<S>(env: &mut Env<S>, args: Vec<Field>) -> crate::Result
where
    S: Isatty + SignalSystem + Wait + WaitForSignals + WriteAll + 'static,
{
    match syntax::parse(env, args) {
        Ok(WithHelp::Main(command)) => command.execute(env).await,
        Ok(WithHelp::Help) => print_help_of_current_builtin(env).await,
        Err(error) => report_error(env, &error).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt as _;
    use futures_util::poll;
    use std::ops::ControlFlow::Break;
    use std::pin::pin;
    use std::rc::Rc;
    use std::task::{Context, Poll, Waker};
    use yash_env::job::{Job, ProcessResult, ProcessState};
    use yash_env::option::Option::Portable;
    use yash_env::option::{Interactive, Monitor, Notify, On};
    use yash_env::semantics::Divert;
    use yash_env::subshell::Config;
    use yash_env::system::concurrency::Select as _;
    use yash_env::system::r#virtual::{Process, SIGCHLD, SIGINT, SIGSTOP, VirtualSystem};
    use yash_env::system::{Concurrent, GetPid, SendSignal};
    use yash_env::test_helper::{assert_stderr, in_virtual_system, stub_tty};
    use yash_env::trap::RunSignalTrapIfCaught;

    pub(super) fn stub_run_signal_trap_if_caught<S: 'static>(env: &mut Env<S>) {
        env.any.insert(Box::new(RunSignalTrapIfCaught::<S>(|_, _| {
            Box::pin(std::future::ready(None))
        })));
    }

    async fn suspend<S: GetPid + SendSignal>(env: &mut Env<S>) {
        let target = env.system.getpid();
        env.system.kill(target, Some(SIGSTOP)).await.unwrap();
    }

    async fn start_self_suspending_job(env: &mut Env<Rc<Concurrent<VirtualSystem>>>) {
        let (pid, subshell_result) = Config::foreground()
            .start_and_wait(env, async |env, _| suspend(env).await)
            .await
            .unwrap();
        assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
        let mut job = Job::new(pid);
        job.job_controlled = true;
        job.state = subshell_result.into();
        env.jobs.insert(job);
    }

    #[test]
    fn suspended_job() {
        // Suspended jobs are not treated as finished, so the built-in waits indefinitely.
        in_virtual_system(|mut env, state| async move {
            stub_tty(&state);
            stub_run_signal_trap_if_caught(&mut env);
            env.options.set(Monitor, On);
            start_self_suspending_job(&mut env).await;

            let main = pin!(async move { main(&mut env, vec![]).await });
            let poll = poll!(main);
            assert_eq!(poll, Poll::Pending);
        })
    }

    #[test]
    fn errors_of_different_kinds_are_reported_under_their_own_titles() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(Portable, On);
        let mut job1 = Job::new(Pid(123));
        job1.name = "sleep 1".into();
        env.jobs.insert(job1);
        let mut job2 = Job::new(Pid(456));
        job2.name = "sleep 2".into();
        env.jobs.insert(job2);

        let result = main(&mut env, Field::dummies(["%sleep", "%"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::from(ExitStatus::ERROR));
        assert_stderr(&state, |stderr| {
            assert!(stderr.contains("ambiguous job ID"), "stderr = {stderr:?}");
            assert!(
                stderr.contains("non-portable job ID"),
                "stderr = {stderr:?}",
            );
        });
    }

    #[test]
    fn non_portable_job_id_returns_error_exit_status() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(Portable, On);
        env.jobs.insert(Job::new(Pid(123)));

        let result = main(&mut env, Field::dummies(["%"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::from(ExitStatus::ERROR));
        assert_stderr(&state, |stderr| {
            assert!(
                stderr.contains("a lone '%' is not a portable job ID"),
                "stderr = {stderr:?}",
            );
        });
    }

    #[test]
    fn ambiguous_job_id_returns_failure_exit_status() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let mut job1 = Job::new(Pid(123));
        job1.name = "sleep 1".into();
        env.jobs.insert(job1);
        let mut job2 = Job::new(Pid(456));
        job2.name = "sleep 2".into();
        env.jobs.insert(job2);

        let result = main(&mut env, Field::dummies(["%sleep"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::from(ExitStatus::FAILURE));
        assert_stderr(&state, |stderr| {
            assert!(stderr.contains("ambiguous job ID"), "stderr = {stderr:?}");
        });
    }

    #[test]
    fn wait_reports_other_and_target_jobs_as_they_finish() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        stub_run_signal_trap_if_caught(&mut env);
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        {
            let mut s = state.borrow_mut();
            s.processes
                .insert(Pid(10), Process::with_parent_and_group(shell_pid, Pid(10)));
            s.processes
                .insert(Pid(20), Process::with_parent_and_group(shell_pid, Pid(20)));
        }
        let target_index = env.jobs.insert({
            let mut job = Job::new(Pid(20));
            job.state_changed = false;
            job.name = "target".to_string();
            job
        });
        let other_index = env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "other".to_string();
            job
        });

        let mut cx = Context::from_waker(Waker::noop());
        {
            let mut fut = pin!(main(&mut env, Field::dummies(["%1"])));
            assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);

            {
                let mut s = state.borrow_mut();
                let _ = s
                    .processes
                    .get_mut(&Pid(10))
                    .unwrap()
                    .set_state(ProcessState::exited(0));
                let _ = s
                    .processes
                    .get_mut(&shell_pid)
                    .unwrap()
                    .raise_signal(SIGCHLD);
            }
            concurrent.peek();
            assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);
            assert_stderr(&state, |stderr| {
                assert_eq!(stderr, "[2] - Done                 other\n");
            });

            {
                let mut s = state.borrow_mut();
                let _ = s
                    .processes
                    .get_mut(&Pid(20))
                    .unwrap()
                    .set_state(ProcessState::exited(5));
                let _ = s
                    .processes
                    .get_mut(&shell_pid)
                    .unwrap()
                    .raise_signal(SIGCHLD);
            }
            concurrent.peek();
            assert_eq!(fut.poll(&mut cx), Poll::Ready(ExitStatus(5).into()));
        }
        assert_stderr(&state, |stderr| {
            assert_eq!(
                stderr,
                "[2] - Done                 other\n\
                 [1] + Done(5)              target\n",
            );
        });
        assert_eq!(env.jobs.get(target_index), None);
        assert!(!env.jobs.get(other_index).unwrap().state_changed);
    }

    #[test]
    fn wait_without_operands_reports_jobs_as_they_finish() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        stub_run_signal_trap_if_caught(&mut env);
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        {
            let mut s = state.borrow_mut();
            s.processes
                .insert(Pid(10), Process::with_parent_and_group(shell_pid, Pid(10)));
            s.processes
                .insert(Pid(20), Process::with_parent_and_group(shell_pid, Pid(20)));
        }
        env.jobs.insert({
            let mut job = Job::new(Pid(20));
            job.state_changed = false;
            job.name = "first".to_string();
            job
        });
        let second_index = env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "second".to_string();
            job
        });

        let mut cx = Context::from_waker(Waker::noop());
        {
            let mut fut = pin!(main(&mut env, vec![]));
            assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);

            {
                let mut s = state.borrow_mut();
                let _ = s
                    .processes
                    .get_mut(&Pid(10))
                    .unwrap()
                    .set_state(ProcessState::exited(0));
                let _ = s
                    .processes
                    .get_mut(&shell_pid)
                    .unwrap()
                    .raise_signal(SIGCHLD);
            }
            concurrent.peek();
            assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);
        }
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "[2] - Done                 second\n");
        });
        assert!(!env.jobs.get(second_index).unwrap().state_changed);

        {
            let mut fut = pin!(main(&mut env, vec![]));
            assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);

            {
                let mut s = state.borrow_mut();
                let _ = s
                    .processes
                    .get_mut(&Pid(20))
                    .unwrap()
                    .set_state(ProcessState::exited(0));
                let _ = s
                    .processes
                    .get_mut(&shell_pid)
                    .unwrap()
                    .raise_signal(SIGCHLD);
            }
            concurrent.peek();
            assert_eq!(fut.poll(&mut cx), Poll::Ready(ExitStatus::SUCCESS.into()));
        }
        assert_stderr(&state, |stderr| {
            assert_eq!(
                stderr,
                "[2] - Done                 second\n\
                 [1] + Done                 first\n",
            );
        });
        assert_eq!(env.jobs.len(), 0);
    }

    #[test]
    fn interrupted_wait_without_operands_preserves_finished_jobs() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        stub_run_signal_trap_if_caught(&mut env);
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.traps
            .enable_internal_dispositions_for_terminators(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        {
            let mut s = state.borrow_mut();
            s.processes
                .insert(Pid(10), Process::with_parent_and_group(shell_pid, Pid(10)));
            s.processes
                .insert(Pid(20), Process::with_parent_and_group(shell_pid, Pid(20)));
        }
        env.jobs.insert({
            let mut job = Job::new(Pid(20));
            job.state_changed = false;
            job.name = "running".to_string();
            job
        });
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "finished".to_string();
            job
        });

        let mut cx = Context::from_waker(Waker::noop());
        {
            let mut fut = pin!(main(&mut env, vec![]));
            assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);

            {
                let mut s = state.borrow_mut();
                let _ = s
                    .processes
                    .get_mut(&Pid(10))
                    .unwrap()
                    .set_state(ProcessState::exited(3));
                let _ = s
                    .processes
                    .get_mut(&shell_pid)
                    .unwrap()
                    .raise_signal(SIGCHLD);
            }
            concurrent.peek();
            assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);

            {
                let mut s = state.borrow_mut();
                let _ = s
                    .processes
                    .get_mut(&shell_pid)
                    .unwrap()
                    .raise_signal(SIGINT);
            }
            concurrent.peek();
            assert_eq!(
                fut.poll(&mut cx),
                Poll::Ready(crate::Result::with_exit_status_and_divert(
                    ExitStatus::from(SIGINT),
                    Break(Divert::Interrupt(Some(ExitStatus::from(SIGINT)))),
                )),
            );
        }

        let result = main(&mut env, Field::dummies(["%2"]))
            .now_or_never()
            .unwrap();
        assert_eq!(result, ExitStatus(3).into());
    }
}
