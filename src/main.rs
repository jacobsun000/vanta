use clap::Parser;
use std::fs;

mod frontend;
mod ir;

use frontend::lexer::Lexer;

#[derive(Parser, Debug)]
#[command(name = "my-compiler")]
#[command(about = "A simple compiler written in Rust", long_about = None)]
struct Args {
    input: String,
}

fn main() {
    let args = Args::parse();
    let source = fs::read_to_string(&args.input).expect("Failed to read source file");
    let tokens = Lexer::new(&source).tokenize();
    println!("{:#?}", tokens);
}
