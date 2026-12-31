// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2023 WATANABE Yuki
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

//! Fg built-in
//!
//! This module implements the [`fg` built-in], which resumes a suspended job in the foreground.
//!
//! [`fg` built-in]: https://magicant.github.io/yash-rs/builtins/fg.html
//!
//! # Implementation notes
//!
//! This implementation sends the `SIGCONT` signal even to jobs that are already
//! running. The signal is not sent to jobs that have already terminated, to
//! prevent unrelated processes that happen to have the same process IDs as the
//! jobs from receiving the signal.
//!
//! The [`main`] function returns `Break(Interrupt(Some(...)))` if the shell is
//! interactive and one of the following conditions is met:
//!
//! - The job is suspended, or
//! - The job is terminated by `SIGINT` and the `SIGINT` trap is set to the default action.
//!
//! This return value should be propagated to the top-level loop, which should
//! interrupt the shell and return to the prompt.

use crate::bg::OperandError;
use crate::bg::OperandErrorKind;
use crate::bg::ResumeError;
use crate::bg::report_operand_errors;
use crate::common::help::{
    BuiltinHelp, HELP_OPTION, Help, OptionSpecsWithHelp, WithHelp, parse_arguments_with_help,
    print_help_of_current_builtin,
};
use crate::common::report::{report_error, report_simple_failure};
use crate::common::syntax::Mode;
use std::ops::ControlFlow::Break;
use yash_env::Env;
use yash_env::io::Fd;
#[cfg(doc)]
use yash_env::job::JobList;
use yash_env::job::ProcessResult;
use yash_env::job::ProcessState;
use yash_env::job::RunBlocking;
use yash_env::job::id::parse;
use yash_env::job::tcsetpgrp_with_block;
use yash_env::option::Option::{Monitor, Portable};
use yash_env::option::State::Off;
use yash_env::semantics::Divert::Interrupt;
use yash_env::semantics::ExitStatus;
use yash_env::semantics::Field;
use yash_env::system::Signals;
use yash_env::system::concurrency::{WaitForSignals, WriteAll};
use yash_env::system::{Close, Dup, Isatty, Open, SendSignal, TcSetPgrp, Wait};
use yash_env::trap::SignalSystem;

/// Resumes the job at the specified index.
///
/// This function puts the target job in the foreground and sends the `SIGCONT`
/// signal to it. It then waits for the job to finish (or suspend again).
///
/// This function panics if there is no job at the specified index.
async fn resume_job_by_index<S>(
    env: &mut Env<S>,
    index: usize,
) -> Result<ProcessResult, ResumeError>
where
    S: Close
        + Dup
        + Isatty
        + Open
        + RunBlocking
        + SendSignal
        + SignalSystem
        + TcSetPgrp
        + Wait
        + WaitForSignals
        + WriteAll,
{
    let tty = env.get_tty().await.ok();

    let job = &env.jobs[index];
    if !job.is_owned {
        return Err(ResumeError::Unowned);
    }
    if !job.job_controlled {
        return Err(ResumeError::Unmonitored);
    }

    let line = format!("{}\n", job.name);
    env.system.write_all(Fd::STDOUT, line.as_bytes()).await?;
    drop(line);

    let result = match job.state {
        // If the job is already finished, return the result immediately.
        ProcessState::Halted(
            result @ (ProcessResult::Exited(_) | ProcessResult::Signaled { .. }),
        ) => result,

        // If the job is still alive, resume it.
        ProcessState::Halted(ProcessResult::Stopped(_)) | ProcessState::Running => {
            // TODO Should we save/restore the terminal state?

            // Make sure to put the target job in the foreground before sending the
            // SIGCONT signal, or the job may be immediately re-suspended.
            if let Some(tty) = tty {
                env.system.tcsetpgrp(tty, job.pid).await?;
            }

            let pgid = -job.pid;
            env.system.kill(pgid, Some(S::SIGCONT)).await?;
            let mut job = env.jobs.get_mut(index).unwrap();
            job.state_reported();
            job.expect(ProcessState::Running);
            let pid = job.pid;

            // Wait for the job to finish (or suspend again).
            let result = env.wait_for_subshell_to_halt_with_notify(pid).await?.1;

            // Move the shell back to the foreground.
            if let Some(tty) = tty {
                tcsetpgrp_with_block(&env.system, tty, env.main_pgid).await?;
            }

            result
        }
    };

    // Remove the job if it has finished.
    if !result.is_stopped() {
        env.jobs.remove(index);
    }

    Ok(result)
}

/// Resumes the job specified by the operand.
async fn resume_job_by_id<S>(
    env: &mut Env<S>,
    job_id: &str,
) -> Result<ProcessResult, OperandErrorKind>
where
    S: Close
        + Dup
        + Isatty
        + Open
        + RunBlocking
        + SendSignal
        + SignalSystem
        + TcSetPgrp
        + Wait
        + WaitForSignals
        + WriteAll,
{
    let job_id = parse(job_id, env.options.get(Portable))?;
    let index = job_id.find(&env.jobs)?;
    Ok(resume_job_by_index(env, index).await?)
}

/// Returns whether the `fg` built-in should return an interrupt.
///
/// Interactive shells get interrupted and return to the prompt when a
/// foreground job is suspended or terminated by SIGINT. This function
/// determines whether the built-in should return an interrupt based on the
/// shell's options and the result of the job.
fn should_interrupt<S: Signals>(env: &Env<S>, result: &ProcessResult) -> bool {
    if !env.is_interactive() {
        return false;
    }
    if result.is_stopped() {
        return true;
    }
    if let ProcessResult::Signaled { signal, .. } = result
        && *signal == S::SIGINT
    {
        return env.sigint_has_default_action();
    }
    false
}

const OPTION_SPECS: OptionSpecsWithHelp = OptionSpecsWithHelp::new(&[HELP_OPTION]);

/// Help information of the `fg` built-in
pub const HELP: &dyn Help = &BuiltinHelp {
    summary: "resume a job in the foreground",
    usage: &["fg [JOB_ID]"],
    options: OPTION_SPECS.get(),
    manual_page_name: "fg",
};

/// Entry point of the `fg` built-in
pub async fn main<S>(env: &mut Env<S>, args: Vec<Field>) -> crate::Result
where
    S: Close
        + Dup
        + Isatty
        + Open
        + RunBlocking
        + SendSignal
        + SignalSystem
        + TcSetPgrp
        + Wait
        + WaitForSignals
        + WriteAll,
{
    let mode = Mode::with_env(env);
    let (options, operands) = match parse_arguments_with_help(OPTION_SPECS, mode, args) {
        Ok(WithHelp::Main(result)) => result,
        Ok(WithHelp::Help) => return print_help_of_current_builtin(env).await,
        Err(error) => return report_error(env, &error).await,
    };
    debug_assert_eq!(options, []);

    if env.options.get(Monitor) == Off {
        return report_simple_failure(env, "job control is disabled").await;
    }

    // The two branches below differ in how a failure is reported: an operand
    // gives the error a source location to point at, while the default job has
    // none.
    if operands.is_empty() {
        let Some(index) = env.jobs.current_job() else {
            return report_simple_failure(env, "there is no job").await;
        };
        match resume_job_by_index(env, index).await {
            Ok(result) => finish(env, result),
            Err(error) => report_simple_failure(env, &error.to_string()).await,
        }
    } else if operands.len() > 1 {
        // TODO Support multiple operands
        report_simple_failure(env, "too many operands").await
    } else {
        let operand = operands.into_iter().next().unwrap();
        match resume_job_by_id(env, &operand.value).await {
            Ok(result) => finish(env, result),
            Err(kind) => report_operand_errors(env, &[OperandError(&operand, kind)]).await,
        }
    }
}

/// Converts a successfully resumed job's result into the built-in's result.
fn finish<S>(env: &Env<S>, result: ProcessResult) -> crate::Result
where
    S: Signals,
{
    if should_interrupt(env, &result) {
        let divert = Break(Interrupt(Some(ExitStatus::from(result))));
        crate::Result::with_exit_status_and_divert(env.exit_status, divert)
    } else {
        ExitStatus::from(result).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_executor::LocalPool;
    use futures_util::FutureExt as _;
    use std::cell::Cell;
    use std::pin::pin;
    use std::rc::Rc;
    use std::task::{Context, Waker};
    use yash_env::VirtualSystem;
    use yash_env::job::Job;
    use yash_env::job::Pid;
    use yash_env::job::ProcessResult;
    use yash_env::option::Notify;
    use yash_env::option::Option::Interactive;
    use yash_env::option::State::On;
    use yash_env::source::Location;
    use yash_env::subshell::Config;
    use yash_env::system::Concurrent;
    use yash_env::system::GetPid as _;
    use yash_env::system::Pipe as _;
    use yash_env::system::Read as _;
    use yash_env::system::TcGetPgrp as _;
    use yash_env::system::concurrency::Select as _;
    use yash_env::system::r#virtual::Process;
    use yash_env::system::r#virtual::SIGHUP;
    use yash_env::system::r#virtual::SIGINT;
    use yash_env::system::r#virtual::SIGSTOP;
    use yash_env::test_helper::assert_stderr;
    use yash_env::test_helper::assert_stdout;
    use yash_env::test_helper::in_virtual_system;
    use yash_env::test_helper::stub_tty;
    use yash_env::trap::Action;

    async fn suspend(env: &mut Env<Rc<Concurrent<VirtualSystem>>>) {
        let target = env.system.getpid();
        env.system.kill(target, Some(SIGSTOP)).await.unwrap();
    }

    #[test]
    fn resume_job_by_index_resumes_job_in_foreground() {
        in_virtual_system(|mut env, state| async move {
            stub_tty(&state);
            env.options.set(Monitor, On);
            let reached = Rc::new(Cell::new(false));
            let reached2 = Rc::clone(&reached);
            let (pid, subshell_result) = Config::foreground()
                .start_and_wait(&mut env, async move |env, _| {
                    suspend(env).await;

                    // When resumed, the subshell should be in the foreground.
                    let tty = env.get_tty().await.unwrap();
                    assert_eq!(env.system.tcgetpgrp(tty).unwrap(), env.system.getpid());
                    reached2.set(true);
                })
                .await
                .unwrap();
            assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid);
            job.job_controlled = true;
            job.state = subshell_result.into();
            let index = env.jobs.insert(job);

            resume_job_by_index(&mut env, index).await.unwrap();

            assert!(reached.get());
        })
    }

    #[test]
    fn resume_job_by_index_resume_job_even_without_tty() {
        in_virtual_system(async |mut env, _| {
            env.options.set(Monitor, On);
            let reached = Rc::new(Cell::new(false));
            let reached2 = Rc::clone(&reached);
            let (pid, subshell_result) = Config::foreground()
                .start_and_wait(&mut env, async move |env, _| {
                    suspend(env).await;
                    reached2.set(true);
                })
                .await
                .unwrap();
            assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid);
            job.job_controlled = true;
            job.state = subshell_result.into();
            let index = env.jobs.insert(job);

            resume_job_by_index(&mut env, index).await.unwrap();

            assert!(reached.get());
        })
    }

    #[test]
    fn resume_job_by_index_prints_job_name() {
        in_virtual_system(|mut env, state| async move {
            env.options.set(Monitor, On);
            let (pid, subshell_result) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| suspend(env).await)
                .await
                .unwrap();
            assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid);
            job.job_controlled = true;
            job.state = subshell_result.into();
            "my job name".clone_into(&mut job.name);
            let index = env.jobs.insert(job);

            resume_job_by_index(&mut env, index).await.unwrap();

            assert_stdout(&state, |stdout| assert_eq!(stdout, "my job name\n"));
        })
    }

    #[test]
    fn resume_job_by_index_returns_after_job_exits() {
        in_virtual_system(|mut env, state| async move {
            env.options.set(Monitor, On);
            let (pid, subshell_result) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| {
                    suspend(env).await;
                    env.exit_status = ExitStatus(42);
                })
                .await
                .unwrap();
            assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid);
            job.job_controlled = true;
            job.state = subshell_result.into();
            let index = env.jobs.insert(job);

            let result = resume_job_by_index(&mut env, index).await.unwrap();

            assert_eq!(result, ProcessResult::exited(42));
            let state = state.borrow().processes[&pid].state();
            assert_eq!(state, ProcessState::exited(42));
            // The finished job should be removed from the job list.
            assert_eq!(env.jobs.get(index), None);
        })
    }

    #[test]
    fn resume_job_by_index_returns_after_job_suspends() {
        in_virtual_system(|mut env, state| async move {
            env.options.set(Monitor, On);
            let (pid, subshell_result) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| {
                    suspend(env).await;
                    suspend(env).await;
                    unreachable!("child process should not be resumed twice");
                })
                .await
                .unwrap();
            assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid);
            job.job_controlled = true;
            job.state = subshell_result.into();
            let index = env.jobs.insert(job);

            let result = resume_job_by_index(&mut env, index).await.unwrap();

            assert_eq!(result, ProcessResult::Stopped(SIGSTOP));
            let job_state = env.jobs[index].state;
            assert_eq!(job_state, ProcessState::stopped(SIGSTOP));
            let state = state.borrow().processes[&pid].state();
            assert_eq!(state, ProcessState::stopped(SIGSTOP));
        })
    }

    #[test]
    fn resume_job_by_index_moves_shell_back_to_foreground() {
        in_virtual_system(|mut env, state| async move {
            stub_tty(&state);
            env.options.set(Monitor, On);
            let (pid, subshell_result) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| suspend(env).await)
                .await
                .unwrap();
            assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid);
            job.job_controlled = true;
            job.state = subshell_result.into();
            let index = env.jobs.insert(job);

            _ = resume_job_by_index(&mut env, index).await.unwrap();

            let foreground = state.borrow().foreground;
            assert_eq!(foreground, Some(env.main_pgid));
        })
    }

    #[test]
    fn resume_job_by_index_sends_no_sigcont_to_dead_process() {
        let system = VirtualSystem::new();
        let mut env = Env::with_system(Rc::new(Concurrent::new(system.clone())));
        env.options.set(Monitor, On);
        let pid = Pid(123);
        let mut job = Job::new(pid);
        job.job_controlled = true;
        job.state = ProcessState::exited(12);
        let index = env.jobs.insert(job);
        // This process (irrelevant to the job) happens to have the same PID as the job.
        let mut process = Process::with_parent_and_group(system.process_id, pid);
        _ = process.set_state(ProcessState::stopped(SIGSTOP));
        {
            let mut state = system.state.borrow_mut();
            state.processes.insert(pid, process);
        }

        let result = resume_job_by_index(&mut env, index).now_or_never().unwrap();

        assert_eq!(result, Ok(ProcessResult::exited(12)));
        // The finished job should be removed from the job list.
        assert_eq!(env.jobs.get(index), None);

        let state = system.state.borrow();
        // The process should not be resumed.
        assert_eq!(
            state.processes[&pid].state(),
            ProcessState::stopped(SIGSTOP),
        );
    }

    #[test]
    fn resume_job_by_index_rejects_unowned_job() {
        let mut env = Env::new_virtual();
        env.options.set(Monitor, On);
        let mut job = Job::new(Pid(123));
        job.job_controlled = true;
        job.is_owned = false;
        let index = env.jobs.insert(job);

        let result = resume_job_by_index(&mut env, index).now_or_never().unwrap();
        assert_eq!(result, Err(ResumeError::Unowned));
    }

    #[test]
    fn resume_job_by_index_rejects_unmonitored_job() {
        let mut env = Env::new_virtual();
        env.options.set(Monitor, On);
        let index = env.jobs.insert(Job::new(Pid(123)));

        let result = resume_job_by_index(&mut env, index).now_or_never().unwrap();
        assert_eq!(result, Err(ResumeError::Unmonitored));
    }

    #[test]
    fn should_interrupt_if_interactive_and_suspended() {
        let mut env = Env::new_virtual();
        env.options.set(Interactive, On);
        let result = ProcessResult::Stopped(SIGSTOP);
        assert!(should_interrupt(&env, &result));
    }

    #[test]
    fn should_interrupt_if_interactive_and_terminated_by_sigint_and_sigint_trap_is_default() {
        let mut env = Env::new_virtual();
        env.options.set(Interactive, On);
        let result = ProcessResult::Signaled {
            signal: SIGINT,
            core_dump: false,
        };
        assert!(should_interrupt(&env, &result));
    }

    #[test]
    fn should_not_interrupt_if_interactive_and_terminated_by_sigint_but_sigint_is_ignored() {
        let mut env = Env::new_virtual();
        env.options.set(Interactive, On);
        env.traps
            .set_action(
                &env.system,
                SIGINT,
                Action::Ignore,
                Location::dummy(""),
                false,
            )
            .now_or_never()
            .unwrap()
            .unwrap();
        let result = ProcessResult::Signaled {
            signal: SIGINT,
            core_dump: false,
        };
        assert!(!should_interrupt(&env, &result));
    }

    #[test]
    fn should_not_interrupt_if_interactive_and_terminated_by_sigint_but_sigint_trap_is_custom() {
        let mut env = Env::new_virtual();
        env.options.set(Interactive, On);
        env.traps
            .set_action(
                &env.system,
                SIGINT,
                Action::Command("echo foo".into()),
                Location::dummy(""),
                false,
            )
            .now_or_never()
            .unwrap()
            .unwrap();
        let result = ProcessResult::Signaled {
            signal: SIGINT,
            core_dump: false,
        };
        assert!(!should_interrupt(&env, &result));
    }

    #[test]
    fn should_not_interrupt_if_interactive_and_terminated_by_other_than_sigint() {
        let mut env = Env::new_virtual();
        env.options.set(Interactive, On);
        let result = ProcessResult::Signaled {
            signal: SIGHUP,
            core_dump: false,
        };
        assert!(!should_interrupt(&env, &result));
    }

    #[test]
    fn should_not_interrupt_if_non_interactive() {
        let env = Env::new_virtual();
        let result = ProcessResult::Stopped(SIGSTOP);
        assert!(!should_interrupt(&env, &result));
    }

    #[test]
    fn main_without_operands_resumes_current_job() {
        in_virtual_system(|mut env, state| async move {
            stub_tty(&state);
            env.options.set(Monitor, On);
            // previous job
            let (pid1, subshell_result_1) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| {
                    suspend(env).await;
                    unreachable!("previous job should not be resumed");
                })
                .await
                .unwrap();
            assert_eq!(subshell_result_1, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid1);
            job.job_controlled = true;
            job.state = subshell_result_1.into();
            env.jobs.insert(job);
            // current job
            let (pid2, subshell_result_2) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| suspend(env).await)
                .await
                .unwrap();
            assert_eq!(subshell_result_2, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid2);
            job.job_controlled = true;
            job.state = subshell_result_2.into();
            let index2 = env.jobs.insert(job);
            env.jobs.set_current_job(index2).unwrap();

            let result = main(&mut env, vec![]).await;

            assert_eq!(result, crate::Result::default());
            // The finished job should be removed from the job list.
            assert_eq!(env.jobs.get(index2), None);
            // The previous job should still be there.
            let state = state.borrow().processes[&pid1].state();
            assert_eq!(state, ProcessState::stopped(SIGSTOP));
        })
    }

    #[test]
    fn main_without_operands_fails_if_there_is_no_current_job() {
        let system = VirtualSystem::new();
        let mut env = Env::with_system(Rc::new(Concurrent::new(system.clone())));
        env.options.set(Monitor, On);

        let result = main(&mut env, vec![]).now_or_never().unwrap();

        assert_eq!(result, crate::Result::from(ExitStatus::FAILURE));
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("there is no job"), "{stderr:?}");
        });
    }

    #[test]
    fn main_rejects_lone_percent_under_portable_option() {
        let system = VirtualSystem::new();
        let mut env = Env::with_system(Rc::new(Concurrent::new(system.clone())));
        env.options.set(Monitor, On);
        env.options.set(Portable, On);

        let result = main(&mut env, Field::dummies(["%"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::from(ExitStatus::ERROR));
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("cannot resume job"), "{stderr:?}");
            // The operand gives the error a source location to point at.
            assert!(
                stderr.contains("%: a lone '%' is not a portable job ID"),
                "{stderr:?}",
            );
            assert!(
                stderr.contains(
                    "this error is reported because the `portable` shell option is enabled"
                ),
                "{stderr:?}",
            );
            assert!(stderr.contains("use `%%` or `%+` instead"), "{stderr:?}");
        });
    }

    #[test]
    fn main_with_operand_resumes_specified_job() {
        in_virtual_system(|mut env, state| async move {
            env.options.set(Monitor, On);
            // previous job
            let (pid1, subshell_result_1) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| suspend(env).await)
                .await
                .unwrap();
            assert_eq!(subshell_result_1, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid1);
            job.job_controlled = true;
            job.state = subshell_result_1.into();
            job.name = "previous job".to_string();
            let index1 = env.jobs.insert(job);
            // current job
            let (pid2, subshell_result_2) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| {
                    suspend(env).await;
                    unreachable!("current job should not be resumed");
                })
                .await
                .unwrap();
            assert_eq!(subshell_result_2, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid2);
            job.job_controlled = true;
            job.state = subshell_result_2.into();
            let index2 = env.jobs.insert(job);
            env.jobs.set_current_job(index2).unwrap();

            let result = main(&mut env, Field::dummies(["%prev"])).await;

            assert_eq!(result, crate::Result::default());
            // The finished job should be removed from the job list.
            assert_eq!(env.jobs.get(index1), None);
            // The previous job should still be there.
            let state = state.borrow().processes[&pid2].state();
            assert_eq!(state, ProcessState::stopped(SIGSTOP));
        })
    }

    #[test]
    fn main_with_operand_fails_if_jobs_is_not_found() {
        let system = VirtualSystem::new();
        let mut env = Env::with_system(Rc::new(Concurrent::new(system.clone())));
        env.options.set(Monitor, On);
        let mut job = Job::new(Pid(123));
        job.job_controlled = true;
        job.name = "foo".to_string();
        env.jobs.insert(job);

        let result = main(&mut env, Field::dummies(["%bar"]))
            .now_or_never()
            .unwrap();

        assert_eq!(result, crate::Result::from(ExitStatus::FAILURE));
        assert_stderr(&system.state, |stderr| {
            assert!(stderr.contains("not found"), "{stderr:?}");
        });
    }

    #[test]
    fn main_returns_exit_status_if_job_suspends_if_not_interactive() {
        in_virtual_system(|mut env, _| async move {
            env.options.set(Monitor, On);
            env.exit_status = ExitStatus(42);
            let (pid, subshell_result) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| {
                    suspend(env).await;
                    suspend(env).await;
                    unreachable!("child process should not be resumed twice");
                })
                .await
                .unwrap();
            assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid);
            job.job_controlled = true;
            job.state = subshell_result.into();
            let index = env.jobs.insert(job);
            env.jobs.set_current_job(index).unwrap();

            let result = main(&mut env, vec![]).await;
            assert_eq!(result, crate::Result::from(ExitStatus::from(SIGSTOP)));
        })
    }

    #[test]
    fn main_returns_interrupt_if_job_suspends_if_interactive() {
        in_virtual_system(|mut env, _| async move {
            env.options.set(Interactive, On);
            env.options.set(Monitor, On);
            env.exit_status = ExitStatus(42);
            let (pid, subshell_result) = Config::foreground()
                .start_and_wait(&mut env, async |env, _| {
                    suspend(env).await;
                    suspend(env).await;
                    unreachable!("child process should not be resumed twice");
                })
                .await
                .unwrap();
            assert_eq!(subshell_result, ProcessResult::Stopped(SIGSTOP));
            let mut job = Job::new(pid);
            job.job_controlled = true;
            job.state = subshell_result.into();
            let index = env.jobs.insert(job);
            env.jobs.set_current_job(index).unwrap();

            let result = main(&mut env, vec![]).await;
            assert_eq!(
                result,
                crate::Result::with_exit_status_and_divert(
                    ExitStatus(42),
                    Break(Interrupt(Some(ExitStatus::from(SIGSTOP))))
                )
            );
        })
    }

    #[test]
    fn resume_job_by_index_reports_other_job_without_reporting_target() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut executor = LocalPool::new();
        state.borrow_mut().executor = Some(Rc::new(executor.spawner()));
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        stub_tty(&state);

        let concurrent = Rc::clone(&env.system);
        let (fg_r, fg_w) = concurrent.pipe().unwrap();
        let (bg_r, bg_w) = concurrent.pipe().unwrap();

        let (fg_index, _bg_pid) = executor.run_until(async {
            let (fg_pid, _) = Config::foreground()
                .start(&mut env, async move |env, _| {
                    let mut buf = [0; 1];
                    _ = env.system.read(fg_r, &mut buf).await;
                    env.exit_status = ExitStatus(9);
                })
                .await
                .unwrap();
            let fg_index = env.jobs.insert({
                let mut job = Job::new(fg_pid);
                job.job_controlled = true;
                job.state_changed = true;
                job.name = "fg job".to_string();
                job
            });
            let (bg_pid, _) = Config::new()
                .start(&mut env, async move |env, _| {
                    let mut buf = [0; 1];
                    _ = env.system.read(bg_r, &mut buf).await;
                })
                .await
                .unwrap();
            env.jobs.insert({
                let mut job = Job::new(bg_pid);
                job.state_changed = false;
                job.name = "bg job".to_string();
                job
            });
            (fg_index, bg_pid)
        });

        let mut fut = pin!(resume_job_by_index(&mut env, fg_index));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(fut.as_mut().poll(&mut cx).is_pending());
        executor.run_until_stalled();
        concurrent.peek();

        concurrent
            .write_all(bg_w, b"x")
            .now_or_never()
            .unwrap()
            .unwrap();
        concurrent.peek();
        executor.run_until_stalled();
        concurrent.peek();
        assert!(fut.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "[2] - Done                 bg job\n");
        });

        concurrent
            .write_all(fg_w, b"x")
            .now_or_never()
            .unwrap()
            .unwrap();
        concurrent.peek();
        executor.run_until_stalled();
        concurrent.peek();
        let result = executor.run_until(fut);
        assert_eq!(result, Ok(ProcessResult::Exited(ExitStatus(9))));
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "[2] - Done                 bg job\n");
        });
    }
}
