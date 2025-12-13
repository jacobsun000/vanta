use clap::Parser as ClapParser;
use std::fs;
use std::fs::File;
use std::io::{BufWriter, Write};

pub mod backend;
pub mod common;
pub mod frontend;
pub mod ir;

use backend::Backend;
use backend::platform::PlatformSpec;
use backend::riscv::RiscvBackend;
use frontend::lexer::Lexer;
use frontend::parser::Parser;

use crate::ir::generator::Generator;

#[derive(ClapParser, Debug)]
#[command(name = "my-compiler")]
#[command(about = "A simple compiler written in Rust", long_about = None)]
struct Args {
    input: String,

    #[arg(short, long)]
    tokens: bool,

    #[arg(short, long)]
    ast: bool,

    #[arg(short, long)]
    ir: bool,

    #[arg(short = 's', long)]
    assembly: bool,

    #[arg(short, long, default_value = "output.s")]
    output: String,
}

fn main() {
    let args = Args::parse();
    let source = fs::read_to_string(&args.input).expect("Failed to read source file");
    let platform = PlatformSpec::riscv64();

    // Tokenization
    let tokens = Lexer::tokenize(&source);
    if args.tokens {
        println!("\n--- Tokens ---");
        println!("{:?}", tokens);
    }

    // AST Generation
    let ast = Parser::parse(tokens, platform.clone());
    if args.ast {
        println!("\n--- AST ---");
        println!("{:#?}", ast);
    }

    // IR Generation
    let ir = Generator::generate(&ast, &platform);
    if args.ir {
        println!("\n--- IR ---");
        for func in &ir.functions {
            println!("{}:", func.name);
            for instr in &func.instrs {
                println!("{}", instr);
            }
        }
    }

    // Assembly Generation
    let instrs = RiscvBackend::generate(&ir, &platform);
    if args.assembly {
        println!("\n--- RiscV Code ---");
        for instr in &instrs {
            println!("{}", instr);
        }
    }

    // Output
    write_lines(&args.output, instrs).expect("Failed to write assembly file");
}

fn write_lines(path: &str, lines: Vec<String>) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);

    for line in lines {
        writeln!(writer, "{}", line)?;
    }

    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    fn compile_source(source: &str) -> Vec<String> {
        let platform = PlatformSpec::riscv64();
        let tokens = Lexer::tokenize(source);
        let ast = Parser::parse(tokens, platform.clone());
        let ir = Generator::generate(&ast, &platform);
        RiscvBackend::generate(&ir, &platform)
    }

    #[test]
    fn test_compile_simple_return() {
        let source = "fn main(): i32 { return 42; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
        // Check that assembly contains expected function label
        assert!(asm.iter().any(|line| line.contains("main:")));
    }

    #[test]
    fn test_compile_arithmetic() {
        let source = "fn main(): i32 { let x: i32 = 1 + 2; return x; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }

    #[test]
    fn test_compile_function_with_params() {
        let source = "fn add(x: i32, y: i32): i32 { return x; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
        assert!(asm.iter().any(|line| line.contains("add:")));
    }

    #[test]
    fn test_compile_if_statement() {
        let source = "fn main(): i32 { if (1 < 2) { return 1; } return 0; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }

    #[test]
    fn test_compile_while_loop() {
        let source = "fn main(): i32 { let x: i32 = 0; while (x < 10) { x = x + 1; } return x; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }

    #[test]
    fn test_compile_for_loop() {
        let source = "fn main(): i32 { for (i in 0..10) { } return 0; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }

    #[test]
    fn test_compile_function_call() {
        let source =
            "fn add(x: i32, y: i32): i32 { return x; } fn main(): i32 { return add(1, 2); }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
        assert!(asm.iter().any(|line| line.contains("add:")));
        assert!(asm.iter().any(|line| line.contains("main:")));
    }

    #[test]
    fn test_compile_multiple_variables() {
        let source =
            "fn main(): i32 { let x: i32 = 1; let y: i32 = 2; let z: i32 = x + y; return z; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }

    #[test]
    fn test_compile_comparison() {
        let source = "fn main(): i32 { let x: bool = 5 > 3; return 0; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }

    #[test]
    fn test_compile_nested_blocks() {
        let source = "fn main(): i32 { { let x: i32 = 1; } return 0; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }

    #[test]
    fn test_compile_break_continue() {
        let source = "fn main(): i32 { while (1 < 2) { break; } return 0; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }

    #[test]
    fn test_compile_multiple_functions() {
        let source =
            "fn foo(): i32 { return 1; } fn bar(): i32 { return 2; } fn main(): i32 { return 0; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
        assert!(asm.iter().any(|line| line.contains("foo:")));
        assert!(asm.iter().any(|line| line.contains("bar:")));
        assert!(asm.iter().any(|line| line.contains("main:")));
    }

    #[test]
    fn test_compile_modulo() {
        let source = "fn main(): i32 { let x: i32 = 10 % 3; return x; }";
        let asm = compile_source(source);
        assert!(!asm.is_empty());
    }
}

#[cfg(test)]
mod assembly_tests {
    use super::*;

    fn compile_to_asm(source: &str) -> Vec<String> {
        let platform = PlatformSpec::riscv64();
        let tokens = Lexer::tokenize(source);
        let ast = Parser::parse(tokens, platform.clone());
        let ir = Generator::generate(&ast, &platform);
        RiscvBackend::generate(&ir, &platform)
    }

    /// Verify that prologue saves ra and sp, and epilogue restores them in correct order
    fn verify_prologue_epilogue(asm: &[String]) -> bool {
        let mut prologue_saves_ra = false;
        let mut prologue_saves_s0 = false;
        let mut epilogue_restores_s0 = false;
        let mut epilogue_restores_ra = false;
        let mut in_prologue = false;
        let mut in_epilogue = false;

        for line in asm {
            if line.contains("# Prologue") {
                in_prologue = true;
                in_epilogue = false;
            } else if line.contains("# Epilogue") {
                in_epilogue = true;
                in_prologue = false;
            }

            if in_prologue {
                if line.contains("sd ra,") {
                    prologue_saves_ra = true;
                }
                if line.contains("sd s0,") {
                    prologue_saves_s0 = true;
                }
            } else if in_epilogue {
                if line.contains("ld s0,") {
                    epilogue_restores_s0 = true;
                }
                if line.contains("ld ra,") && epilogue_restores_s0 {
                    // ra should be restored after s0
                    epilogue_restores_ra = true;
                }
            }
        }

        prologue_saves_ra && prologue_saves_s0 && epilogue_restores_s0 && epilogue_restores_ra
    }

    /// Verify that stack pointer is balanced (same adjustments in prologue and epilogue)
    fn verify_stack_balance(asm: &[String]) -> bool {
        let mut prologue_adjustment = 0i32;
        let mut epilogue_adjustment = 0i32;
        let mut in_prologue = false;
        let mut in_epilogue = false;

        for line in asm {
            if line.contains("# Prologue") {
                in_prologue = true;
                in_epilogue = false;
            } else if line.contains("# Epilogue") {
                in_epilogue = true;
                in_prologue = false;
            }

            if line.contains("addi sp, sp, ")
                && let Some(offset_str) = line.split("addi sp, sp, ").nth(1)
                && let Ok(offset) = offset_str.trim().parse::<i32>()
            {
                if in_prologue {
                    prologue_adjustment += offset;
                } else if in_epilogue {
                    epilogue_adjustment += offset;
                }
            }
        }

        // Prologue should decrease sp (negative), epilogue should increase it back (positive)
        prologue_adjustment + epilogue_adjustment == 0
    }

    #[test]
    fn test_function_structure() {
        let source = "fn main(): i32 { return 42; }";
        let asm = compile_to_asm(source);

        // Verify complete structure
        assert!(
            asm.iter().any(|l| l.contains("main:")),
            "Missing function label"
        );
        assert!(
            verify_prologue_epilogue(&asm),
            "Prologue/epilogue structure incorrect"
        );
        assert!(verify_stack_balance(&asm), "Stack not balanced");
        assert!(
            asm.iter().any(|l| l.trim() == "ret"),
            "Missing return instruction"
        );
    }

    #[test]
    fn test_calling_convention_return_value() {
        let source = "fn main(): i32 { return 42; }";
        let asm = compile_to_asm(source);

        // Return value must be in a0 somewhere in the function
        // (RISC-V calling convention: return values go in a0)
        let main_start = asm.iter().position(|l| l.contains("main:")).unwrap();
        let main_end = asm
            .iter()
            .skip(main_start)
            .position(|l| l.trim() == "ret")
            .map(|i| main_start + i)
            .unwrap_or(asm.len());

        let main_section: Vec<_> = asm
            .iter()
            .skip(main_start)
            .take(main_end - main_start)
            .collect();

        assert!(
            main_section.iter().any(|l| l.contains("a0")),
            "Return value not moved to a0"
        );
    }

    #[test]
    fn test_calling_convention_parameters() {
        let source = "fn add(x: i32, y: i32): i32 { return x; }";
        let asm = compile_to_asm(source);

        // Parameters should be read from a0, a1
        assert!(
            asm.iter().any(|l| l.contains("a0")),
            "First parameter not from a0"
        );
    }

    #[test]
    fn test_start_section_structure() {
        let source = "fn main(): i32 { return 42; }";
        let asm = compile_to_asm(source);

        // Verify _start section structure
        let start_idx = asm.iter().position(|l| l.contains("_start:"));
        assert!(start_idx.is_some(), "_start label missing");

        let start_idx = start_idx.unwrap();

        // After _start, should: call main, move result to a0, set a7=93, ecall
        let after_start: Vec<_> = asm.iter().skip(start_idx).take(10).collect();

        assert!(
            after_start.iter().any(|l| l.contains("call main")),
            "Missing call to main"
        );
        assert!(
            after_start.iter().any(|l| l.contains("li a7, 93")),
            "Missing exit syscall number"
        );
        assert!(
            after_start.iter().any(|l| l.contains("ecall")),
            "Missing ecall"
        );
    }

    #[test]
    fn test_control_flow_structure() {
        let source = r#"
            fn main(): i32 {
                if (1 < 2) {
                    return 1;
                } else {
                    return 0;
                }
            }
        "#;
        let asm = compile_to_asm(source);

        // Should have comparison, branch, labels in correct order
        let comp_idx = asm.iter().position(|l| l.trim().starts_with("slt "));
        let branch_idx = asm
            .iter()
            .position(|l| l.trim().starts_with("bnez ") || l.trim().starts_with("beqz "));
        let label_indices: Vec<_> = asm
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains(".L") && l.contains(":"))
            .map(|(i, _)| i)
            .collect();

        assert!(comp_idx.is_some(), "Missing comparison");
        assert!(branch_idx.is_some(), "Missing branch");
        assert!(
            label_indices.len() >= 3,
            "Not enough labels for if-else-end"
        );

        // Branch should come after comparison
        assert!(
            branch_idx.unwrap() > comp_idx.unwrap(),
            "Branch before comparison"
        );
    }

    #[test]
    fn test_loop_structure() {
        let source = "fn main(): i32 { let i: i32 = 0; while (i < 10) { i = i + 1; } return i; }";
        let asm = compile_to_asm(source);

        // Should have: loop label, condition, branch, body, jump back
        let labels: Vec<_> = asm
            .iter()
            .filter(|l| l.contains(".L") && l.contains(":"))
            .collect();

        let jumps: Vec<_> = asm
            .iter()
            .filter(|l| l.trim().starts_with("j .L"))
            .collect();

        assert!(labels.len() >= 2, "Not enough labels for loop");
        assert!(!jumps.is_empty(), "Missing jump back to loop start");
    }

    #[test]
    fn test_arithmetic_correctness() {
        let source = "fn main(): i32 { return 5 + 3 * 2; }"; // Should compute 11, not 16
        let asm = compile_to_asm(source);

        // Multiplication should come before addition (verifying precedence)
        let mul_idx = asm.iter().position(|l| l.trim().starts_with("mul "));
        let add_idx = asm.iter().position(|l| l.trim().starts_with("add "));

        assert!(mul_idx.is_some() && add_idx.is_some());
        assert!(
            mul_idx.unwrap() < add_idx.unwrap(),
            "Multiplication should execute before addition"
        );
    }

    #[test]
    fn test_function_call_structure() {
        let source = "fn foo(): i32 { return 1; } fn main(): i32 { return foo(); }";
        let asm = compile_to_asm(source);

        // In main, should: call foo, result in a0, move to return
        let main_start = asm.iter().position(|l| l.contains("main:")).unwrap();
        let main_section: Vec<_> = asm.iter().skip(main_start).take(30).collect();

        assert!(
            main_section
                .iter()
                .any(|l| l.trim().starts_with("call foo")),
            "Missing call to foo"
        );
    }

    #[test]
    fn test_spill_code_generation() {
        // Program with many live variables to force spilling
        let source = r#"
            fn main(): i32 {
                let a: i32 = 1;
                let b: i32 = 2;
                let c: i32 = 3;
                let d: i32 = 4;
                let e: i32 = 5;
                let f: i32 = 6;
                let g: i32 = 7;
                let h: i32 = 8;
                return a + b + c + d + e + f + g + h;
            }
        "#;
        let asm = compile_to_asm(source);

        // Should have memory operations (load/store) for spilled values
        let has_memory_ops = asm.iter().any(|l| {
            l.trim().starts_with("sw ")
                || l.trim().starts_with("lw ")
                || l.trim().starts_with("sd ")
                || l.trim().starts_with("ld ")
        });

        assert!(
            has_memory_ops,
            "No memory operations despite many variables"
        );
    }

    #[test]
    fn test_zero_return() {
        let source = "fn main(): i32 { return 0; }";
        let asm = compile_to_asm(source);

        // Should efficiently load 0 into a0
        assert!(
            asm.iter()
                .any(|l| l.contains("a0") && (l.contains("li") || l.contains("mv"))),
            "Missing zero load to a0"
        );
    }

    #[test]
    fn test_multiple_functions_independent() {
        let source =
            "fn foo(): i32 { return 1; } fn bar(): i32 { return 2; } fn main(): i32 { return 0; }";
        let asm = compile_to_asm(source);

        // Each function should have its own prologue/epilogue
        let prologues = asm.iter().filter(|l| l.contains("# Prologue")).count();
        let epilogues = asm.iter().filter(|l| l.contains("# Epilogue")).count();

        assert_eq!(prologues, 3, "Should have 3 prologues");
        assert_eq!(epilogues, 3, "Should have 3 epilogues");
    }

    #[test]
    fn test_complex_program_correctness() {
        let source = r#"
            fn factorial(n: i32): i32 {
                let result: i32 = 1;
                let i: i32 = 1;
                while (i <= n) {
                    result = result * i;
                    i = i + 1;
                }
                return result;
            }

            fn main(): i32 {
                return factorial(5);
            }
        "#;
        let asm = compile_to_asm(source);

        // Verify structure of both functions
        assert!(asm.iter().any(|l| l.contains("factorial:")));
        assert!(asm.iter().any(|l| l.contains("main:")));

        // Main should call factorial
        let main_start = asm.iter().position(|l| l.contains("main:")).unwrap();
        let main_section: Vec<_> = asm.iter().skip(main_start).take(40).collect();
        assert!(main_section.iter().any(|l| l.contains("call factorial")));

        // factorial should have loop structure
        let fact_start = asm.iter().position(|l| l.contains("factorial:")).unwrap();
        let fact_end = asm
            .iter()
            .skip(fact_start)
            .position(|l| l.contains("main:"))
            .unwrap_or(asm.len() - fact_start);
        let fact_section: Vec<_> = asm.iter().skip(fact_start).take(fact_end).collect();

        // Should have loop elements
        assert!(
            fact_section.iter().any(|l| l.trim().starts_with("j .L")),
            "Missing loop jump in factorial"
        );
    }
}
