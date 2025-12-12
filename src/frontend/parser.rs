use crate::common::BinaryOp;
use crate::frontend::ast::{Expr, Function, Program, Stmt};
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
        self.expect(Token::Colon);
        let return_type = self.consume_ident();
        self.expect(Token::LBrace);
        let body = self.parse_block();
        Function {
            name,
            return_type,
            body,
        }
    }

    fn parse_block(&mut self) -> Stmt {
        let mut stmts = Vec::new();
        while *self.peek() != Token::RBrace && *self.peek() != Token::Eof {
            stmts.push(self.parse_stmt());
        }
        self.expect(Token::RBrace);
        Stmt::Block(stmts)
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
        match self.advance() {
            Token::LBrace => self.parse_block(),
            Token::Let => {
                let name = self.consume_ident();
                self.expect(Token::Colon);
                let ty = self.consume_ident();
                self.expect(Token::Assign);
                let value = self.parse_expr();
                self.expect(Token::Semi);
                Stmt::Let { name, ty, value }
            }
            Token::Return => {
                let expr = self.parse_expr();
                self.expect(Token::Semi);
                Stmt::Return(expr)
            }
            Token::If => {
                self.expect(Token::LParen);
                let cond = self.parse_expr();
                self.expect(Token::RParen);
                let then_body = Box::new(self.parse_stmt());
                if *self.peek() == Token::Else {
                    self.advance(); // consume 'else'
                    Stmt::If {
                        cond,
                        then_body,
                        else_body: Some(Box::new(self.parse_stmt())),
                    }
                } else {
                    Stmt::If {
                        cond,
                        then_body,
                        else_body: None,
                    }
                }
            }
            Token::For => {
                self.expect(Token::LParen);
                let iter = self.parse_expr();
                self.expect(Token::In);
                let range = self.parse_expr();
                self.expect(Token::RParen);
                let body = Box::new(self.parse_stmt());
                Stmt::For { iter, range, body }
            }
            Token::While => {
                self.expect(Token::LParen);
                let cond = self.parse_expr();
                self.expect(Token::RParen);
                let body = Box::new(self.parse_stmt());
                Stmt::While { cond, body }
            }
            Token::Break => {
                self.expect(Token::Semi);
                Stmt::Break
            }
            Token::Continue => {
                self.expect(Token::Semi);
                Stmt::Continue
            }
            Token::Ident(name) => {
                let name = name.clone();
                self.expect(Token::Assign);
                let value = self.parse_expr();
                self.expect(Token::Semi);
                Stmt::Assign { name, value }
            }
            _ => panic!("Unexpected token in statement: {:?}", self.peek()),
        }
    }

    fn parse_expr(&mut self) -> Expr {
        let left = self.parse_primary();
        match self.peek() {
            Token::Add => self.build_binary_op(left, BinaryOp::Add),
            Token::Min => self.build_binary_op(left, BinaryOp::Sub),
            Token::Mul => self.build_binary_op(left, BinaryOp::Mul),
            Token::Div => self.build_binary_op(left, BinaryOp::Div),
            Token::Lt => self.build_binary_op(left, BinaryOp::Lt),
            Token::Le => self.build_binary_op(left, BinaryOp::Le),
            Token::Ne => self.build_binary_op(left, BinaryOp::Ne),
            Token::Eq => self.build_binary_op(left, BinaryOp::Eq),
            Token::Gt => self.build_binary_op(left, BinaryOp::Gt),
            Token::Ge => self.build_binary_op(left, BinaryOp::Ge),
            Token::Mod => self.build_binary_op(left, BinaryOp::Mod),
            Token::DotDot => self.build_range_expr(left),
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

    fn build_binary_op(&mut self, left: Expr, op: BinaryOp) -> Expr {
        self.advance(); // consume the operator
        let right = self.parse_primary();
        Expr::BinaryOp {
            left: Box::new(left),
            op,
            right: Box::new(right),
        }
    }

    fn build_range_expr(&mut self, start: Expr) -> Expr {
        self.advance();
        let end = self.parse_primary();
        Expr::Range {
            start: Box::new(start),
            end: Box::new(end),
        }
    }
}
