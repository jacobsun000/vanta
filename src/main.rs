use clap::Parser as ClapParser;
use std::fs;

mod frontend;
mod ir;

use frontend::lexer::Lexer;
use frontend::parser::Parser;

use crate::ir::generator::Generator;

#[derive(ClapParser, Debug)]
#[command(name = "my-compiler")]
#[command(about = "A simple compiler written in Rust", long_about = None)]
struct Args {
    input: String,
}

fn main() {
    let args = Args::parse();
    let source = fs::read_to_string(&args.input).expect("Failed to read source file");
    let tokens = Lexer::new(&source).tokenize();
    let ast = Parser::new(tokens).parse();
    let function = ast.functions.first().unwrap();
    let ir = Generator::new().gen_function(function);
    println!("\n--- IR Code (Linear) ---");
    println!("{}:", ir.name);
    for instr in ir.instrs {
        println!("{}", instr);
    }
}
