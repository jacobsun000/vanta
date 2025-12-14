# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This is a multi-pass compiler written in Rust that translates `.ox` source files into RISC-V 64-bit assembly. The compiler implements a classic three-phase architecture: frontend (lexing/parsing), middle-end (IR generation with type checking and register allocation), and backend (RISC-V code generation).

## Build and Development Commands

```bash
# Build the compiler
cargo build

# Run the compiler on a source file
cargo run -- -o output.s input.ox

# Debug flags for inspecting compilation stages:
cargo run -- -t input.ox   # Print token stream
cargo run -- -a input.ox   # Print AST
cargo run -- -i input.ox   # Print IR
cargo run -- -s input.ox   # Print generated assembly to stdout

# Full compilation pipeline (compile -> assemble -> link -> run in QEMU)
./run.sh                    # Uses hello.ox as input

# Format and lint
cargo fmt
cargo clippy -- -D warnings

# Run tests
cargo test

# Run a specific test
cargo test test_name

# Run coverage tests
cargo llvm-cov
```

## Architecture

### Compilation Pipeline Flow

The compiler follows this execution path (`src/main.rs`):

1. **Lexer** (`frontend/lexer.rs`) → Tokens
2. **Parser** (`frontend/parser.rs`) → AST (`frontend/ast.rs`)
3. **Type Checker** (`ir/typeck.rs`) → Validates types against PlatformSpec
4. **IR Generator** (`ir/generator.rs`) → IR Program
5. **RISC-V Backend** (`backend/riscv.rs`) → Assembly strings

### Key Architecture Concepts

**Platform Abstraction**: The `PlatformSpec` (`backend/platform.rs`) encapsulates target architecture details:

- Word size and pointer type
- Type support maps (which types support which operations)
- Currently implements `riscv64()` but designed for extensibility

**Intermediate Representation**: IR uses virtual registers and simple instructions:

- Virtual registers (`Reg(usize)`) are unlimited during IR generation
- `IrBuilder` pattern used to accumulate IR instructions
- IR includes typed operations (`BinaryOp` with `BuiltinType`)
- Control flow uses labels and explicit branch/jump instructions

**Register Allocation**: Linear scan allocator (`ir/regalloc.rs`):

- Computes live ranges via `ir/analysis.rs`
- Implements "variable promotion" heuristic: small allocations (≤8 bytes) are promoted to registers
- Returns `AllocResult` with register-to-location mapping and stack frame size

**Type System**: Rich type system in `common/types.rs`:

- Builtin types: `Bool`, `Int{width, signed}`, `F32`, `F64`, `Char`
- Platform-aware type parsing (e.g., `isize` depends on word_size)
- Size calculations for memory layout

### Module Organization

```
src/
├── main.rs              # CLI driver, wires the pipeline
├── frontend/
│   ├── lexer.rs        # Tokenization
│   ├── parser.rs       # AST construction
│   └── ast.rs          # AST definitions (Expr, Stmt, Function, Program)
├── ir/
│   ├── mod.rs          # IR types (Reg, Label, Operand, Instr, IrBuilder)
│   ├── generator.rs    # AST → IR transformation
│   ├── typeck.rs       # Type checking against PlatformSpec
│   ├── analysis.rs     # Live range computation
│   └── regalloc.rs     # Linear scan register allocation
├── backend/
│   ├── mod.rs          # Backend trait, AsmBuilder helper
│   ├── platform.rs     # PlatformSpec abstraction
│   └── riscv.rs        # RISC-V code generation
└── common/
    ├── mod.rs          # BinaryOp enum
    └── types.rs        # Type system (BuiltinType, IntWidth, Signedness)
```

## Language Features

The `.ox` language supports:

- Functions with typed parameters and return values: `fn name(param: type): return_type { ... }`
- Variables with explicit types: `let name: type = value;`
- Arithmetic: `+`, `-`, `*`, `/`, `%`
- Comparisons: `==`, `!=`, `<`, `>`, `<=`, `>=`
- Control flow: `if`/`else`, `while`, `for` (with ranges), `break`, `continue`
- Function calls with arguments
- Return statements

## Common Development Patterns

**Adding a new IR instruction**:

1. Add variant to `Instr` enum in `ir/mod.rs`
2. Implement `uses()` and `defs()` methods for register tracking
3. Add `Display` implementation for debugging
4. Update generator in `ir/generator.rs`
5. Add backend codegen in `backend/riscv.rs`

**Adding a new AST node**:

1. Define in `frontend/ast.rs` (add to `Expr` or `Stmt`)
2. Update parser in `frontend/parser.rs`
3. Add IR generation logic in `ir/generator.rs`
4. Update type checker if needed in `ir/typeck.rs`

**Builder Pattern Usage**:

- Use `IrBuilder` when generating IR (`ir.emit(Instr::...)`)
- Use `AsmBuilder` when generating assembly (`asm.emit("instruction")`)
- Both have `into_vec()` to extract the final result

## Toolchain Requirements

- **Rust 2024 edition** (see `Cargo.toml`)
- **RISC-V toolchain** (for `./run.sh`):
  - `riscv64-linux-gnu-gcc` for assembling/linking
  - `qemu-riscv64` for running binaries

## Code Style

- Follow Conventional Commits: `feat:`, `fix:`, `refact:`, `chore:`
- Use `cargo fmt` before commits
- Run `cargo clippy -- -D warnings` to catch issues
- Avoid `unwrap()` in user-facing code paths; prefer `Result` with clear errors
- Keep pipeline stages decoupled and side-effect-free where possible
