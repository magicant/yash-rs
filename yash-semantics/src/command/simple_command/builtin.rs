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

//! Simple command semantics for built-ins

use super::perform_assignments;
use crate::Handle as _;
use crate::Runtime;
use crate::command::search::{Availability, resolve_builtin};
use crate::redir::RedirGuard;
use crate::xtrace::XTrace;
use crate::xtrace::print;
use crate::xtrace::trace_fields;
use either::Either;
use futures_util::future::{Either as SelectResult, select};
use std::ops::ControlFlow::{Break, Continue};
use std::pin::pin;
use yash_env::Env;
use yash_env::builtin::Builtin;
use yash_env::io::print_error;
use yash_env::semantics::Divert;
use yash_env::semantics::ExitStatus;
use yash_env::semantics::Field;
use yash_env::semantics::Result;
use yash_env::stack::Builtin as FrameBuiltin;
use yash_env::variable::Context;
use yash_syntax::syntax::Assign;
use yash_syntax::syntax::Redir;

pub async fn execute_builtin<S: Runtime + 'static>(
    env: &mut Env<S>,
    builtin: Builtin<S>,
    availability: Availability,
    assigns: &[Assign],
    mut fields: Vec<Field>,
    redirs: &[Redir],
) -> Result {
    use yash_env::builtin::Type::*;

    let mut xtrace = XTrace::from_options(&env.options);
    trace_fields(xtrace.as_mut(), &fields);

    let env = &mut RedirGuard::new(env);
    if let Err(e) = env.perform_redirs(redirs, xtrace.as_mut()).await {
        e.handle(env).await?;
        return match builtin.r#type {
            Special => Break(Divert::Interrupt(None)),
            Mandatory | Elective | Extension | Substitutive => Continue(()),
        };
    };

    let result = 'result: {
        let is_special = builtin.r#type == Special;
        let (mut env, export) = if is_special {
            (Either::Left(&mut *env), false)
        } else {
            (Either::Right(env.push_context(Context::Volatile)), true)
        };
        let env = match &mut env {
            Either::Left(e) => &mut ***e,
            Either::Right(e) => &mut **e,
        };
        perform_assignments(env, assigns, export, xtrace.as_mut()).await?;

        print(env, xtrace).await;

        let name = fields.remove(0);
        if let Err(error) = resolve_builtin(env, &name.value, builtin.r#type, availability) {
            print_error(
                env,
                format!("cannot execute built-in utility {:?}", name.value).into(),
                error.to_string().into(),
                &name.origin,
            )
            .await;
            break 'result error.exit_status().into();
        }

        let env = &mut env.push_frame(FrameBuiltin { name, is_special }.into());

        let interruptible = !builtin.handles_signals_internally
            && env.is_interactive()
            && env.sigint_has_default_action();
        if !interruptible {
            break 'result (builtin.execute)(env, fields).await;
        }

        // If the built-in is interruptible, we need to wait for either the built-in to finish or
        // SIGINT to be received. To do so, we run two futures concurrently, one for the built-in
        // and one for waiting for SIGINT, and wait for either of them to complete.
        // Waiting for SIGINT is effectively equivalent to `env.wait_for_signal(S::SIGINT).await`,
        // but it's not possible because `env` is borrowed by the future for the built-in. Instead,
        // we mock the behavior by calling `system.wait_for_signals().await` and
        // `env.traps.catch_signal()` manually. Note that we need to call `env.traps.catch_signal()`
        // for all signals received while waiting, not just SIGINT, because otherwise they would be
        // lost and never handled.
        let mut caught = Vec::new();
        let system = env.system.clone();
        let result = {
            let builtin_fut = (builtin.execute)(env, fields);
            let sigint_fut = pin!(async {
                loop {
                    let signals = system.wait_for_signals().await;
                    caught.extend(signals.iter().copied());
                    if signals.contains(&S::SIGINT) {
                        return;
                    }
                }
            });

            // Poll `sigint_fut` first: on the initial poll it creates a fresh
            // signal waiter and returns Pending so `builtin_fut` starts
            // immediately, while on subsequent wakeups a ready SIGINT
            // interrupts before `builtin_fut` (e.g. `read_with_notify`) can
            // ignore non-SIGCHLD signals and consume ready input.
            match select(sigint_fut, builtin_fut).await {
                SelectResult::Left(((), _builtin_fut)) => None,
                SelectResult::Right((result, _sigint_fut)) => Some(result),
            }
        };

        for signal in caught {
            env.traps.catch_signal(signal);
        }

        match result {
            Some(result) => result,
            None => return Break(Divert::Interrupt(Some(ExitStatus::from(S::SIGINT)))),
        }
    };

    if result.should_retain_redirs() {
        env.preserve_redirs();
    }
    env.exit_status = result.exit_status();
    result.divert()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command as _;
    use crate::tests::echo_builtin;
    use crate::tests::local_builtin;
    use crate::tests::return_builtin;
    use assert_matches::assert_matches;
    use futures_util::FutureExt as _;
    use futures_util::poll;
    use std::cell::RefCell;
    use std::pin::Pin;
    use std::rc::Rc;
    use std::str::from_utf8;
    use std::task::{Context, Poll, Waker};
    use yash_env::VirtualSystem;
    use yash_env::builtin::Type::{Elective, Extension, Mandatory, Special, Substitutive};
    use yash_env::io::Fd;
    use yash_env::option::Interactive;
    use yash_env::option::Monitor;
    use yash_env::option::Notify;
    use yash_env::option::Portable;
    use yash_env::option::State::On;
    use yash_env::semantics::ExitStatus;
    use yash_env::stack::Frame;
    use yash_env::system::Close as _;
    use yash_env::system::Concurrent;
    use yash_env::system::Dup as _;
    use yash_env::system::Errno;
    use yash_env::system::Mode;
    use yash_env::system::Pipe as _;
    use yash_env::system::Read as _;
    use yash_env::system::SendSignal as _;
    use yash_env::system::Signals as _;
    use yash_env::system::concurrency::Select as _;
    use yash_env::system::concurrency::WriteAll as _;
    use yash_env::system::r#virtual::FileBody;
    use yash_env::system::r#virtual::Inode;
    use yash_env::system::r#virtual::SIGINT;
    use yash_env::test_helper::assert_stderr;
    use yash_env::test_helper::assert_stdout;
    use yash_env::test_helper::in_virtual_system;
    use yash_env::variable::Scope::Global;
    use yash_env::variable::Value;
    use yash_syntax::syntax;

    #[test]
    fn simple_command_returns_exit_status_from_builtin_without_divert() {
        let mut env = Env::new_virtual();
        env.builtins.insert("return", return_builtin());
        let command: syntax::SimpleCommand = "return -n 93".parse().unwrap();
        let result = command.execute(&mut env).now_or_never().unwrap();
        assert_eq!(result, Continue(()));
        assert_eq!(env.exit_status, ExitStatus(93));
    }

    #[test]
    fn simple_command_returns_exit_status_from_builtin_with_divert() {
        let mut env = Env::new_virtual();
        env.builtins.insert(
            "foo",
            Builtin::new(Special, |_env, _args| {
                Box::pin(std::future::ready({
                    yash_env::builtin::Result::with_exit_status_and_divert(
                        ExitStatus(37),
                        Break(Divert::Return(None)),
                    )
                }))
            }),
        );
        let command: syntax::SimpleCommand = "foo".parse().unwrap();
        let result = command.execute(&mut env).now_or_never().unwrap();
        assert_eq!(result, Break(Divert::Return(None)));
        assert_eq!(env.exit_status, ExitStatus(37));
    }

    #[test]
    fn simple_command_applies_redirections_to_builtin() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.builtins.insert("echo", echo_builtin());
        let command: syntax::SimpleCommand = "echo hello >/tmp/file".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();

        let file = state.borrow().file_system.get("/tmp/file").unwrap();
        let file = file.borrow();
        assert_matches!(&file.body, FileBody::Regular { content, .. } => {
            assert_eq!(from_utf8(content), Ok("hello\n"));
        });
    }

    #[test]
    fn simple_command_by_default_reverts_redirections_to_builtin() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.builtins.insert("echo", echo_builtin());
        let command: syntax::SimpleCommand = "echo hello >/tmp/file".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();
        let command: syntax::SimpleCommand = "echo world".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();

        assert_stdout(&state, |stdout| assert_eq!(stdout, "world\n"));
    }

    #[test]
    fn simple_command_retains_redirections_to_builtin_if_requested() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.builtins.insert("echo", echo_builtin());
        env.builtins.insert(
            "exec",
            Builtin::new(Mandatory, |_env, _args| {
                Box::pin(async {
                    let mut result = yash_env::builtin::Result::default();
                    result.retain_redirs();
                    result
                })
            }),
        );
        let command: syntax::SimpleCommand = "exec >/tmp/file".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();
        let command: syntax::SimpleCommand = "echo hello".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();

        let file = state.borrow().file_system.get("/tmp/file").unwrap();
        let file = file.borrow();
        assert_matches!(&file.body, FileBody::Regular { content, .. } => {
            assert_eq!(from_utf8(content), Ok("hello\n"));
        });
    }

    #[test]
    fn simple_command_skips_running_builtin_on_redirection_error() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.builtins.insert("echo", echo_builtin());
        let command: syntax::SimpleCommand = "echo X </no/such/file >/tmp/file".parse().unwrap();

        let result = command.execute(&mut env).now_or_never().unwrap();
        assert_eq!(result, Continue(()));
        assert_eq!(env.exit_status, ExitStatus::ERROR);
        assert_eq!(
            state.borrow().file_system.get("/tmp/file"),
            Err(Errno::ENOENT)
        );
        assert_stdout(&state, |stdout| assert_eq!(stdout, ""));
    }

    #[test]
    fn special_builtin_interrupts_on_redirection_error() {
        let mut env = Env::new_virtual();
        env.builtins.insert("return", return_builtin());
        let command: syntax::SimpleCommand = "return </no/such/file".parse().unwrap();

        let result = command.execute(&mut env).now_or_never().unwrap();
        assert_eq!(result, Break(Divert::Interrupt(None)));
        assert_eq!(env.exit_status, ExitStatus::ERROR);
    }

    #[test]
    fn simple_command_assigns_permanently_for_special_builtin() {
        let mut env = Env::new_virtual();
        env.builtins.insert("return", return_builtin());
        let command: syntax::SimpleCommand = "v=42 return -n 0".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();
        let v = env.variables.get("v").unwrap();
        assert_eq!(v.value, Some(Value::scalar("42")));
        assert!(!v.is_exported);
    }

    #[test]
    fn substitutive_builtin_must_be_found_in_path_after_assignments() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        // Register `echo` as a substitutive built-in
        let mut echo_builtin = echo_builtin();
        echo_builtin.r#type = Substitutive;
        env.builtins.insert("echo", echo_builtin);
        // Prepare `/usr/bin/echo` as an external utility
        let mut content = Inode::default();
        content.body = FileBody::Regular {
            content: Vec::new(),
            is_native_executable: true,
        };
        content.permissions.set(Mode::USER_EXEC, true);
        let content = Rc::new(RefCell::new(content));
        state
            .borrow_mut()
            .file_system
            .save("/usr/bin/echo", content)
            .unwrap();
        // Set PATH to find external utilities
        env.variables
            .get_or_new("PATH", Global)
            .assign("/bin:/usr/bin:/usr/local/bin", None)
            .unwrap();

        // `echo` is found in PATH
        let command: syntax::SimpleCommand = "echo hello".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();
        assert_eq!(env.exit_status, ExitStatus::SUCCESS);

        // The assignment modifies PATH so that `echo` is not found
        let command: syntax::SimpleCommand = "PATH=/no/such/dir echo hello".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();
        assert_eq!(env.exit_status, ExitStatus::NOT_FOUND);
        assert_stderr(&state, |stderr| {
            assert!(
                stderr.contains("cannot execute built-in utility \"echo\""),
                "stderr={stderr:?}"
            );
        });
    }

    #[test]
    fn non_substitutive_builtins_must_be_run_regardless_of_path() {
        for r#type in [Special, Mandatory, Elective, Extension] {
            let mut env = Env::new_virtual();
            let mut echo_builtin = echo_builtin();
            echo_builtin.r#type = r#type;
            env.builtins.insert("echo", echo_builtin);

            let command: syntax::SimpleCommand = "echo hello".parse().unwrap();
            _ = command.execute(&mut env).now_or_never().unwrap();
            assert_eq!(env.exit_status, ExitStatus::SUCCESS);
        }
    }

    #[test]
    fn unavailable_builtin_is_rejected_without_execution() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let mut echo_builtin = echo_builtin();
        echo_builtin.r#type = Elective;

        let result = execute_builtin(
            &mut env,
            echo_builtin,
            Availability::NotPortable,
            &[],
            Field::dummies(["echo", "hello"]),
            &[],
        )
        .now_or_never()
        .unwrap();

        assert_eq!(result, Continue(()));
        assert_eq!(env.exit_status, ExitStatus::NOEXEC);
        assert_stdout(&state, |stdout| assert_eq!(stdout, ""));
        assert_stderr(&state, |stderr| {
            assert!(
                stderr.contains("cannot execute built-in utility \"echo\""),
                "stderr={stderr:?}"
            );
        });
    }

    #[test]
    fn elective_and_extension_builtins_are_rejected_under_portable_option() {
        for r#type in [Elective, Extension] {
            let system = VirtualSystem::new();
            let state = Rc::clone(&system.state);
            let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
            env.options.set(Portable, On);
            let mut echo_builtin = echo_builtin();
            echo_builtin.r#type = r#type;
            env.builtins.insert("echo", echo_builtin);

            let command: syntax::SimpleCommand = "echo hello".parse().unwrap();
            _ = command.execute(&mut env).now_or_never().unwrap();

            assert_eq!(env.exit_status, ExitStatus::NOEXEC, "type={type:?}");
            assert_stdout(&state, |stdout| assert_eq!(stdout, "", "type={type:?}"));
            assert_stderr(&state, |stderr| {
                assert!(
                    stderr.contains("cannot execute built-in utility \"echo\""),
                    "type={type:?} stderr={stderr:?}"
                );
            });
        }
    }

    #[test]
    fn posix_builtins_are_not_rejected_under_portable_option() {
        for (r#type, name) in [(Special, "."), (Mandatory, "alias")] {
            let mut env = Env::new_virtual();
            env.options.set(Portable, On);
            let mut echo_builtin = echo_builtin();
            echo_builtin.r#type = r#type;
            env.builtins.insert(name, echo_builtin);

            let command: syntax::SimpleCommand = name.parse().unwrap();
            _ = command.execute(&mut env).now_or_never().unwrap();

            assert_eq!(env.exit_status, ExitStatus::SUCCESS, "type={type:?}");
        }
    }

    #[test]
    fn simple_command_assigns_temporarily_for_regular_builtin() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.builtins.insert("local", local_builtin());
        let command: syntax::SimpleCommand = "v=42 local v".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();
        assert_eq!(env.variables.get("v"), None);
        assert_stdout(&state, |stdout| assert_eq!(stdout, "v=42\n"));
    }

    #[test]
    fn simple_command_pushes_stack_frame_for_builtin() {
        fn builtin_main(
            env: &mut Env<Rc<Concurrent<VirtualSystem>>>,
            _args: Vec<Field>,
        ) -> Pin<Box<dyn Future<Output = yash_env::builtin::Result> + '_>> {
            Box::pin(async {
                assert_matches!(&env.stack[..], [Frame::Builtin(builtin)] => {
                    assert_eq!(builtin.name.value, "builtin");
                    assert!(!builtin.is_special);
                });
                Default::default()
            })
        }
        fn special_main(
            env: &mut Env<Rc<Concurrent<VirtualSystem>>>,
            _args: Vec<Field>,
        ) -> Pin<Box<dyn Future<Output = yash_env::builtin::Result> + '_>> {
            Box::pin(async {
                assert_matches!(&env.stack[..], [Frame::Builtin(builtin)] => {
                    assert_eq!(builtin.name.value, "special");
                    assert!(builtin.is_special);
                });
                Default::default()
            })
        }

        let mut env = Env::new_virtual();
        env.builtins
            .insert("builtin", Builtin::new(Mandatory, builtin_main));
        env.builtins
            .insert("special", Builtin::new(Special, special_main));
        let command: syntax::SimpleCommand = "builtin".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();
        let command: syntax::SimpleCommand = "special".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();
        assert_eq!(env.stack[..], []);
    }

    #[test]
    fn sigint_interrupts_builtin_by_default_if_interactive() {
        in_virtual_system(|mut env, state| async move {
            let system = VirtualSystem {
                process_id: env.main_pid,
                state,
            };

            env.options.set(Interactive, On);
            env.traps
                .enable_internal_dispositions_for_terminators(&env.system)
                .await
                .unwrap();
            env.builtins.insert(
                "foo",
                Builtin::new(Mandatory, |_env, _args| Box::pin(std::future::pending())),
            );

            let command: syntax::SimpleCommand = "foo".parse().unwrap();
            let mut execute_fut = pin!(command.execute(&mut env));
            assert_eq!(poll!(execute_fut.as_mut()), std::task::Poll::Pending);

            system.raise(VirtualSystem::SIGINT).await.unwrap();
            let result = execute_fut.await;
            assert_eq!(
                result,
                Break(Divert::Interrupt(Some(ExitStatus::from(SIGINT))))
            );
        })
    }

    #[test]
    fn sigint_not_checked_when_handles_signals_internally_is_true() {
        in_virtual_system(|mut env, state| async move {
            let system = VirtualSystem {
                process_id: env.main_pid,
                state,
            };

            env.options.set(Interactive, On);
            env.traps
                .enable_internal_dispositions_for_terminators(&env.system)
                .await
                .unwrap();
            let mut builtin =
                Builtin::new(Mandatory, |_env, _args| Box::pin(std::future::pending()));
            builtin.handles_signals_internally = true;
            env.builtins.insert("foo", builtin);

            let command: syntax::SimpleCommand = "foo".parse().unwrap();
            let mut execute_fut = pin!(command.execute(&mut env));
            assert_eq!(poll!(execute_fut.as_mut()), std::task::Poll::Pending);

            system.raise(VirtualSystem::SIGINT).await.unwrap();
            assert_eq!(poll!(execute_fut.as_mut()), std::task::Poll::Pending);
        });
    }

    #[test]
    fn xtrace_for_builtin() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        env.builtins.insert("echo", echo_builtin());
        env.options.set(yash_env::option::XTrace, On);
        let command: syntax::SimpleCommand = "foo=bar echo hello >/dev/null".parse().unwrap();
        _ = command.execute(&mut env).now_or_never().unwrap();

        assert_stderr(&state, |stderr| {
            assert_eq!(stderr, "foo=bar echo hello 1>/dev/null\n");
        });
    }

    #[test]
    fn sigint_interrupts_before_ready_input_in_builtin() {
        let system = VirtualSystem::new();
        let state = Rc::clone(&system.state);
        let mut env = Env::with_system(Rc::new(Concurrent::new(system)));
        let concurrent = Rc::clone(&env.system);
        let shell_pid = env.main_pid;
        let (reader, writer) = concurrent.pipe().unwrap();
        env.system.dup2(reader, Fd::STDIN).unwrap();
        env.system.close(reader).unwrap();

        env.options.set(Interactive, On);
        env.options.set(Monitor, On);
        env.options.set(Notify, On);
        env.traps
            .enable_internal_dispositions_for_terminators(&env.system)
            .now_or_never()
            .unwrap()
            .unwrap();
        env.builtins.insert(
            "read_one",
            Builtin::new(Mandatory, |env, _args| {
                Box::pin(async move {
                    let mut buf = [0; 1];
                    _ = env.read_with_notify(Fd::STDIN, &mut buf).await;
                    yash_env::builtin::Result::default()
                })
            }),
        );

        let command: syntax::SimpleCommand = "read_one".parse().unwrap();
        let mut cx = Context::from_waker(Waker::noop());
        {
            let mut execute_fut = pin!(command.execute(&mut env));
            assert_eq!(execute_fut.as_mut().poll(&mut cx), Poll::Pending);

            concurrent
                .write_all(writer, b"a")
                .now_or_never()
                .unwrap()
                .unwrap();
            let _ = state
                .borrow_mut()
                .processes
                .get_mut(&shell_pid)
                .unwrap()
                .raise_signal(SIGINT);
            concurrent.peek();

            assert_eq!(
                execute_fut.poll(&mut cx),
                Poll::Ready(Break(Divert::Interrupt(Some(ExitStatus::from(SIGINT)))))
            );
        }

        let mut buf = [0; 1];
        let count = env
            .system
            .read(Fd::STDIN, &mut buf)
            .now_or_never()
            .unwrap()
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(buf, *b"a");
    }
}
