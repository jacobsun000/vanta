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
    Mut,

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
    LBracket, // [
    RBracket, // ]

    // Logical
    And,    // &&
    Or,     // ||
    Not,    // !

    // Bitwise
    BitAnd, // &
    BitOr,  // |
    BitXor, // ^
    BitNot, // ~
    Shl,    // <<
    Shr,    // >>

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
            '[' => Token::LBracket,
            ']' => Token::RBracket,
            '+' => Token::Add,
            '*' => Token::Mul,
            '/' => {
                if self.peek() == Some('/') {
                    self.consume_while(|c| c != '\n');
                    return self.next_token();
                } else {
                    Token::Div
                }
            }
            ':' => Token::Colon,
            ';' => Token::Semi,
            ',' => Token::Comma,
            '%' => Token::Mod,
            '.' => self.match_next('.', Token::DotDot, Token::Dot),
            '-' => self.match_next('>', Token::Arrow, Token::Min),
            '=' => self.match_next('=', Token::Eq, Token::Assign),
            '<' => {
                let inner = self.match_next('<', Token::Shl, Token::Lt);
                self.match_next('=', Token::Le, inner)
            }
            '>' => {
                let inner = self.match_next('>', Token::Shr, Token::Gt);
                self.match_next('=', Token::Ge, inner)
            }
            '!' => self.match_next('=', Token::Ne, Token::Not),
            '&' => self.match_next('&', Token::And, Token::BitAnd),
            '|' => self.match_next('|', Token::Or, Token::BitOr),
            '^' => Token::BitXor,
            '~' => Token::BitNot,
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut ident = String::new();
                ident.push(c);
                ident.push_str(&self.consume_while(|ch| ch.is_ascii_alphanumeric() || ch == '_'));
                match ident.as_str() {
                    "fn" => Token::Fn,
                    "let" => Token::Let,
                    "mut" => Token::Mut,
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
                let mut number_str = String::new();
                number_str.push(c);

                // Check for binary literal (0b prefix)
                if c == '0' && self.peek() == Some('b') {
                    self.advance(); // consume 'b'
                    number_str.clear(); // Clear '0'
                    number_str.push_str(&self.consume_while(|ch| ch == '0' || ch == '1'));
                    Token::Integer(i32::from_str_radix(&number_str, 2).unwrap())
                }
                // Check for hexadecimal literal (0x prefix)
                else if c == '0' && self.peek() == Some('x') {
                    self.advance(); // consume 'x'
                    number_str.clear(); // Clear '0'
                    number_str.push_str(&self.consume_while(|ch| ch.is_ascii_hexdigit()));
                    Token::Integer(i32::from_str_radix(&number_str, 16).unwrap())
                }
                // Otherwise, parse as decimal
                else {
                    number_str.push_str(&self.consume_while(|ch| ch.is_ascii_digit()));
                    Token::Integer(number_str.parse().unwrap())
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_empty() {
        let tokens = Lexer::tokenize("");
        assert_eq!(tokens, vec![Token::Eof]);
    }

    #[test]
    fn test_tokenize_whitespace() {
        let tokens = Lexer::tokenize("   \t\n  ");
        assert_eq!(tokens, vec![Token::Eof]);
    }

    #[test]
    fn test_tokenize_keywords() {
        let tokens = Lexer::tokenize("fn let if else for while in return continue break");
        assert_eq!(
            tokens,
            vec![
                Token::Fn,
                Token::Let,
                Token::If,
                Token::Else,
                Token::For,
                Token::While,
                Token::In,
                Token::Return,
                Token::Continue,
                Token::Break,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_identifiers() {
        let tokens = Lexer::tokenize("foo bar baz_123 _underscore CamelCase");
        assert_eq!(
            tokens,
            vec![
                Token::Ident("foo".to_string()),
                Token::Ident("bar".to_string()),
                Token::Ident("baz_123".to_string()),
                Token::Ident("_underscore".to_string()),
                Token::Ident("CamelCase".to_string()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_integers() {
        let tokens = Lexer::tokenize("0 42 123 9999");
        assert_eq!(
            tokens,
            vec![
                Token::Integer(0),
                Token::Integer(42),
                Token::Integer(123),
                Token::Integer(9999),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_single_char_symbols() {
        let tokens = Lexer::tokenize("( ) { } + - * / % : ; ,");
        assert_eq!(
            tokens,
            vec![
                Token::LParen,
                Token::RParen,
                Token::LBrace,
                Token::RBrace,
                Token::Add,
                Token::Min,
                Token::Mul,
                Token::Div,
                Token::Mod,
                Token::Colon,
                Token::Semi,
                Token::Comma,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_two_char_symbols() {
        let tokens = Lexer::tokenize("== != <= >= .. ->");
        assert_eq!(
            tokens,
            vec![
                Token::Eq,
                Token::Ne,
                Token::Le,
                Token::Ge,
                Token::DotDot,
                Token::Arrow,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_mixed_symbols() {
        let tokens = Lexer::tokenize("= == < <= > >=");
        assert_eq!(
            tokens,
            vec![
                Token::Assign,
                Token::Eq,
                Token::Lt,
                Token::Le,
                Token::Gt,
                Token::Ge,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_function_declaration() {
        let tokens = Lexer::tokenize("fn add(x: i32, y: i32) -> i32 { }");
        assert_eq!(
            tokens,
            vec![
                Token::Fn,
                Token::Ident("add".to_string()),
                Token::LParen,
                Token::Ident("x".to_string()),
                Token::Colon,
                Token::Ident("i32".to_string()),
                Token::Comma,
                Token::Ident("y".to_string()),
                Token::Colon,
                Token::Ident("i32".to_string()),
                Token::RParen,
                Token::Arrow,
                Token::Ident("i32".to_string()),
                Token::LBrace,
                Token::RBrace,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_let_statement() {
        let tokens = Lexer::tokenize("let x: i32 = 42;");
        assert_eq!(
            tokens,
            vec![
                Token::Let,
                Token::Ident("x".to_string()),
                Token::Colon,
                Token::Ident("i32".to_string()),
                Token::Assign,
                Token::Integer(42),
                Token::Semi,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_if_statement() {
        let tokens = Lexer::tokenize("if x < 10 { } else { }");
        assert_eq!(
            tokens,
            vec![
                Token::If,
                Token::Ident("x".to_string()),
                Token::Lt,
                Token::Integer(10),
                Token::LBrace,
                Token::RBrace,
                Token::Else,
                Token::LBrace,
                Token::RBrace,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_while_loop() {
        let tokens = Lexer::tokenize("while x != 0 { }");
        assert_eq!(
            tokens,
            vec![
                Token::While,
                Token::Ident("x".to_string()),
                Token::Ne,
                Token::Integer(0),
                Token::LBrace,
                Token::RBrace,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_for_loop() {
        let tokens = Lexer::tokenize("for i in 0..10 { }");
        assert_eq!(
            tokens,
            vec![
                Token::For,
                Token::Ident("i".to_string()),
                Token::In,
                Token::Integer(0),
                Token::DotDot,
                Token::Integer(10),
                Token::LBrace,
                Token::RBrace,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_expression() {
        let tokens = Lexer::tokenize("x + y * 2 - z / 4");
        assert_eq!(
            tokens,
            vec![
                Token::Ident("x".to_string()),
                Token::Add,
                Token::Ident("y".to_string()),
                Token::Mul,
                Token::Integer(2),
                Token::Min,
                Token::Ident("z".to_string()),
                Token::Div,
                Token::Integer(4),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_comparison() {
        let tokens = Lexer::tokenize("a == b c >= d");
        assert_eq!(
            tokens,
            vec![
                Token::Ident("a".to_string()),
                Token::Eq,
                Token::Ident("b".to_string()),
                Token::Ident("c".to_string()),
                Token::Ge,
                Token::Ident("d".to_string()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_return_statement() {
        let tokens = Lexer::tokenize("return x + 1;");
        assert_eq!(
            tokens,
            vec![
                Token::Return,
                Token::Ident("x".to_string()),
                Token::Add,
                Token::Integer(1),
                Token::Semi,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_break_continue() {
        let tokens = Lexer::tokenize("break; continue;");
        assert_eq!(
            tokens,
            vec![Token::Break, Token::Semi, Token::Continue, Token::Semi, Token::Eof]
        );
    }

    #[test]
    fn test_tokenize_modulo() {
        let tokens = Lexer::tokenize("x % 10");
        assert_eq!(
            tokens,
            vec![
                Token::Ident("x".to_string()),
                Token::Mod,
                Token::Integer(10),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_tokenize_no_spaces() {
        let tokens = Lexer::tokenize("x+y*2");
        assert_eq!(
            tokens,
            vec![
                Token::Ident("x".to_string()),
                Token::Add,
                Token::Ident("y".to_string()),
                Token::Mul,
                Token::Integer(2),
                Token::Eof
            ]
        );
    }

    #[test]
    #[should_panic(expected = "Unexpected character")]
    fn test_tokenize_invalid_character() {
        Lexer::tokenize("@");
    }
}
