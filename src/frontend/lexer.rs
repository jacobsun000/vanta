#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // Keywords
    Fn,
    Let,
    If,
    Else,
    For,
    While,
    In,
    Return,
    Continue,
    Break,

    // Identifiers and literals
    Ident(String),
    Integer(i32),

    // Symbols
    Add,    // +
    Min,    // -
    Mul,    // *
    Div,    // /
    Mod,    // %
    Lt,     // <
    Le,     // <=
    Eq,     // ==
    Ne,     // !=
    Gt,     // >
    Ge,     // >=
    Assign, // =
    Colon,  // :
    Semi,   // ;
    Dot,    // .
    Arrow,  // ->
    DotDot, // ..
    LParen, // (
    RParen, // )
    LBrace, // {
    RBrace, // }
    Comma,  // ,

    Eof,
}

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
        }
    }

    pub fn tokenize(input: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut lexer = Lexer::new(input);
        loop {
            let token = lexer.next_token();
            if token == Token::Eof {
                tokens.push(token);
                break;
            }
            tokens.push(token);
        }
        tokens
    }

    fn next_token(&mut self) -> Token {
        self.consume_while(|c| c.is_whitespace());
        let cur_char = self.advance();
        if cur_char.is_none() {
            return Token::Eof;
        }
        match cur_char.unwrap() {
            '(' => Token::LParen,
            ')' => Token::RParen,
            '{' => Token::LBrace,
            '}' => Token::RBrace,
            '+' => Token::Add,
            '*' => Token::Mul,
            '/' => Token::Div,
            ':' => Token::Colon,
            ';' => Token::Semi,
            ',' => Token::Comma,
            '%' => Token::Mod,
            '.' => self.match_next('.', Token::DotDot, Token::Dot),
            '-' => self.match_next('>', Token::Arrow, Token::Min),
            '=' => self.match_next('=', Token::Eq, Token::Assign),
            '<' => self.match_next('=', Token::Le, Token::Lt),
            '>' => self.match_next('=', Token::Ge, Token::Gt),
            '!' => self.match_next('=', Token::Ne, Token::Eof), // TODO: Not operator
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut ident = String::new();
                ident.push(c);
                ident.push_str(&self.consume_while(|ch| ch.is_ascii_alphanumeric() || ch == '_'));
                match ident.as_str() {
                    "fn" => Token::Fn,
                    "let" => Token::Let,
                    "if" => Token::If,
                    "else" => Token::Else,
                    "for" => Token::For,
                    "while" => Token::While,
                    "continue" => Token::Continue,
                    "break" => Token::Break,
                    "in" => Token::In,
                    "return" => Token::Return,
                    _ => Token::Ident(ident),
                }
            }
            c if c.is_ascii_digit() => {
                let mut number = String::new();
                number.push(c);
                number.push_str(&self.consume_while(|ch| ch.is_ascii_digit()));
                Token::Integer(number.parse().unwrap())
            }
            _ => panic!("Unexpected character: {:?}", cur_char),
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).cloned()
    }

    fn advance(&mut self) -> Option<char> {
        if let Some(c) = self.peek() {
            self.pos += 1;
            return Some(c);
        }
        None
    }

    fn consume_while<F>(&mut self, condition: F) -> String
    where
        F: Fn(char) -> bool,
    {
        let mut result = String::new();
        while let Some(c) = self.peek() {
            if condition(c) {
                result.push(c);
                self.advance();
            } else {
                break;
            }
        }
        result
    }

    fn match_next(&mut self, expected: char, two: Token, one: Token) -> Token {
        if self.peek() == Some(expected) {
            self.advance();
            two
        } else {
            one
        }
    }
}
