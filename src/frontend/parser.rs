use crate::frontend::ast::{BinaryOp, Expr, Function, Program, Stmt};
use crate::frontend::lexer::Token;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Program {
        let mut functions = Vec::new();
        while *self.peek() != Token::Eof {
            functions.push(self.parse_function());
        }
        Program { functions }
    }

    fn parse_function(&mut self) -> Function {
        self.expect(Token::Fn);
        let name = self.consume_ident();

        // TODO: Support args
        self.expect(Token::LParen);
        self.expect(Token::RParen);
        self.expect(Token::Arrow);
        let return_type = self.consume_ident();
        self.expect(Token::LBrace);

        let mut body = Vec::new();
        while *self.peek() != Token::RBrace && *self.peek() != Token::Eof {
            body.push(self.parse_stmt());
        }
        self.expect(Token::RBrace);

        Function {
            name,
            return_type,
            body: Stmt::Block(body),
        }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> &Token {
        let token = &self.tokens[self.pos];
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        token
    }

    fn expect(&mut self, expected: Token) {
        let token = self.advance();
        if token != &expected {
            panic!("Expected {:?}, found {:?}", expected, token);
        }
    }

    fn consume_ident(&mut self) -> String {
        let token = self.advance();
        if let Token::Ident(name) = token {
            name.clone()
        } else {
            panic!("Expected identifier, found {:?}", token);
        }
    }

    fn parse_stmt(&mut self) -> Stmt {
        match self.peek() {
            Token::Let => {
                self.advance();
                let name = self.consume_ident();
                self.expect(Token::Colon);
                let ty = self.consume_ident();
                self.expect(Token::Assign);
                let value = self.parse_expr();
                self.expect(Token::Semi);
                Stmt::Let { name, ty, value }
            }
            Token::Return => {
                self.advance();
                let expr = self.parse_expr();
                self.expect(Token::Semi);
                Stmt::Return(expr)
            }
            _ => panic!("Unexpected token in statement: {:?}", self.peek()),
        }
    }

    fn parse_expr(&mut self) -> Expr {
        let left = self.parse_primary();
        match self.peek() {
            Token::Plus => self.build_binary_op(left, BinaryOp::Add, true),
            Token::Minus => self.build_binary_op(left, BinaryOp::Sub, true),
            Token::Asterisk => self.build_binary_op(left, BinaryOp::Mul, true),
            Token::Slash => self.build_binary_op(left, BinaryOp::Div, true),
            Token::Exclamation => {
                self.advance();
                match self.peek() {
                    Token::Assign => self.build_binary_op(left, BinaryOp::Ne, true),
                    _ => panic!("Unexpected token after '!': {:?}", self.peek()),
                }
            }
            Token::Less => {
                self.advance();
                match self.peek() {
                    Token::Assign => self.build_binary_op(left, BinaryOp::Le, true),
                    _ => self.build_binary_op(left, BinaryOp::Lt, false),
                }
            }
            Token::Greater => {
                self.advance();
                match self.peek() {
                    Token::Assign => self.build_binary_op(left, BinaryOp::Ge, true),
                    _ => self.build_binary_op(left, BinaryOp::Gt, false),
                }
            }
            Token::Assign => {
                self.advance();
                match self.peek() {
                    Token::Assign => self.build_binary_op(left, BinaryOp::Eq, true),
                    _ => left,
                }
            }
            _ => left,
        }
    }

    fn parse_primary(&mut self) -> Expr {
        match self.advance() {
            Token::Integer(value) => Expr::Number(*value),
            Token::Ident(name) => Expr::Variable(name.clone()),
            token => panic!("Expected expression, found {:?}", token),
        }
    }

    fn build_binary_op(&mut self, left: Expr, op: BinaryOp, consume: bool) -> Expr {
        if consume {
            self.advance();
        }
        let right = self.parse_primary();
        Expr::BinaryOp {
            left: Box::new(left),
            op,
            right: Box::new(right),
        }
    }
}
