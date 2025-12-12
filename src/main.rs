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
