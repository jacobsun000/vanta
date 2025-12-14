# Repository Guidelines

## Project Structure & Module Organization
- `src/frontend`: lexer, parser, and AST definitions for the source language.
- `src/ir`: mid-level IR analysis, generation, and register allocation.
- `src/backend`: RISC-V codegen and assembly emission.
- `src/common`: shared utilities/types.
- `main.rs`: CLI entry that wires the pipeline.
- `hello.ox`: sample program; `run.sh` runs the full compile → assemble → QEMU flow.

## Build, Test, and Development Commands
- Format and lint before pushes:
  - `cargo fmt` and `cargo clippy -- -D warnings`
- Build/debug locally:
  - `cargo build` or `cargo run -- -o <out.s> <file.ox>`
- End-to-end sample run (requires RISC-V toolchain + QEMU):
  - `./run.sh`
- Release builds for perf checks:
  - `cargo build --release`

## Coding Style & Naming Conventions
- Rust defaults: 4-space indent, `rustfmt` enforced. Keep imports ordered by `rustfmt`.
- Names: modules/files `snake_case`; types/enums/traits `CamelCase`; functions/vars `snake_case`; constants `SCREAMING_SNAKE_CASE`.
- Prefer small functions per pipeline stage (lex/parse → IR → backend); keep side effects contained.
- Avoid unchecked `unwrap()` in user-facing paths; use `Result` with clear error messages.

## Testing Guidelines
- Unit tests live alongside modules with `#[cfg(test)]` in `src/frontend`, `src/ir`, and `src/backend`; add integration tests under `tests/` when flows span stages.
- Name tests after behavior (`parses_for_loops`, `allocates_spilled_regs`).
- Run `cargo test` locally; for backend-sensitive work, also run `./run.sh` to catch regressions in generated assembly.

## Commit & Pull Request Guidelines
- Follow the existing Conventional-Commit-style prefixes (`feat:`, `fix:`, `chore:`, `refact:`). Scope if helpful (`feat(parser): ...`).
- Commits should be scoped and buildable (`cargo fmt` + `cargo clippy` + `cargo test`).
- PRs: summarize intent and key changes, link issues, and note testing (`cargo test`, `./run.sh`). Include before/after behavior notes or snippets of generated assembly when relevant.

## Toolchain & Environment
- Requires Rust 2024 toolchain. For full runs, install `riscv64-linux-gnu-gcc` and `qemu-riscv64`.
- Keep generated artifacts out of version control; the repo already ignores assembly outputs.
