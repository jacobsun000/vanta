# Compiler Project

## Overview

This project is a custom compiler written in Rust that translates a simplified systems programming language (file extension `.ox`) into RISC-V 64-bit assembly. It features a complete pipeline including lexical analysis, parsing, intermediate representation (IR) generation, and backend code generation.

## Architecture

The compiler follows a classic multi-pass design:

1. **Frontend**:
    * **Lexer** (`src/frontend/lexer.rs`): Tokenizes the source code.
    * **Parser** (`src/frontend/parser.rs`): Parses tokens into an Abstract Syntax Tree (AST) defined in `src/frontend/ast.rs`.
2. **Middle-end**:
    * **IR Generator** (`src/ir/generator.rs`): Converts the AST into a simplified Intermediate Representation.
3. **Backend**:
    * **RISC-V Backend** (`src/backend/riscv.rs`): Translates IR into RISC-V assembly instructions.

## Language Features

The compiled language supports:

* Functions (e.g., `fn main() -> i32 { ... }`)
* Variables with type annotation (e.g., `let a: i32 = 10;`)
* Arithmetic operations (`+`, `-`, `*`, `/`)
* Comparison operations (`==`, `!=`, `<`, `>`)
* Return statements

## Prerequisites

To fully run the compiler and the generated code, you need:

* **Rust**: For building the compiler itself.
* **RISC-V Toolchain**:
  * `riscv64-linux-gnu-gcc`: For assembling and linking the output.
  * `qemu-riscv64`: For running the generated binary in user-mode emulation.

## Building and Running

### Basic Usage

The compiler is a CLI tool. You can run it via Cargo:

```bash
cargo run -- --help
```

To compile a specific file:

```bash
cargo run -- -o <output.s> <input.ox>
```

### Debug Flags

The compiler supports several flags to inspect the compilation stages:

* `-t`: Print the token stream.
* `-a`: Print the Abstract Syntax Tree.
* `-i`: Print the Intermediate Representation.
* `-s`: Print the generated RISC-V assembly to stdout.

### Full Pipeline (Script)

A `run.sh` script is provided to automate the pipeline (compile -> assemble -> link -> run):

```bash
./run.sh
```

*Note: This script assumes `hello.ox` as the input and requires the RISC-V toolchain to be in your PATH.*

## Development

* **Entry Point**: `src/main.rs` contains the main driver logic and CLI argument parsing.
* **AST**: Defined in `src/frontend/ast.rs`.
* **Source Structure**: Logic is modularized into `frontend`, `ir`, and `backend` directories within `src/`.
