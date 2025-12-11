#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // Keywords
    Fn,
    Let,
    Return,

    // Identifiers and literals
    Ident(String),
    Integer(i32),

    // Symbols
    Plus,        // +
    Minus,       // -
    Asterisk,    // *
    Slash,       // /
    Greater,     // >
    Less,        // <
    Exclamation, // !
    Assign,      // =
    Colon,       // :
    Semi,        // ;
    Arrow,       // ->
    LParen,      // (
    RParen,      // )
    LBrace,      // {
    RBrace,      // }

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

    pub fn next_token(&mut self) -> Token {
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
            '+' => Token::Plus,
            '*' => Token::Asterisk,
            '/' => Token::Slash,
            '>' => Token::Greater,
            '<' => Token::Less,
            '!' => Token::Exclamation,
            '=' => Token::Assign,
            ':' => Token::Colon,
            ';' => Token::Semi,
            '-' => {
                if self.peek() == Some('>') {
                    self.advance();
                    Token::Arrow
                } else {
                    Token::Minus
                }
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut ident = String::new();
                ident.push(c);
                ident.push_str(&self.consume_while(|ch| ch.is_ascii_alphanumeric() || ch == '_'));
                match ident.as_str() {
                    "fn" => Token::Fn,
                    "let" => Token::Let,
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

    pub fn tokenize(&mut self) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let token = self.next_token();
            if token == Token::Eof {
                tokens.push(token);
                break;
            }
            tokens.push(token);
        }
        tokens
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
}
