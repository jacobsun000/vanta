use crate::backend::platform::PlatformSpec;
use crate::common::BinaryOp;
use crate::common::types::{BuiltinType, parse_builtin};
use crate::frontend::ast::{Expr, Function, Param, Program, Stmt};
use crate::frontend::lexer::Token;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    platform: PlatformSpec,
}

impl Parser {
    pub fn new(tokens: Vec<Token>, platform: PlatformSpec) -> Self {
        Self {
            tokens,
            pos: 0,
            platform,
        }
    }

    pub fn parse(tokens: Vec<Token>, platform: PlatformSpec) -> Program {
        let mut parser = Parser::new(tokens, platform);
        let mut functions = Vec::new();
        while *parser.peek() != Token::Eof {
            functions.push(parser.parse_function());
        }
        Program { functions }
    }

    fn parse_function(&mut self) -> Function {
        self.expect(Token::Fn);
        let name = self.consume_ident();

        self.expect(Token::LParen);
        let params = self.parse_params();
        self.expect(Token::RParen);
        self.expect(Token::Colon);
        let return_type = self.parse_type();
        self.expect(Token::LBrace);
        let body = self.parse_block();
        Function {
            name,
            params,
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

    fn peek_n(&self, offset: usize) -> &Token {
        self.tokens
            .get(self.pos + offset)
            .unwrap_or_else(|| self.tokens.last().expect("tokens should not be empty"))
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
            Token::LBrace => {
                self.advance();
                self.parse_block()
            }
            Token::Let => {
                self.advance();
                let name = self.consume_ident();
                self.expect(Token::Colon);
                let ty = self.parse_type();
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
            Token::If => {
                self.advance();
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
                self.advance();
                self.expect(Token::LParen);
                let iter = self.parse_expr();
                self.expect(Token::In);
                let range = self.parse_expr();
                self.expect(Token::RParen);
                let body = Box::new(self.parse_stmt());
                Stmt::For { iter, range, body }
            }
            Token::While => {
                self.advance();
                self.expect(Token::LParen);
                let cond = self.parse_expr();
                self.expect(Token::RParen);
                let body = Box::new(self.parse_stmt());
                Stmt::While { cond, body }
            }
            Token::Break => {
                self.advance();
                self.expect(Token::Semi);
                Stmt::Break
            }
            Token::Continue => {
                self.advance();
                self.expect(Token::Semi);
                Stmt::Continue
            }
            Token::Ident(name) if matches!(self.peek_n(1), Token::Assign) => {
                let name = name.clone();
                self.advance(); // ident
                self.advance(); // assign
                let value = self.parse_expr();
                self.expect(Token::Semi);
                Stmt::Assign { name, value }
            }
            _ => {
                let expr = self.parse_expr();
                self.expect(Token::Semi);
                Stmt::Expr(expr)
            }
        }
    }

    fn parse_expr(&mut self) -> Expr {
        self.parse_range()
    }

    fn parse_range(&mut self) -> Expr {
        let start = self.parse_comparison();
        if *self.peek() == Token::DotDot {
            self.advance();
            let end = self.parse_comparison();
            Expr::Range {
                start: Box::new(start),
                end: Box::new(end),
            }
        } else {
            start
        }
    }

    fn parse_comparison(&mut self) -> Expr {
        let mut expr = self.parse_term();
        loop {
            let op = match self.peek() {
                Token::Lt => Some(BinaryOp::Lt),
                Token::Le => Some(BinaryOp::Le),
                Token::Ne => Some(BinaryOp::Ne),
                Token::Eq => Some(BinaryOp::Eq),
                Token::Gt => Some(BinaryOp::Gt),
                Token::Ge => Some(BinaryOp::Ge),
                _ => None,
            };

            if let Some(op) = op {
                self.advance();
                let right = self.parse_term();
                expr = Expr::BinaryOp {
                    left: Box::new(expr),
                    op,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        expr
    }

    fn parse_term(&mut self) -> Expr {
        let mut expr = self.parse_factor();
        loop {
            let op = match self.peek() {
                Token::Add => Some(BinaryOp::Add),
                Token::Min => Some(BinaryOp::Sub),
                _ => None,
            };
            if let Some(op) = op {
                self.advance();
                let right = self.parse_factor();
                expr = Expr::BinaryOp {
                    left: Box::new(expr),
                    op,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        expr
    }

    fn parse_factor(&mut self) -> Expr {
        let mut expr = self.parse_unary();
        loop {
            let op = match self.peek() {
                Token::Mul => Some(BinaryOp::Mul),
                Token::Div => Some(BinaryOp::Div),
                Token::Mod => Some(BinaryOp::Mod),
                _ => None,
            };
            if let Some(op) = op {
                self.advance();
                let right = self.parse_unary();
                expr = Expr::BinaryOp {
                    left: Box::new(expr),
                    op,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        expr
    }

    fn parse_unary(&mut self) -> Expr {
        match self.peek() {
            Token::Add => {
                self.advance();
                self.parse_unary()
            }
            Token::Min => {
                self.advance();
                let expr = self.parse_unary();
                Expr::BinaryOp {
                    left: Box::new(Expr::Number(0)),
                    op: BinaryOp::Sub,
                    right: Box::new(expr),
                }
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Expr {
        let mut expr = self.parse_primary();
        while let Token::LParen = self.peek() {
            self.advance();
            let args = self.parse_call_args();
            self.expect(Token::RParen);
            let name = match expr {
                Expr::Variable(name) => name,
                _ => panic!("Can only call functions by name"),
            };
            expr = Expr::Call { name, args };
        }
        expr
    }

    fn parse_call_args(&mut self) -> Vec<Expr> {
        let mut args = Vec::new();
        if *self.peek() == Token::RParen {
            return args;
        }

        loop {
            args.push(self.parse_expr());
            match self.peek() {
                Token::Comma => {
                    self.advance();
                }
                Token::RParen => break,
                token => panic!("Expected ',' or ')', found {:?}", token),
            }
        }
        args
    }

    fn parse_primary(&mut self) -> Expr {
        match self.advance() {
            Token::Integer(value) => Expr::Number(*value),
            Token::Ident(name) => Expr::Variable(name.clone()),
            Token::LParen => {
                let e = self.parse_expr();
                self.expect(Token::RParen);
                e
            }
            token => panic!("Expected expression, found {:?}", token),
        }
    }

    fn parse_params(&mut self) -> Vec<Param> {
        let mut params = Vec::new();
        if *self.peek() == Token::RParen {
            return params;
        }

        loop {
            let name = self.consume_ident();
            self.expect(Token::Colon);
            let ty = self.parse_type();
            params.push(Param { name, ty });
            match self.peek() {
                Token::Comma => {
                    self.advance();
                }
                Token::RParen => break,
                token => panic!("Expected ',' or ')', found {:?}", token),
            }
        }
        params
    }

    fn parse_type(&mut self) -> BuiltinType {
        let name = self.consume_ident();
        parse_builtin(&name, self.platform.word_size)
            .unwrap_or_else(|| panic!("Unknown type '{}'", name))
    }
}
