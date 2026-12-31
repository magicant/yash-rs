// This file is part of yash, an extended POSIX shell.
// Copyright (C) 2021 WATANABE Yuki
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

//! This crate defines the shell execution environment.
//!
//! A shell execution environment, [`Env`], is a collection of data that may
//! affect or be affected by the execution of commands. The environment consists
//! of application-managed parts and system-managed parts. Application-managed
//! parts are implemented in pure Rust in this crate. Many application-managed
//! parts like [function]s and [variable]s can be manipulated independently of
//! interactions with the underlying system. System-managed parts, on the other
//! hand, reside in the underlying system. Attributes like the working directory
//! and umask are managed by the system to be accessed only by interaction with
//! the system interface.
//!
//! Traits declared in the [`system`] module define the interface to the
//! system-managed parts of the environment.
//! [`RealSystem`] provides an implementation that interacts with the actual
//! underlying system. [`VirtualSystem`] simulates a system in memory for
//! testing purposes. [`Concurrent`] is a wrapper that adds support for
//! concurrent execution of multiple tasks on top of any system that implements
//! the required traits.
//!
//! We assume that the shell process is single-threaded. This means that the
//! shell process itself must not create threads, and all interactions with the
//! system must be performed in the main thread. Using any items in this crate
//! in a multi-threaded context is not supported and may cause undefined
//! behavior. This prerequisite still applies even when a [`VirtualSystem`]
//! simulates concurrent execution of multiple processes, which run as
//! asynchronous tasks.

use self::alias::AliasSet;
use self::any::DataSet;
use self::builtin::Builtin;
use self::fork::ForkEnvState;
use self::function::FunctionSet;
use self::io::Fd;
use self::job::JobList;
use self::job::Pid;
use self::job::ProcessResult;
use self::job::ProcessState;
use self::job::RunBlocking;
use self::job::RunUnblocking;
use self::option::On;
use self::option::OptionSet;
use self::option::{AllExport, ErrExit, Interactive, Monitor, Notify};
use self::semantics::Divert;
use self::semantics::ExitStatus;
use self::stack::Frame;
use self::stack::Stack;
use self::system::Close;
use self::system::Concurrent;
use self::system::Dup;
use self::system::Errno;
use self::system::Fork;
use self::system::Fstat;
use self::system::GetCwd;
use self::system::GetPid;
use self::system::Isatty;
use self::system::Mode;
use self::system::OfdAccess;
use self::system::Open;
use self::system::OpenFlag;
use self::system::Read;
use self::system::SignalList;
use self::system::Signals;
use self::system::TcSetPgrp;
use self::system::Wait;
use self::system::concurrency::Select;
use self::system::concurrency::WaitForSignals;
use self::system::concurrency::WriteAll;
#[cfg(unix)]
pub use self::system::real::RealSystem;
pub use self::system::r#virtual::VirtualSystem;
use self::trap::Action;
use self::trap::SignalSystem;
use self::trap::TrapSet;
use self::variable::PPID;
use self::variable::Scope;
use self::variable::VariableRefMut;
use self::variable::VariableSet;
use futures_util::future::{Either as SelectResult, select};
use std::collections::HashMap;
use std::fmt::Debug;
use std::ops::ControlFlow::{self, Break, Continue};
use std::pin::pin;
use std::rc::Rc;
use std::task::Context;
use std::task::Poll;
use std::task::Waker;
pub use unix_path as path;
pub use unix_str as str;

/// Event that ended [`Env::read_or_wait_for_signals`]
#[derive(Clone, Debug)]
pub enum ReadEvent {
    /// The read operation finished with this result.
    Read(Result<usize, Errno>),
    /// These signals were caught before anything was read.
    Signals(Rc<SignalList>),
}

/// Whole shell execution environment.
///
/// See the [module-level documentation](self) for details.
///
/// This struct is typically instantiated as `Env<Rc<Concurrent<RealSystem>>>`
/// in the actual shell, but it can be used with other system types for testing
/// or other purposes. For example, `Env<VirtualSystem>` can be used for testing
/// without concurrency, and `Env<Rc<Concurrent<VirtualSystem>>>` can be used
/// for testing with concurrency.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Env<S> {
    /// Aliases defined in the environment
    pub aliases: AliasSet,

    /// Name of the current shell executable or shell script
    ///
    /// Special parameter `0` expands to this value.
    pub arg0: String,

    /// Built-in utilities available in the environment
    pub builtins: HashMap<&'static str, Builtin<S>>,

    /// Exit status of the last executed command
    pub exit_status: ExitStatus,

    /// Functions defined in the environment
    pub functions: FunctionSet<S>,

    /// Jobs managed in the environment
    pub jobs: JobList,

    /// Process group ID of the main shell process
    pub main_pgid: Pid,

    /// Process ID of the main shell process
    ///
    /// This PID represents the value of the `$` special parameter.
    pub main_pid: Pid,

    /// Shell option settings
    pub options: OptionSet,

    /// Runtime execution context stack
    pub stack: Stack,

    /// Traps defined in the environment
    pub traps: TrapSet,

    /// File descriptor to the controlling terminal
    ///
    /// [`get_tty`](Self::get_tty) saves a file descriptor in this variable, so
    /// you don't have to prepare it yourself.
    pub tty: Option<Fd>,

    /// Variables and positional parameters defined in the environment
    pub variables: VariableSet,

    /// Abstract container that can store any type-erased data
    pub any: DataSet,

    /// Interface to the system-managed parts of the environment
    pub system: S,
}

impl<S> Env<S> {
    /// Creates a new environment with the given system.
    ///
    /// Members of the new environments are default-constructed except that:
    /// - `main_pgid` is initialized as `system.getpgrp()`
    /// - `main_pid` is initialized as `system.getpid()`
    /// - `system` is initialized as the provided `system` instance
    #[must_use]
    pub fn with_system(system: S) -> Self
    where
        S: GetPid,
    {
        Env {
            aliases: Default::default(),
            arg0: Default::default(),
            builtins: Default::default(),
            exit_status: Default::default(),
            functions: Default::default(),
            jobs: Default::default(),
            main_pgid: system.getpgrp(),
            main_pid: system.getpid(),
            options: Default::default(),
            stack: Default::default(),
            traps: Default::default(),
            tty: Default::default(),
            variables: Default::default(),
            any: Default::default(),
            system,
        }
    }

    /// Clones this environment.
    ///
    /// The application-managed parts of the environment are cloned normally.
    /// The system-managed parts are replaced with the provided `System`
    /// instance.
    #[must_use]
    pub fn clone_with_system(&self, system: S) -> Self {
        Env {
            aliases: self.aliases.clone(),
            arg0: self.arg0.clone(),
            builtins: self.builtins.clone(),
            exit_status: self.exit_status,
            functions: self.functions.clone(),
            jobs: self.jobs.clone(),
            main_pgid: self.main_pgid,
            main_pid: self.main_pid,
            options: self.options,
            stack: self.stack.clone(),
            traps: self.traps.clone(),
            tty: self.tty,
            variables: self.variables.clone(),
            any: self.any.clone(),
            system,
        }
    }
}

impl<S> Default for Env<S>
where
    S: Default + GetPid,
{
    /// Creates a new environment with a default-constructed system.
    ///
    /// This is equivalent to `Env::with_system(S::default())`.
    fn default() -> Self {
        Self::with_system(S::default())
    }
}

impl Env<Rc<Concurrent<VirtualSystem>>> {
    /// Creates a new environment with a default-constructed [`VirtualSystem`]
    /// wrapped in [`Concurrent`].
    ///
    /// This is equivalent to `Env::<Rc<Concurrent<VirtualSystem>>>::default()`,
    /// but more explicit about the type of the system.
    #[must_use]
    pub fn new_virtual() -> Self {
        Self::default()
    }
}

impl<S> Env<S> {
    /// Initializes default variables.
    ///
    /// This function assigns the following variables to `self`:
    ///
    /// - `IFS=' \t\n'`
    /// - `OPTIND=1`
    /// - `PS1='$ '`
    /// - `PS2='> '`
    /// - `PS4='+ '`
    /// - `PPID=(parent process ID)`
    /// - `PWD=(current working directory)` (See [`Env::prepare_pwd`])
    ///
    /// This function ignores any errors that may occur.
    ///
    /// TODO: PS1 should be set to `"# "` for root users.
    pub fn init_variables(&mut self)
    where
        S: Fstat + GetCwd + GetPid,
    {
        self.variables.init();

        self.variables
            .get_or_new(PPID, Scope::Global)
            .assign(self.system.getppid().to_string(), None)
            .ok();

        self.prepare_pwd().ok();
    }

    /// Waits for some signals to be caught in the current process.
    ///
    /// Returns an array of signals caught.
    ///
    /// This function is a wrapper for [`WaitForSignals::wait_for_signals`].
    /// Before the function returns, it passes the results to
    /// [`TrapSet::catch_signal`] so the trap set can remember the signals
    /// caught to be handled later.
    pub async fn wait_for_signals(&mut self) -> Rc<SignalList>
    where
        S: WaitForSignals,
    {
        let result = self.system.wait_for_signals().await;
        for signal in result.iter().copied() {
            self.traps.catch_signal(signal);
        }
        result
    }

    /// Waits for a specific signal to be caught in the current process.
    ///
    /// This function calls [`wait_for_signals`](Self::wait_for_signals)
    /// repeatedly until it returns results containing the specified `signal`.
    pub async fn wait_for_signal(&mut self, signal: signal::Number)
    where
        S: WaitForSignals,
    {
        while !self.wait_for_signals().await.contains(&signal) {}
    }

    /// Reads from a file descriptor or waits for signals, whichever comes first.
    ///
    /// If signals are caught before the read completes, this function drops the
    /// unfinished read future, passes the caught signals to
    /// [`TrapSet::catch_signal`], and returns [`ReadEvent::Signals`]. The
    /// caller can then respond to the signals with full access to `self` and
    /// call this function again to resume reading.
    ///
    /// To avoid losing input when a signal arrives first, `S`'s [`Read::read`]
    /// implementation must be cancel-safe: dropping a pending read future must
    /// not consume any bytes from `fd`. [`Rc<Concurrent<_>>`](Concurrent)
    /// satisfies this requirement when wrapping [`RealSystem`] or
    /// [`VirtualSystem`].
    pub async fn read_or_wait_for_signals(&mut self, fd: Fd, buffer: &mut [u8]) -> ReadEvent
    where
        S: Read + WaitForSignals,
    {
        let event = {
            let signals = pin!(self.system.wait_for_signals());
            // Defer calling `read` until the first poll so an eager `Read`
            // implementation does not consume bytes when signals are already ready.
            let read = pin!(async { self.system.read(fd, buffer).await });
            // `select` polls the first future first. Signals must come first
            // because signals already delivered to the future would be lost if
            // it were dropped in favor of a finished read.
            match select(signals, read).await {
                SelectResult::Left((signals, _)) => ReadEvent::Signals(signals),
                SelectResult::Right((result, _)) => ReadEvent::Read(result),
            }
        };

        if let ReadEvent::Signals(signals) = &event {
            for signal in signals.iter().copied() {
                self.traps.catch_signal(signal);
            }
        }
        event
    }

    /// Reads from a file descriptor, reporting job status changes while waiting
    /// if [`notifies_job_status`](Self::notifies_job_status) is true.
    ///
    /// When [`notifies_job_status`](Self::notifies_job_status) is false, this
    /// function delegates directly to [`Read::read`]. When true, it enables the
    /// internal disposition for `SIGCHLD`, polls and reports status changes of
    /// owned jobs in `self.jobs` before blocking and whenever `SIGCHLD` arrives
    /// while waiting for `fd`, and writes reports via
    /// [`report_job_status_changes`](Self::report_job_status_changes) without
    /// re-printing any prompt.
    ///
    /// As with [`read_or_wait_for_signals`](Self::read_or_wait_for_signals),
    /// `S`'s [`Read::read`] implementation must be cancel-safe to avoid losing
    /// input when a signal arrives first.
    pub async fn read_with_notify(&mut self, fd: Fd, buffer: &mut [u8]) -> Result<usize, Errno>
    where
        S: Read + SignalSystem + Wait + WaitForSignals + WriteAll,
    {
        if !self.notifies_job_status() {
            return self.system.read(fd, buffer).await;
        }

        self.traps
            .enable_internal_disposition_for_sigchld(&self.system)
            .await
            .ok();
        self.report_other_job_status_changes().await;

        loop {
            match self.read_or_wait_for_signals(fd, buffer).await {
                ReadEvent::Read(result) => return result,
                ReadEvent::Signals(signals) => {
                    if signals.contains(&S::SIGCHLD) {
                        self.report_other_job_status_changes().await;
                    }
                }
            }
        }
    }

    async fn report_other_job_status_changes(&mut self)
    where
        S: Signals + Wait + WriteAll,
    {
        // Re-poll after each write: writing to stderr can block while a
        // concurrent signal waiter consumes another job's SIGCHLD.
        while {
            self.update_other_job_statuses(None);
            self.report_job_status_changes().await
        } {}
    }

    /// Returns signals that have been caught.
    ///
    /// This function is similar to
    /// [`wait_for_signals`](Self::wait_for_signals) but does not wait for
    /// signals to be caught. Instead, it only checks if any signals have been
    /// caught but not yet consumed in the system. If no signals have been
    /// caught, it returns `None`.
    ///
    /// Before the function returns, it passes the results to
    /// [`TrapSet::catch_signal`] so the trap set can remember the signals
    /// caught to be handled later.
    pub fn poll_signals(&mut self) -> Option<Rc<SignalList>>
    where
        S: WaitForSignals + Select,
    {
        fn poll<S: WaitForSignals + Select>(system: &S) -> Option<Rc<SignalList>> {
            let mut future = pin!(system.wait_for_signals());
            let mut context = Context::from_waker(Waker::noop());

            // Check if the result is ready before peeking the system
            if let Poll::Ready(signals) = future.as_mut().poll(&mut context) {
                return Some(signals);
            }

            // Peek to handle any pending signals
            system.peek();

            // Check again if the result is ready after peeking
            if let Poll::Ready(signals) = future.poll(&mut context) {
                return Some(signals);
            }

            None
        }

        let signals = poll(&self.system);
        if let Some(signals) = &signals {
            for signal in signals.iter().copied() {
                self.traps.catch_signal(signal);
            }
        }
        signals
    }

    /// Whether error messages should be printed in color
    ///
    /// This function decides whether messages printed to the standard error
    /// should contain ANSI color escape sequences. The result is true only if
    /// the standard error is a terminal.
    ///
    /// The current implementation simply checks if the standard error is a
    /// terminal. This will be changed in the future to support user
    /// configuration.
    #[must_use]
    fn should_print_error_in_color(&self) -> bool
    where
        S: Isatty,
    {
        // TODO Enable color depending on user config (force/auto/never)
        // TODO Check if the terminal really supports color (needs terminfo)
        self.system.isatty(Fd::STDERR)
    }

    /// Returns a file descriptor to the controlling terminal.
    ///
    /// This function returns `self.tty` if it is `Some` FD. Otherwise, it
    /// opens `/dev/tty` and saves the new FD to `self.tty` before returning it.
    pub async fn get_tty(&mut self) -> Result<Fd, Errno>
    where
        S: Open + Dup + Close,
    {
        if let Some(fd) = self.tty {
            return Ok(fd);
        }

        let first_fd = {
            // POSIX.1-2024 Job control specifications are written in the
            // assumption that a job-control shell may not have a control
            // terminal. The shell should not make an arbitrary terminal its
            // control terminal, so we open /dev/tty with NoCtty.
            let mut result = self
                .system
                .open(
                    c"/dev/tty",
                    OfdAccess::ReadWrite,
                    OpenFlag::CloseOnExec | OpenFlag::NoCtty,
                    Mode::empty(),
                )
                .await;
            if result == Err(Errno::EINVAL) {
                // However, some systems do not support NoCtty. In that case,
                // we open /dev/tty without NoCtty.
                result = self
                    .system
                    .open(
                        c"/dev/tty",
                        OfdAccess::ReadWrite,
                        OpenFlag::CloseOnExec.into(),
                        Mode::empty(),
                    )
                    .await;
            }
            result?
        };

        let final_fd = io::move_fd_internal(&self.system, first_fd);
        self.tty = final_fd.ok();
        final_fd
    }

    /// Ensures the shell is in the foreground.
    ///
    /// If the current process belongs to the same process group as the session
    /// leader, this function forces the current process to be in the foreground
    /// by calling [`job::tcsetpgrp_with_block`]. Otherwise, this function
    /// suspends the process until it is resumed in the foreground by another
    /// job-controlling process (see [`job::tcsetpgrp_without_block`]).
    ///
    /// This function returns an error if the process does not have a controlling
    /// terminal, that is, [`get_tty`](Self::get_tty) returns `Err(_)`.
    ///
    /// # Note on POSIX conformance
    ///
    /// This function implements part of the initialization of the job-control
    /// shell. POSIX says that the shell should bring itself into the foreground
    /// only if it is started as the controlling process (that is, the session
    /// leader) for the terminal session. However, this function also brings the
    /// shell into the foreground if the shell is in the same process group as
    /// the session leader because it is unlikely that there is another
    /// job-controlling process that can bring the shell into the foreground.
    pub async fn ensure_foreground(&mut self) -> Result<(), Errno>
    where
        S: Open + Dup + Close + GetPid + RunBlocking + RunUnblocking + TcSetPgrp,
    {
        let fd = self.get_tty().await?;

        if self.system.getsid(Pid(0)) == Ok(self.main_pgid) {
            job::tcsetpgrp_with_block(&self.system, fd, self.main_pgid).await
        } else {
            job::tcsetpgrp_without_block(&self.system, fd, self.main_pgid).await
        }
    }

    /// Runs a task in a new child process.
    ///
    /// This function creates a new child process and runs the given
    /// `child_task` in it. The `shared_data` is passed to the child task as an
    /// argument and also returned to the caller. The signature of this method
    /// is analogous to [`Fork::run_in_child_process`] but the child task
    /// receives a clone of the current `Env` instead of the inner `Concurrent`
    /// instance.
    ///
    /// You should generally use [`Subshell`](crate::subshell::Subshell) instead
    /// of this method to create a subshell, so that the environment can
    /// condition the state of the child process before it starts running.
    pub fn run_in_child_process<D, F>(
        &mut self,
        shared_data: D,
        child_task: F,
    ) -> (Result<Pid, Errno>, D)
    where
        S: Fork + 'static,
        D: Clone + 'static,
        F: AsyncFnOnce(Self, D) + 'static,
    {
        let state = ForkEnvState::extract_from_env(self);

        let (pid_or_error, (state, shared_data)) = self.system.run_in_child_process(
            (state, shared_data),
            |child_system, (state, shared_data): (ForkEnvState<S>, D)| async move {
                let child_env = state.into_env_with_system(child_system);
                child_task(child_env, shared_data).await
            },
        );

        state.restore_into_env(self);

        (pid_or_error, shared_data)
    }

    /// Waits for a subshell to terminate, suspend, or resume.
    ///
    /// This function waits for a subshell to change its execution state. The
    /// `target` parameter specifies which child to wait for:
    ///
    /// - `-1`: any child
    /// - `0`: any child in the same process group as the current process
    /// - `pid`: the child whose process ID is `pid`
    /// - `-pgid`: any child in the process group whose process group ID is `pgid`
    ///
    /// When [`self.system.wait`](Wait::wait) returned a new state of the
    /// target, it is sent to `self.jobs` ([`JobList::update_status`]) before
    /// being returned from this function.
    ///
    /// If there is no matching target, this function returns
    /// `Err(Errno::ECHILD)`.
    ///
    /// If the target subshell is not job-controlled, you may want to use
    /// [`wait_for_subshell_to_finish`](Self::wait_for_subshell_to_finish)
    /// instead.
    pub async fn wait_for_subshell(&mut self, target: Pid) -> Result<(Pid, ProcessState), Errno>
    where
        S: SignalSystem + WaitForSignals + Wait,
    {
        // We need to set the internal disposition before calling `wait` so we don't
        // miss any `SIGCHLD` that may arrive between `wait` and `wait_for_signal`.
        self.traps
            .enable_internal_disposition_for_sigchld(&self.system)
            .await?;

        loop {
            if let Some((pid, state)) = self.system.wait(target)? {
                self.jobs.update_status(pid, state);
                return Ok((pid, state));
            }
            self.wait_for_signal(S::SIGCHLD).await;
        }
    }

    /// Wait for a subshell to terminate or suspend.
    ///
    /// This function is similar to
    /// [`wait_for_subshell`](Self::wait_for_subshell), but returns only when
    /// the target is finished (either exited or killed by a signal) or
    /// suspended.
    pub async fn wait_for_subshell_to_halt(
        &mut self,
        target: Pid,
    ) -> Result<(Pid, ProcessResult), Errno>
    where
        S: SignalSystem + WaitForSignals + Wait,
    {
        loop {
            let (pid, state) = self.wait_for_subshell(target).await?;
            if let ProcessState::Halted(result) = state {
                return Ok((pid, result));
            }
        }
    }

    /// Waits for a subshell to terminate or suspend, reporting job status
    /// changes while waiting if
    /// [`notifies_job_status`](Self::notifies_job_status) is true.
    ///
    /// When [`notifies_job_status`](Self::notifies_job_status) is false, this
    /// function delegates directly to
    /// [`wait_for_subshell_to_halt`](Self::wait_for_subshell_to_halt). When
    /// true, status changes of other owned jobs in `self.jobs` (excluding
    /// `target` when `target` specifies a process or process group) are polled
    /// and reported via
    /// [`report_job_status_changes`](Self::report_job_status_changes) while
    /// waiting.
    pub async fn wait_for_subshell_to_halt_with_notify(
        &mut self,
        target: Pid,
    ) -> Result<(Pid, ProcessResult), Errno>
    where
        S: SignalSystem + WaitForSignals + Wait + WriteAll,
    {
        if !self.notifies_job_status() {
            return self.wait_for_subshell_to_halt(target).await;
        }

        self.traps
            .enable_internal_disposition_for_sigchld(&self.system)
            .await?;

        let excluded_pid = if target.0 > 0 {
            Some(target)
        } else if target.0 < -1 {
            Some(-target)
        } else {
            None
        };

        loop {
            // Check `target` first so a missing target returns ECHILD even when
            // other background jobs exist.
            let mut halted = None;
            while let Some((pid, state)) = self.system.wait(target)? {
                self.jobs.update_status(pid, state);
                if let ProcessState::Halted(result) = state {
                    halted = Some((pid, result));
                    break;
                }
            }

            if excluded_pid.is_some() {
                self.update_other_job_statuses(excluded_pid);
            }
            let reported = self.report_job_status_changes_except(excluded_pid).await;

            if let Some(result) = halted {
                return Ok(result);
            }
            // Re-poll after writing a report: writing to stderr can block while
            // a concurrent signal waiter consumes `target`'s SIGCHLD.
            if reported {
                continue;
            }

            self.wait_for_signal(S::SIGCHLD).await;
        }
    }

    /// Wait for a subshell to terminate.
    ///
    /// This function is similar to
    /// [`wait_for_subshell`](Self::wait_for_subshell), but returns only when
    /// the target is finished (either exited or killed by a signal).
    ///
    /// Returns the process ID of the awaited process and its exit status.
    pub async fn wait_for_subshell_to_finish(
        &mut self,
        target: Pid,
    ) -> Result<(Pid, ExitStatus), Errno>
    where
        S: SignalSystem + WaitForSignals + Wait,
    {
        loop {
            let (pid, result) = self.wait_for_subshell_to_halt(target).await?;
            if !result.is_stopped() {
                return Ok((pid, result.into()));
            }
        }
    }

    /// Applies all job status updates to jobs in `self.jobs`.
    ///
    /// This function calls [`self.system.wait`](Wait::wait) repeatedly until
    /// all status updates available are applied to `self.jobs`
    /// ([`JobList::update_status`]).
    ///
    /// Note that updates of subshells that are not managed in `self.jobs` are
    /// lost when you call this function.
    pub fn update_all_subshell_statuses(&mut self)
    where
        S: Wait,
    {
        while let Ok(Some((pid, state))) = self.system.wait(Pid::ALL) {
            self.jobs.update_status(pid, state);
        }
    }

    // Poll only owned alive jobs in `self.jobs` instead of `wait(Pid::ALL)` so
    // unmanaged subshells (such as command substitutions) are not reaped before
    // their callers wait for them.
    fn update_other_job_statuses(&mut self, excluded_pid: Option<Pid>)
    where
        S: Wait,
    {
        let Some((max_index, _)) = self.jobs.iter().next_back() else {
            return;
        };
        for index in 0..=max_index {
            while let Some(job) = self.jobs.get(index)
                && job.is_owned
                && job.state.is_alive()
                && Some(job.pid) != excluded_pid
                && let Ok(Some((pid, state))) = self.system.wait(job.pid)
            {
                self.jobs.update_status(pid, state);
            }
        }
    }

    /// Reports jobs whose status has changed since the last report.
    ///
    /// This function formats the status of every job in `self.jobs` whose
    /// [`state_changed`](job::Job::state_changed) flag is set and writes the
    /// result to the standard error. If the write succeeds, the
    /// `state_changed` flag of each reported job is cleared via
    /// [`JobRefMut::state_reported`](job::JobRefMut::state_reported).
    ///
    /// Returns `true` if one or more jobs were reported and successfully
    /// written, or `false` if there were no jobs to report or the write failed.
    ///
    /// This function does not check shell options such as [`Interactive`] or
    /// [`Monitor`]; the caller is responsible for deciding whether reporting
    /// should occur.
    pub async fn report_job_status_changes(&mut self) -> bool
    where
        S: Signals + WriteAll,
    {
        self.report_job_status_changes_except(None).await
    }

    async fn report_job_status_changes_except(&mut self, excluded_pid: Option<Pid>) -> bool
    where
        S: Signals + WriteAll,
    {
        let mut accumulator = job::fmt::Accumulator::new();
        accumulator.current_job_index = self.jobs.current_job();
        accumulator.previous_job_index = self.jobs.previous_job();
        self.jobs
            .iter()
            .filter(|(_, job)| job.state_changed && Some(job.pid) != excluded_pid)
            .for_each(|(index, job)| accumulator.add(index, job, &self.system));

        if accumulator.indices_reported.is_empty() {
            return false;
        }

        if self
            .system
            .write_all(Fd::STDERR, accumulator.print.as_bytes())
            .await
            .is_ok()
        {
            for index in accumulator.indices_reported {
                self.jobs.get_mut(index).unwrap().state_reported();
            }
            true
        } else {
            false
        }
    }

    /// Tests whether the current environment is an interactive shell.
    ///
    /// This function returns true if and only if:
    ///
    /// - the [`Interactive`] option is `On` in `self.options`, and
    /// - the current context is not in a subshell (no `Frame::Subshell` in `self.stack`).
    #[must_use]
    pub fn is_interactive(&self) -> bool {
        self.options.get(Interactive) == On && !self.stack.contains(&Frame::Subshell)
    }

    /// Tests whether the shell is performing job control.
    ///
    /// This function returns true if and only if:
    ///
    /// - the [`Monitor`] option is `On` in `self.options`, and
    /// - the current context is not in a subshell (no `Frame::Subshell` in `self.stack`).
    #[must_use]
    pub fn controls_jobs(&self) -> bool {
        self.options.get(Monitor) == On && !self.stack.contains(&Frame::Subshell)
    }

    /// Tests whether the shell should immediately report job status changes.
    ///
    /// This function returns true if and only if:
    ///
    /// - the [`Interactive`], [`Monitor`], and [`Notify`] options are all `On`
    ///   in `self.options`, and
    /// - the current context is not in a subshell (no `Frame::Subshell` in
    ///   `self.stack`).
    #[must_use]
    pub fn notifies_job_status(&self) -> bool {
        [Interactive, Monitor, Notify]
            .into_iter()
            .all(|option| self.options.get(option) == On)
            && !self.stack.contains(&Frame::Subshell)
    }

    /// Tests whether the SIGINT trap action is the default.
    ///
    /// Returns `true` if and only if SIGINT has not been set to a non-default
    /// trap action.
    ///
    /// This method is useful when deciding whether a caught SIGINT should
    /// immediately interrupt the current operation by returning
    /// [`Divert::Interrupt`] in an [interactive](Self::is_interactive) shell.
    /// If this method returns `true`, there is no user-defined trap for SIGINT,
    /// so the shell can treat the signal as an immediate interrupt. If it
    /// returns `false`, the shell should instead defer to the user-defined trap
    /// action.
    #[must_use]
    pub fn sigint_has_default_action(&self) -> bool
    where
        S: Signals,
    {
        let state = self.traps.get_state(S::SIGINT).0;
        state.is_none_or(|state| state.action == Action::Default)
    }

    /// Get an existing variable or create a new one.
    ///
    /// This method is a thin wrapper around [`VariableSet::get_or_new`].
    /// If the [`AllExport`] option is on, the variable is
    /// [exported](VariableRefMut::export) before being returned from the
    /// method.
    ///
    /// You should prefer using this method over [`VariableSet::get_or_new`] to
    /// make sure that the [`AllExport`] option is applied.
    pub fn get_or_create_variable<N>(&mut self, name: N, scope: Scope) -> VariableRefMut<'_>
    where
        N: Into<String>,
    {
        let mut variable = self.variables.get_or_new(name, scope);
        if self.options.get(AllExport) == On {
            variable.export(true);
        }
        variable
    }

    /// Tests whether the [`ErrExit`] option is applicable in the current context.
    ///
    /// This function returns true if and only if:
    /// - the [`ErrExit`] option is on, and
    /// - the current stack has no [`Condition`] frame.
    ///
    /// [`Condition`]: Frame::Condition
    pub fn errexit_is_applicable(&self) -> bool {
        self.options.get(ErrExit) == On && !self.stack.contains(&Frame::Condition)
    }

    /// Returns a `Divert` if the shell should exit because of the [`ErrExit`]
    /// shell option.
    ///
    /// The function returns `Break(Divert::Exit(None))` if the [`errexit`
    /// option is applicable](Self::errexit_is_applicable) and the current
    /// `self.exit_status` is non-zero. Otherwise, it returns `Continue(())`.
    pub fn apply_errexit(&self) -> ControlFlow<Divert> {
        if !self.exit_status.is_successful() && self.errexit_is_applicable() {
            Break(Divert::Exit(None))
        } else {
            Continue(())
        }
    }

    /// Updates the exit status from the given result.
    ///
    /// If `result` is a `Break(divert)` where `divert.exit_status()` is `Some`
    /// exit status, this function sets `self.exit_status` to that exit status.
    pub fn apply_result(&mut self, result: crate::semantics::Result) {
        match result {
            Continue(_) => {}
            Break(divert) => {
                if let Some(exit_status) = divert.exit_status() {
                    self.exit_status = exit_status;
                }
            }
        }
    }
}

pub mod alias;
pub mod any;
pub mod builtin;
pub mod decl_util;
pub mod function;
pub mod input;
pub mod io;
pub mod job;
pub mod option;
pub mod parser;
pub mod prompt;
pub mod pwd;
pub mod semantics;
pub mod signal;
pub mod source;
pub mod stack;
pub mod subshell;
pub mod system;
pub mod test_op;
pub mod trap;
pub mod variable;
pub mod waker;

mod fork;

#[cfg(any(test, feature = "yash-executor"))]
mod executor_helper;
#[cfg(any(test, feature = "test-helper"))]
pub mod test_helper;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::MIN_INTERNAL_FD;
    use crate::job::Job;
    use crate::option::Off;
    use crate::source::Location;
    use crate::subshell::Config;
    use crate::system::Exit as _;
    use crate::system::Fcntl as _;
    use crate::system::Pipe as _;
    use crate::system::Sigset as _;
    use crate::system::r#virtual::Inode;
    use crate::system::r#virtual::PIPE_SIZE;
    use crate::system::r#virtual::Process;
    use crate::system::r#virtual::SIGCHLD;
    use crate::system::r#virtual::SIGUSR1;
    use crate::system::r#virtual::SystemState;
    use crate::test_helper::assert_stderr;
    use crate::test_helper::in_virtual_system;
    use crate::trap::Action;
    use assert_matches::assert_matches;
    use futures_executor::LocalPool;
    use futures_util::FutureExt as _;
    use std::cell::Cell;
    use std::cell::RefCell;
    use std::str::from_utf8;

    #[test]
    fn wait_for_signal_remembers_signal_in_trap_set() {
        in_virtual_system(|mut env, state| async move {
            env.traps
                .set_action(
                    &env.system,
                    SIGCHLD,
                    Action::Command("".into()),
                    Location::dummy(""),
                    false,
                )
                .await
                .unwrap();
            {
                let mut state = state.borrow_mut();
                let process = state.processes.get_mut(&env.main_pid).unwrap();
                assert_eq!(process.blocked_signals().contains(SIGCHLD), Ok(true));
                let _ = process.raise_signal(SIGCHLD);
            }
            env.wait_for_signal(SIGCHLD).await;

            let trap_state = env.traps.get_state(SIGCHLD).0.unwrap();
            assert!(trap_state.pending);
        })
    }

    fn poll_signals_env() -> (Env<Rc<Concurrent<VirtualSystem>>>, VirtualSystem) {
        let system = VirtualSystem::new();
        let mut env = Env::with_system(Rc::new(Concurrent::new(system.clone())));
        env.traps
            .set_action(
                &env.system,
                SIGCHLD,
                Action::Command("".into()),
                Location::dummy(""),
                false,
            )
            .now_or_never()
            .unwrap()
            .unwrap();
        (env, system)
    }

    #[test]
    fn poll_signals_none() {
        let mut env = poll_signals_env().0;
        let result = env.poll_signals();
        assert_eq!(result, None);
    }

    #[test]
    fn poll_signals_some() {
        let (mut env, system) = poll_signals_env();
        {
            let mut state = system.state.borrow_mut();
            let process = state.processes.get_mut(&system.process_id).unwrap();
            assert_eq!(process.blocked_signals().contains(SIGCHLD), Ok(true));
            let _ = process.raise_signal(SIGCHLD);
        }

        let result = env.poll_signals().unwrap();
        assert_eq!(result.as_slice(), [SIGCHLD]);
    }

    #[test]
    fn get_tty_opens_tty() {
        let system = VirtualSystem::new();
        let tty = Rc::new(RefCell::new(Inode::new([])));
        system
            .state
            .borrow_mut()
            .file_system
            .save("/dev/tty", Rc::clone(&tty))
            .unwrap();
        let mut env = Env::with_system(system.clone());

        let fd = env.get_tty().now_or_never().unwrap().unwrap();
        assert!(
            fd >= MIN_INTERNAL_FD,
            "get_tty returned {fd}, which should be >= {MIN_INTERNAL_FD}"
        );
        system
            .with_open_file_description(fd, |ofd| {
                assert!(Rc::ptr_eq(ofd.inode(), &tty));
                Ok(())
            })
            .unwrap();

        system.state.borrow_mut().file_system = Default::default();

        // get_tty returns cached FD
        let fd = env.get_tty().now_or_never().unwrap().unwrap();
        system
            .with_open_file_description(fd, |ofd| {
                assert!(Rc::ptr_eq(ofd.inode(), &tty));
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn run_in_child_process_runs_child_and_returns_shared_data() {
        in_virtual_system(|mut env, _state| async move {
            let parent_pid = env.system.getpid();
            let child_seen_pid = Rc::new(Cell::new(None));
            let child_seen_ppid = Rc::new(Cell::new(None));
            let child_seen_pid_2 = Rc::clone(&child_seen_pid);
            let child_seen_ppid_2 = Rc::clone(&child_seen_ppid);

            let (result, shared_data) = env.run_in_child_process(
                42_u32,
                |child_env: Env<Rc<Concurrent<VirtualSystem>>>, data| async move {
                    assert_eq!(data, 42);
                    child_seen_pid_2.set(Some(child_env.system.getpid()));
                    child_seen_ppid_2.set(Some(child_env.system.getppid()));
                    child_env.system.exit(ExitStatus(13)).await;
                },
            );

            assert_eq!(shared_data, 42);
            let child_pid = result.unwrap();
            assert_ne!(child_pid, parent_pid);
            assert_eq!(
                env.wait_for_subshell(child_pid).await,
                Ok((child_pid, ProcessState::exited(13)))
            );
            assert_eq!(child_seen_pid.get(), Some(child_pid));
            assert_eq!(child_seen_ppid.get(), Some(parent_pid));
        });
    }

    #[test]
    fn run_in_child_process_passes_clone_of_parent_env_to_child() {
        in_virtual_system(|mut env, _state| async move {
            env.arg0 = "parent-shell".to_string();
            env.exit_status = ExitStatus(5);
            env.variables
                .get_or_new("PARENT", Scope::Global)
                .assign("before", None)
                .unwrap();

            let (result, ()) = env.run_in_child_process(
                (),
                |child_env: Env<Rc<Concurrent<VirtualSystem>>>, ()| async move {
                    assert_eq!(child_env.arg0, "parent-shell");
                    assert_eq!(child_env.exit_status, ExitStatus(5));
                    assert_eq!(child_env.variables.get_scalar("PARENT"), Some("before"));
                    child_env.system.exit(ExitStatus(0)).await;
                },
            );

            let child_pid = result.unwrap();
            _ = env.wait_for_subshell(child_pid).await;
        })
    }

    #[test]
    fn run_in_child_process_restores_parent_environment() {
        in_virtual_system(|mut env, _state| async move {
            env.arg0 = "parent-shell".to_string();
            env.exit_status = ExitStatus(5);
            env.variables
                .get_or_new("PARENT", Scope::Global)
                .assign("before", None)
                .unwrap();

            let (result, ()) = env.run_in_child_process(
                (),
                |mut child_env: Env<Rc<Concurrent<VirtualSystem>>>, ()| async move {
                    child_env
                        .variables
                        .get_or_new("PARENT", Scope::Global)
                        .assign("after", None)
                        .unwrap();
                    child_env.system.exit(ExitStatus(0)).await;
                },
            );

            let child_pid = result.unwrap();
            assert_eq!(
                env.wait_for_subshell(child_pid).await,
                Ok((child_pid, ProcessState::exited(0)))
            );
            assert_eq!(env.arg0, "parent-shell");
            assert_eq!(env.exit_status, ExitStatus(5));
            assert_eq!(env.variables.get_scalar("PARENT"), Some("before"));
        });
    }

    #[test]
    fn start_and_wait_for_subshell() {
        in_virtual_system(|mut env, _state| async move {
            let (pid, _) = Config::new()
                .start(&mut env, async |env, _job_control| {
                    env.exit_status = ExitStatus(42)
                })
                .await
                .unwrap();
            let result = env.wait_for_subshell(pid).await;
            assert_eq!(result, Ok((pid, ProcessState::exited(42))));
        });
    }

    #[test]
    fn start_and_wait_for_subshell_with_job_list() {
        in_virtual_system(|mut env, _state| async move {
            let (pid, _) = Config::new()
                .start(&mut env, async |env, _job_control| {
                    env.exit_status = ExitStatus(42)
                })
                .await
                .unwrap();
            let mut job = Job::new(pid);
            job.name = "my job".to_string();
            let job_index = env.jobs.insert(job.clone());
            let result = env.wait_for_subshell(pid).await;
            assert_eq!(result, Ok((pid, ProcessState::exited(42))));
            job.state = ProcessState::exited(42);
            assert_eq!(env.jobs[job_index], job);
        });
    }

    #[test]
    fn wait_for_subshell_no_subshell() {
        let system = VirtualSystem::new();
        let mut executor = LocalPool::new();
        system.state.borrow_mut().executor = Some(Rc::new(executor.spawner()));
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        executor.run_until(async move {
            let result = env.wait_for_subshell(Pid::ALL).await;
            assert_eq!(result, Err(Errno::ECHILD));
        });
    }

    fn finish_child_process(
        state: &RefCell<SystemState>,
        system: &Rc<Concurrent<VirtualSystem>>,
        shell_pid: Pid,
        child_pid: Pid,
        exit_status: ExitStatus,
    ) {
        let mut child = Process::with_parent_and_group(shell_pid, child_pid);
        let _ = child.set_state(ProcessState::exited(exit_status));
        let mut state = state.borrow_mut();
        state.processes.insert(child_pid, child);
        let _ = state
            .processes
            .get_mut(&shell_pid)
            .unwrap()
            .raise_signal(SIGCHLD);
        drop(state);
        system.peek();
    }

    fn insert_child_process(state: &RefCell<SystemState>, shell_pid: Pid, child_pid: Pid) {
        let child = Process::with_parent_and_group(shell_pid, child_pid);
        state.borrow_mut().processes.insert(child_pid, child);
    }

    #[test]
    fn wait_for_subshell_to_halt_with_notify_reports_other_job() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        insert_child_process(&state, shell_pid, Pid(10));
        insert_child_process(&state, shell_pid, Pid(20));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "bg job".to_string();
            job
        });

        let mut cx = Context::from_waker(Waker::noop());
        let mut future = pin!(env.wait_for_subshell_to_halt_with_notify(Pid(20)));
        assert!(future.as_mut().poll(&mut cx).is_pending());

        finish_child_process(&state, &concurrent, shell_pid, Pid(10), ExitStatus::SUCCESS);
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "[1] + Done                 bg job\n");
        });

        finish_child_process(&state, &concurrent, shell_pid, Pid(20), ExitStatus(7));
        assert_eq!(
            future.poll(&mut cx),
            Poll::Ready(Ok((Pid(20), ProcessResult::Exited(ExitStatus(7)))))
        );
    }

    #[test]
    fn wait_for_subshell_to_halt_with_notify_does_not_report_target_job() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        insert_child_process(&state, shell_pid, Pid(10));
        insert_child_process(&state, shell_pid, Pid(20));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "other job".to_string();
            job
        });
        env.jobs.insert({
            let mut job = Job::new(Pid(20));
            job.name = "fg job".to_string();
            job
        });

        let mut cx = Context::from_waker(Waker::noop());
        let mut future = pin!(env.wait_for_subshell_to_halt_with_notify(Pid(20)));
        assert!(future.as_mut().poll(&mut cx).is_pending());

        finish_child_process(&state, &concurrent, shell_pid, Pid(20), ExitStatus(5));
        assert_eq!(
            future.poll(&mut cx),
            Poll::Ready(Ok((Pid(20), ProcessResult::Exited(ExitStatus(5)))))
        );
        assert_stderr(&state, |stderr| assert_eq!(stderr, ""));
    }

    #[test]
    fn wait_for_subshell_to_halt_with_notify_returns_echild_for_nonexistent_target() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let shell_pid = env.main_pid;
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        insert_child_process(&state, shell_pid, Pid(10));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.name = "bg job".to_string();
            job
        });

        let result = env
            .wait_for_subshell_to_halt_with_notify(Pid(99999))
            .now_or_never()
            .unwrap();
        assert_eq!(result, Err(Errno::ECHILD));
    }

    #[test]
    fn wait_for_subshell_to_halt_with_notify_repolls_after_blocked_report() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);

        let (err_reader, err_writer) = concurrent.pipe().unwrap();
        concurrent.dup2(err_writer, Fd::STDERR).unwrap();
        concurrent.close(err_writer).unwrap();
        concurrent
            .write_all(Fd::STDERR, &[b'x'; PIPE_SIZE])
            .now_or_never()
            .unwrap()
            .unwrap();

        insert_child_process(&state, shell_pid, Pid(10));
        insert_child_process(&state, shell_pid, Pid(20));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "bg job".to_string();
            job
        });

        let mut cx = Context::from_waker(Waker::noop());
        let mut wait_fut = pin!(env.wait_for_subshell_to_halt_with_notify(Pid(20)));
        assert!(wait_fut.as_mut().poll(&mut cx).is_pending());

        // Finishing Pid(10) starts a notification write that blocks on the full stderr pipe.
        finish_child_process(&state, &concurrent, shell_pid, Pid(10), ExitStatus::SUCCESS);
        assert!(wait_fut.as_mut().poll(&mut cx).is_pending());

        // A concurrent signal waiter (like execute_builtin's sigint_fut) consumes Pid(20)'s SIGCHLD
        // while wait_fut is still blocked writing the notification.
        {
            let mut sig_waiter = pin!(concurrent.wait_for_signals());
            assert!(sig_waiter.as_mut().poll(&mut cx).is_pending());
            finish_child_process(&state, &concurrent, shell_pid, Pid(20), ExitStatus(7));
            assert!(sig_waiter.poll(&mut cx).is_ready());
        }

        // Drain the pipe so the blocked notification write completes.
        let mut drain = [0; PIPE_SIZE];
        assert_eq!(
            concurrent.read(err_reader, &mut drain).now_or_never(),
            Some(Ok(PIPE_SIZE))
        );
        concurrent.peek();

        assert_eq!(
            wait_fut.poll(&mut cx),
            Poll::Ready(Ok((Pid(20), ProcessResult::Exited(ExitStatus(7)))))
        );
        let mut report = [0; 128];
        let count = concurrent
            .read(err_reader, &mut report)
            .now_or_never()
            .unwrap()
            .unwrap();
        assert_eq!(&report[..count], b"[1] + Done                 bg job\n");
    }

    #[test]
    fn update_all_subshell_statuses_without_subshells() {
        let mut env = Env::new_virtual();
        env.update_all_subshell_statuses();
    }

    #[test]
    fn update_all_subshell_statuses_with_subshells() {
        let system = VirtualSystem::new();
        let mut executor = futures_executor::LocalPool::new();
        system.state.borrow_mut().executor = Some(Rc::new(executor.spawner()));

        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));

        let [job_1, job_2, job_3] = executor.run_until(async {
            // Run a subshell.
            let (pid_1, _) = Config::new()
                .start(&mut env, async |env, _job_control| {
                    env.exit_status = ExitStatus(12)
                })
                .await
                .unwrap();

            // Run another subshell.
            let (pid_2, _) = Config::new()
                .start(&mut env, async |env, _job_control| {
                    env.exit_status = ExitStatus(35)
                })
                .await
                .unwrap();

            // This one will never finish.
            let (pid_3, _) = Config::new()
                .start(&mut env, async |_env, _job_control| {
                    futures_util::future::pending().await
                })
                .await
                .unwrap();

            // Yet another subshell. We don't make this into a job.
            let (_pid_4, _) = Config::new()
                .start(&mut env, async |env, _job_control| {
                    env.exit_status = ExitStatus(100)
                })
                .await
                .unwrap();

            // Create jobs.
            let job_1 = env.jobs.insert(Job::new(pid_1));
            let job_2 = env.jobs.insert(Job::new(pid_2));
            let job_3 = env.jobs.insert(Job::new(pid_3));
            [job_1, job_2, job_3]
        });

        // Let the jobs (except job_3) finish.
        executor.run_until_stalled();

        // We're not yet updated.
        assert_eq!(env.jobs[job_1].state, ProcessState::Running);
        assert_eq!(env.jobs[job_2].state, ProcessState::Running);
        assert_eq!(env.jobs[job_3].state, ProcessState::Running);

        env.update_all_subshell_statuses();

        // Now we have the results.
        // TODO assert_eq!(env.jobs[job_1].state, ProcessState::Exited(ExitStatus(12)));
        // TODO assert_eq!(env.jobs[job_2].state, ProcessState::Exited(ExitStatus(35)));
        assert_eq!(env.jobs[job_3].state, ProcessState::Running);
    }

    #[test]
    fn read_or_wait_for_signals_returns_read_result() {
        let mut env = Env::new_virtual();
        let (reader, writer) = env.system.pipe().unwrap();
        env.system
            .write_all(writer, b"a")
            .now_or_never()
            .unwrap()
            .unwrap();
        let mut buffer = [0; 1];

        let event = env
            .read_or_wait_for_signals(reader, &mut buffer)
            .now_or_never()
            .unwrap();

        assert_matches!(event, ReadEvent::Read(Ok(1)));
        assert_eq!(buffer, *b"a");
    }

    #[test]
    fn read_or_wait_for_signals_prefers_signals_and_leaves_input_unread() {
        let system = VirtualSystem::new();
        let pid = system.process_id;
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let (reader, writer) = concurrent.pipe().unwrap();
        env.traps
            .set_action(
                &env.system,
                SIGUSR1,
                Action::Command("".into()),
                Location::dummy(""),
                false,
            )
            .now_or_never()
            .unwrap()
            .unwrap();
        let mut buffer = [0; 1];
        let mut cx = Context::from_waker(Waker::noop());

        {
            let mut future = pin!(env.read_or_wait_for_signals(reader, &mut buffer));
            assert!(future.as_mut().poll(&mut cx).is_pending());
            // Both the signal and the input are ready before the next peek and poll.
            concurrent
                .write_all(writer, b"a")
                .now_or_never()
                .unwrap()
                .unwrap();
            let _ = state
                .borrow_mut()
                .processes
                .get_mut(&pid)
                .unwrap()
                .raise_signal(SIGUSR1);
            concurrent.peek();
            assert_matches!(future.poll(&mut cx), Poll::Ready(ReadEvent::Signals(signals)) => {
                assert_eq!(**signals, [SIGUSR1]);
            });
        }
        assert!(env.traps.get_state(SIGUSR1).0.unwrap().pending);
        // The FD is back in the blocking mode.
        assert_eq!(concurrent.get_and_set_nonblocking(reader, false), Ok(false));

        let event = env
            .read_or_wait_for_signals(reader, &mut buffer)
            .now_or_never()
            .unwrap();
        assert_matches!(event, ReadEvent::Read(Ok(1)));
        assert_eq!(buffer, *b"a");
    }

    #[test]
    fn read_with_notify_reports_job_status_change_while_waiting() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        let (reader, writer) = concurrent.pipe().unwrap();
        insert_child_process(&state, shell_pid, Pid(10));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "bg job".to_string();
            job
        });

        let mut buffer = [0; 4];
        let mut cx = Context::from_waker(Waker::noop());
        {
            let mut future = pin!(env.read_with_notify(reader, &mut buffer));
            assert!(future.as_mut().poll(&mut cx).is_pending());

            finish_child_process(&state, &concurrent, shell_pid, Pid(10), ExitStatus::SUCCESS);
            assert!(future.as_mut().poll(&mut cx).is_pending());
            assert_stderr(&state, |stderr| {
                assert_eq!(stderr, "[1] + Done                 bg job\n");
            });

            concurrent
                .write_all(writer, b"ok")
                .now_or_never()
                .unwrap()
                .unwrap();
            concurrent.peek();
            assert_eq!(future.poll(&mut cx), Poll::Ready(Ok(2)));
        }
        assert_eq!(&buffer[..2], b"ok");
    }

    #[test]
    fn read_with_notify_reports_already_changed_job_before_blocking() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        let (reader, _writer) = env.system.pipe().unwrap();
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state = ProcessState::exited(0);
            job.state_changed = true;
            job.name = "already done".to_string();
            job
        });

        let mut buffer = [0; 4];
        let mut cx = Context::from_waker(Waker::noop());
        let mut future = pin!(env.read_with_notify(reader, &mut buffer));
        assert!(future.as_mut().poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "[1] + Done                 already done\n");
        });
    }

    #[test]
    fn read_with_notify_does_not_report_when_notify_is_off() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        let (reader, _writer) = concurrent.pipe().unwrap();
        insert_child_process(&state, shell_pid, Pid(10));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "bg job".to_string();
            job
        });

        let mut buffer = [0; 4];
        let mut cx = Context::from_waker(Waker::noop());
        let mut future = pin!(env.read_with_notify(reader, &mut buffer));
        assert!(future.as_mut().poll(&mut cx).is_pending());

        finish_child_process(&state, &concurrent, shell_pid, Pid(10), ExitStatus::SUCCESS);
        assert!(future.poll(&mut cx).is_pending());
        assert_stderr(&state, |stderr| assert_eq!(stderr, ""));
    }

    #[test]
    fn read_with_notify_does_not_reap_unmanaged_subshell() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        let (reader, writer) = concurrent.pipe().unwrap();
        insert_child_process(&state, shell_pid, Pid(10));
        insert_child_process(&state, shell_pid, Pid(20));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "bg job".to_string();
            job
        });

        let mut buffer = [0; 4];
        let mut cx = Context::from_waker(Waker::noop());
        {
            let mut future = pin!(env.read_with_notify(reader, &mut buffer));
            assert!(future.as_mut().poll(&mut cx).is_pending());

            finish_child_process(&state, &concurrent, shell_pid, Pid(20), ExitStatus(42));
            finish_child_process(&state, &concurrent, shell_pid, Pid(10), ExitStatus::SUCCESS);
            assert!(future.as_mut().poll(&mut cx).is_pending());
            assert_stderr(&state, |stderr| {
                assert_eq!(stderr, "[1] + Done                 bg job\n");
            });

            concurrent
                .write_all(writer, b"x")
                .now_or_never()
                .unwrap()
                .unwrap();
            concurrent.peek();
            assert_eq!(future.poll(&mut cx), Poll::Ready(Ok(1)));
        }

        let result = env
            .wait_for_subshell_to_halt(Pid(20))
            .now_or_never()
            .unwrap();
        assert_eq!(result, Ok((Pid(20), ProcessResult::Exited(ExitStatus(42)))));
    }

    #[test]
    fn read_with_notify_repolls_jobs_after_blocked_report() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);

        let (err_reader, err_writer) = concurrent.pipe().unwrap();
        concurrent.dup2(err_writer, Fd::STDERR).unwrap();
        concurrent.close(err_writer).unwrap();
        concurrent
            .write_all(Fd::STDERR, &[b'x'; PIPE_SIZE])
            .now_or_never()
            .unwrap()
            .unwrap();

        let (in_reader, _in_writer) = concurrent.pipe().unwrap();
        insert_child_process(&state, shell_pid, Pid(10));
        insert_child_process(&state, shell_pid, Pid(11));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "job 1".to_string();
            job
        });
        let job2_index = env.jobs.insert({
            let mut job = Job::new(Pid(11));
            job.state_changed = false;
            job.name = "job 2".to_string();
            job
        });

        let mut buffer = [0; 4];
        let mut cx = Context::from_waker(Waker::noop());
        {
            let mut read_fut = pin!(env.read_with_notify(in_reader, &mut buffer));
            assert!(read_fut.as_mut().poll(&mut cx).is_pending());

            // Finishing Pid(10) starts a notification write that blocks on the full stderr pipe.
            finish_child_process(&state, &concurrent, shell_pid, Pid(10), ExitStatus::SUCCESS);
            assert!(read_fut.as_mut().poll(&mut cx).is_pending());

            // A concurrent signal waiter consumes Pid(11)'s SIGCHLD while the write is blocked.
            {
                let mut sig_waiter = pin!(concurrent.wait_for_signals());
                assert!(sig_waiter.as_mut().poll(&mut cx).is_pending());
                finish_child_process(&state, &concurrent, shell_pid, Pid(11), ExitStatus::SUCCESS);
                assert!(sig_waiter.poll(&mut cx).is_ready());
            }

            // Drain the pipe so the blocked write completes, then poll read_fut again.
            let mut drain = [0; PIPE_SIZE];
            assert_eq!(
                concurrent.read(err_reader, &mut drain).now_or_never(),
                Some(Ok(PIPE_SIZE))
            );
            concurrent.peek();
            assert!(read_fut.as_mut().poll(&mut cx).is_pending());
        }

        let mut reports = [0; 256];
        let count = concurrent
            .read(err_reader, &mut reports)
            .now_or_never()
            .unwrap()
            .unwrap();
        let reports = from_utf8(&reports[..count]).unwrap();
        assert_eq!(
            reports,
            "[1] + Done                 job 1\n[2] - Done                 job 2\n"
        );
        assert!(!env.jobs[job2_index].state_changed);
    }

    #[test]
    fn report_job_status_changes_returns_false_when_no_jobs_changed() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state_changed = false;
            job.name = "sleep 1".to_string();
            job
        });

        let reported = env.report_job_status_changes().now_or_never().unwrap();
        assert!(!reported);
        assert_stderr(&state, |stderr| assert_eq!(stderr, ""));
    }

    #[test]
    fn report_job_status_changes_prints_and_clears_flags() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let index = env.jobs.insert({
            let mut job = Job::new(Pid(10));
            job.state = ProcessState::exited(0);
            job.state_changed = true;
            job.name = "echo ok".to_string();
            job
        });

        let reported = env.report_job_status_changes().now_or_never().unwrap();
        assert!(reported);
        assert!(!env.jobs[index].state_changed);
        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "[1] + Done                 echo ok\n");
        });
    }

    #[test]
    fn notifies_job_status_conditions() {
        let mut env = Env::new_virtual();
        assert!(!env.notifies_job_status());

        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        assert!(env.notifies_job_status());

        for option in [Interactive, Monitor, Notify] {
            env.options.set(option, Off);
            assert!(!env.notifies_job_status(), "{option:?} off");
            env.options.set(option, On);
        }

        let env = env.push_frame(Frame::Subshell);
        assert!(!env.notifies_job_status());
    }

    #[test]
    fn get_or_create_variable_with_all_export_off() {
        let mut env = Env::new_virtual();
        let mut a = env.get_or_create_variable("a", Scope::Global);
        assert!(!a.is_exported);
        a.export(true);
        let a = env.get_or_create_variable("a", Scope::Global);
        assert!(a.is_exported);
    }

    #[test]
    fn get_or_create_variable_with_all_export_on() {
        let mut env = Env::new_virtual();
        env.options.set(AllExport, On);
        let mut a = env.get_or_create_variable("a", Scope::Global);
        assert!(a.is_exported);
        a.export(false);
        let a = env.get_or_create_variable("a", Scope::Global);
        assert!(a.is_exported);
    }

    #[test]
    fn errexit_on() {
        let mut env = Env::new_virtual();
        env.exit_status = ExitStatus::FAILURE;
        env.options.set(ErrExit, On);
        assert_eq!(env.apply_errexit(), Break(Divert::Exit(None)));
    }

    #[test]
    fn errexit_with_zero_exit_status() {
        let mut env = Env::new_virtual();
        env.options.set(ErrExit, On);
        assert_eq!(env.apply_errexit(), Continue(()));
    }

    #[test]
    fn errexit_in_condition() {
        let mut env = Env::new_virtual();
        env.exit_status = ExitStatus::FAILURE;
        env.options.set(ErrExit, On);
        let env = env.push_frame(Frame::Condition);
        assert_eq!(env.apply_errexit(), Continue(()));
    }

    #[test]
    fn errexit_off() {
        let mut env = Env::new_virtual();
        env.exit_status = ExitStatus::FAILURE;
        assert_eq!(env.apply_errexit(), Continue(()));
    }

    #[test]
    fn apply_result_with_continue() {
        let mut env = Env::new_virtual();
        env.apply_result(Continue(()));
        assert_eq!(env.exit_status, ExitStatus::default());
    }

    #[test]
    fn apply_result_with_divert_without_exit_status() {
        let mut env = Env::new_virtual();
        env.apply_result(Break(Divert::Exit(None)));
        assert_eq!(env.exit_status, ExitStatus::default());
    }

    #[test]
    fn apply_result_with_divert_with_exit_status() {
        let mut env = Env::new_virtual();
        env.apply_result(Break(Divert::Exit(Some(ExitStatus(67)))));
        assert_eq!(env.exit_status, ExitStatus(67));
    }
}
