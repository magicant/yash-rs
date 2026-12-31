# Changelog

All notable changes to `yash-prompt` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the major version is `0`, Cargo's [SemVer compatibility
guidelines](https://doc.rust-lang.org/cargo/reference/semver.html#change-categories)
apply: in a `0.y.z` version, a breaking change bumps the minor version `y`, and
a backward-compatible change bumps the patch version `z`.

Terminology: A _public dependency_ is one that’s exposed through this crate’s
public API (e.g., re-exported types).
A _private dependency_ is used internally and not visible to downstream users.

## [0.18.0] - Unreleased

### Changed

- Public dependency versions:
    - yash-env 0.18.0 → 0.19.0
    - yash-syntax 0.26.0 → 0.27.0

## [0.17.0] - 2026-12-27

### Changed

- Public dependency versions:
    - yash-env 0.17.0 → 0.18.0
    - yash-syntax 0.25.0 → 0.26.0

## [0.16.0] - 2026-09-06

### Changed

- Public dependency versions:
    - yash-env 0.16.0 → 0.17.0
    - yash-syntax 0.24.0 → 0.25.0

## [0.15.0] - 2026-07-31

### Changed

- Public dependency versions:
    - yash-env 0.15.3 → 0.16.0
    - yash-syntax 0.23.0 → 0.24.0

## [0.14.0] - 2026-07-09

### Changed

- Public dependency versions:
    - yash-env 0.15.0 → 0.15.3
    - yash-syntax 0.22.0 → 0.23.0

## [0.13.0] - 2026-06-11

### Changed

- Public dependency versions:
    - Rust 1.87.0 → 1.96.0
    - yash-env 0.14.0 → 0.15.0
    - yash-syntax 0.21.0 → 0.22.0

## [0.12.0] - 2026-05-23

### Changed

- The implementation of `yash_env::input::Input` for `Prompter` now requires the
  trait bound `S: yash_env::system::concurrency::WriteAll` instead of
  `S: yash_env::system::Fcntl + yash_env::system::Write`.
- Public dependency versions:
    - yash-env 0.13.0 → 0.14.0
    - yash-syntax 0.20.0 → 0.21.0

## [0.11.0] - 2026-04-29

### Changed

- Revised some panic messages to be more informative.
- Public dependency versions:
    - yash-env 0.12.0 → 0.13.0
- Private dependency versions:
    - yash-syntax 0.19.0 → 0.20.0

## [0.10.0] - 2026-02-04

### Changed

- Public dependency versions:
    - yash-env 0.11.0 → 0.12.0
- Private dependency versions:
    - yash-syntax 0.18.0 → 0.19.0

## [0.9.0] - 2026-01-16

### Changed

- Public dependency versions:
    - Rust 1.86.0 → 1.87.0
    - yash-env 0.10.0 → 0.11.0
- Private dependency versions:
    - yash-syntax 0.17.0 → 0.18.0
- Every type and function now takes a type parameter representing the required
  system interface due to the introduction of the type parameter to `Env` in
  the `yash-env` crate.

## [0.8.0] - 2025-11-26

### Added

- `ExpandText`: Declares the function type for text expansion in prompts.

### Changed

- `expand_posix` now requires an `ExpandText` function injected through the
  environment's `any` storage to perform text expansion.
- Public dependency versions:
    - yash-env 0.9.2 → 0.10.0
- yash-syntax is now a private dependency.
- Private dependency versions:
    - yash-syntax 0.16.0 → 0.17.0

### Removed

- Private dependencies:
    - yash-semantics 0.11.0

## [0.7.1] - 2025-11-07

### Changed

- Public dependency versions:
    - yash-env 0.9.0 → 0.9.2
- Private dependency versions:
    - yash-semantics 0.10.0 → 0.11.0

## [0.7.0] - 2025-10-13

### Changed

- Public dependency versions:
    - yash-syntax 0.15.2 → 0.16.0
    - yash-env 0.8.1 → 0.9.0
- Private dependency versions:
    - yash-semantics 0.9.0 → 0.10.0

## [0.6.1] - 2025-09-23

### Changed

- Public dependency versions:
    - yash-env 0.8.0 → 0.8.1
    - yash-syntax 0.15.0 → 0.15.2
- Private dependency versions:
    - yash-semantics 0.8.0 → 0.9.0

## [0.6.0] - 2025-05-11

### Changed

- Public dependency versions:
    - yash-env 0.7.0 → 0.8.0
    - yash-syntax 0.14.0 → 0.15.0
- Private dependency versions:
    - yash-semantics 0.7.0 → 0.8.0

## [0.5.0] - 2025-04-26

### Changed

- Public dependency versions:
    - Rust 1.85.0 → 1.86.0
    - yash-env 0.6.0 → 0.7.0
- Private dependency versions:
    - yash-semantics 0.6.0 → 0.7.0

## [0.4.0] - 2025-03-23

### Changed

- Public dependency versions:
    - Rust 1.82.0 → 1.85.0
    - yash-env 0.5.0 → 0.6.0
    - yash-syntax 0.13.0 → 0.14.0
- Private dependency versions:
    - yash-semantics 0.5.0 → 0.6.0

## [0.3.0] - 2024-12-14

### Changed

- Public dependency versions:
    - Rust 1.79.0 → 1.82.0
    - yash-env 0.4.0 → 0.5.0
    - yash-syntax 0.12.0 → 0.13.0
- Private dependency versions:
    - futures-util 0.3.28 → 0.3.31
    - yash-semantics 0.4.0 → 0.5.0

## [0.2.0] - 2024-09-29

### Changed

- `impl yash_syntax::input::Input for Prompter` now conforms to the new
  definition of the `next_line` method.
- Public dependency versions:
    - Rust 1.77.0 → 1.79.0
    - yash-env 0.2.0 → 0.4.0
    - yash-syntax 0.10.0 → 0.12.0
- Private dependency versions:
    - yash-semantics 0.3.0 → 0.4.0

### Removed

- The type parameter constraint `T: 'a` is removed from the declaration of
  `Prompter<'a, 'b, T>`.
- The redundant lifetime constraint `T: 'a` is removed from the implementation
  of `yash_syntax::input::Input` for `Prompter<'a, 'b, T>`.
- Private dependencies:
    - async-trait 0.1.73

## [0.1.0] - 2024-07-13

### Added

- Initial implementation of the `yash-prompt` crate

[0.18.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.18.0
[0.17.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.17.0
[0.16.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.16.0
[0.15.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.15.0
[0.14.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.14.0
[0.13.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.13.0
[0.12.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.12.0
[0.11.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.11.0
[0.10.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.10.0
[0.9.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.9.0
[0.8.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.8.0
[0.7.1]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.7.1
[0.7.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.7.0
[0.6.1]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.6.1
[0.6.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.6.0
[0.5.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.5.0
[0.4.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.4.0
[0.3.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.3.0
[0.2.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.2.0
[0.1.0]: https://github.com/magicant/yash-rs/releases/tag/yash-prompt-0.1.0
