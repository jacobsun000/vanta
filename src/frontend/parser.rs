use crate::backend::platform::PlatformSpec;
use crate::common::{BinaryOp, UnaryOp};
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
                let mut mutable = false;
                if *self.peek() == Token::Mut {
                    self.advance(); // consume 'mut'
                    mutable = true;
                }
                let name = self.consume_ident(); // consumes Token::Ident("a")
                self.expect(Token::Colon); // HERE IT SHOULD BE Token::Colon, but the error now is LParen
                let ty = self.parse_type();
                self.expect(Token::Assign);
                let value = self.parse_expr();
                self.expect(Token::Semi);
                Stmt::Let { name, mutable, ty, value }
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
            _ => { // This will now handle assignments and expression statements
                let expr = self.parse_expr(); // Parse a potential L-value or any expression
                if *self.peek() == Token::Assign {
                    self.advance(); // consume '='
                    let value = self.parse_expr();
                    self.expect(Token::Semi);
                    Stmt::Assign { target: expr, value } // Use the new Stmt::Assign structure
                } else {
                    self.expect(Token::Semi);
                    Stmt::Expr(expr)
                }
            }
        }
    }

    fn parse_expr(&mut self) -> Expr {
        self.parse_logical_or()
    }

    fn parse_logical_or(&mut self) -> Expr {
        let mut expr = self.parse_logical_and();
        while *self.peek() == Token::Or {
            self.advance();
            let right = self.parse_logical_and();
            expr = Expr::BinaryOp {
                left: Box::new(expr),
                op: BinaryOp::Or,
                right: Box::new(right),
            };
        }
        expr
    }

    fn parse_logical_and(&mut self) -> Expr {
        let mut expr = self.parse_bitwise_or();
        while *self.peek() == Token::And {
            self.advance();
            let right = self.parse_bitwise_or();
            expr = Expr::BinaryOp {
                left: Box::new(expr),
                op: BinaryOp::And,
                right: Box::new(right),
            };
        }
        expr
    }

    fn parse_bitwise_or(&mut self) -> Expr {
        let mut expr = self.parse_bitwise_xor();
        while *self.peek() == Token::BitOr {
            self.advance();
            let right = self.parse_bitwise_xor();
            expr = Expr::BinaryOp {
                left: Box::new(expr),
                op: BinaryOp::BitOr,
                right: Box::new(right),
            };
        }
        expr
    }

    fn parse_bitwise_xor(&mut self) -> Expr {
        let mut expr = self.parse_bitwise_and();
        while *self.peek() == Token::BitXor {
            self.advance();
            let right = self.parse_bitwise_and();
            expr = Expr::BinaryOp {
                left: Box::new(expr),
                op: BinaryOp::BitXor,
                right: Box::new(right),
            };
        }
        expr
    }

    fn parse_bitwise_and(&mut self) -> Expr {
        let mut expr = self.parse_equality();
        while *self.peek() == Token::BitAnd {
            self.advance();
            let right = self.parse_equality();
            expr = Expr::BinaryOp {
                left: Box::new(expr),
                op: BinaryOp::BitAnd,
                right: Box::new(right),
            };
        }
        expr
    }

    fn parse_equality(&mut self) -> Expr {
        let mut expr = self.parse_comparison();
        loop {
            let op = match self.peek() {
                Token::Eq => Some(BinaryOp::Eq),
                Token::Ne => Some(BinaryOp::Ne),
                _ => None,
            };

            if let Some(op) = op {
                self.advance();
                let right = self.parse_comparison();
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

    fn parse_comparison(&mut self) -> Expr {
        let mut expr = self.parse_shift();
        loop {
            let op = match self.peek() {
                Token::Lt => Some(BinaryOp::Lt),
                Token::Le => Some(BinaryOp::Le),
                Token::Gt => Some(BinaryOp::Gt),
                Token::Ge => Some(BinaryOp::Ge),
                _ => None,
            };

            if let Some(op) = op {
                self.advance();
                let right = self.parse_shift();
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

    fn parse_shift(&mut self) -> Expr {
        let mut expr = self.parse_range();
        loop {
            let op = match self.peek() {
                Token::Shl => Some(BinaryOp::Shl),
                Token::Shr => Some(BinaryOp::Shr),
                _ => None,
            };

            if let Some(op) = op {
                self.advance();
                let right = self.parse_range();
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

    fn parse_range(&mut self) -> Expr {
        let start = self.parse_term();
        if *self.peek() == Token::DotDot {
            self.advance();
            let end = self.parse_term();
            Expr::Range {
                start: Box::new(start),
                end: Box::new(end),
            }
        } else {
            start
        }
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
                Expr::UnaryOp {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                }
            }
            Token::Not => {
                self.advance();
                let expr = self.parse_unary();
                Expr::UnaryOp {
                    op: UnaryOp::Not,
                    expr: Box::new(expr),
                }
            }
            Token::BitNot => {
                self.advance();
                let expr = self.parse_unary();
                Expr::UnaryOp {
                    op: UnaryOp::BitNot,
                    expr: Box::new(expr),
                }
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Expr {
        let mut expr = self.parse_primary();
        loop {
            match self.peek() {
                Token::LParen => { // Function call
                    self.advance();
                    let args = self.parse_call_args();
                    self.expect(Token::RParen);
                    let name = match expr {
                        Expr::Variable(name) => name,
                        _ => panic!("Can only call functions by name"),
                    };
                    expr = Expr::Call { name, args };
                }
                Token::LBracket => { // Array index access
                    self.advance(); // consume LBracket
                    let index_expr = self.parse_expr();
                    self.expect(Token::RBracket); // consume RBracket
                    expr = Expr::ArrayIndex {
                        array: Box::new(expr),
                        index: Box::new(index_expr),
                    };
                }
                _ => break,
            }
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
            Token::LBracket => { // Array literal
                let mut elements = Vec::new();
                // Check if it's an empty array literal, i.e., []
                if *self.peek() != Token::RBracket {
                    loop {
                        elements.push(self.parse_expr());
                        if *self.peek() == Token::Comma {
                            self.advance(); // consume comma
                        } else {
                            break;
                        }
                    }
                }
                self.expect(Token::RBracket);
                Expr::ArrayLiteral { elements }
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
        if *self.peek() == Token::LBracket {
            self.advance(); // consume LBracket
            let base_type = Box::new(self.parse_type());
            self.expect(Token::Semi); // separator
            let size = match self.advance() {
                Token::Integer(s) => *s as usize,
                token => panic!("Expected integer for array size, found {:?}", token),
            };
            self.expect(Token::RBracket); // consume RBracket
            BuiltinType::Array { base_type, size }
        } else {
            let name = self.consume_ident();
            parse_builtin(&name, self.platform.word_size)
                .unwrap_or_else(|| panic!("Unknown type '{}'", name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::{IntWidth, Signedness};
    use crate::frontend::lexer::Lexer;

    fn platform() -> PlatformSpec {
        PlatformSpec::riscv64()
    }

    fn parse_str(input: &str) -> Program {
        let tokens = Lexer::tokenize(input);
        Parser::parse(tokens, platform())
    }

    #[test]
    fn test_parse_simple_function() {
        let program = parse_str("fn main(): i32 { return 0; }");
        assert_eq!(program.functions.len(), 1);
        assert_eq!(program.functions[0].name, "main");
        assert_eq!(program.functions[0].params.len(), 0);
        assert_eq!(
            program.functions[0].return_type,
            BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed
            }
        );
    }

    #[test]
    fn test_parse_function_with_params() {
        let program = parse_str("fn add(x: i32, y: i32): i32 { return x; }");
        assert_eq!(program.functions[0].params.len(), 2);
        assert_eq!(program.functions[0].params[0].name, "x");
        assert_eq!(
            program.functions[0].params[0].ty,
            BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed
            }
        );
        assert_eq!(program.functions[0].params[1].name, "y");
    }

    #[test]
    fn test_parse_let_statement() {
        let program = parse_str("fn main(): i32 { let x: i32 = 42; return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            assert_eq!(stmts.len(), 2);
            if let Stmt::Let { name, ty, value, mutable } = &stmts[0] {
                assert_eq!(name, "x");
                assert_eq!(*mutable, false);
                assert_eq!(
                    *ty,
                    BuiltinType::Int {
                        width: IntWidth::W32,
                        signed: Signedness::Signed
                    }
                );
                assert!(matches!(value, Expr::Number(42)));
            } else {
                panic!("Expected Let statement");
            }
        }
    }

    #[test]
    fn test_parse_assign_statement() {
        let program = parse_str("fn main(): i32 { let x: i32 = 0; x = 10; return x; }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            assert_eq!(stmts.len(), 3);
            if let Stmt::Assign { target, value } = &stmts[1] {
                assert!(matches!(target, Expr::Variable(name) if name == "x"));
                assert!(matches!(value, Expr::Number(10)));
            } else {
                panic!("Expected Assign statement");
            }
        }
    }

    #[test]
    fn test_parse_binary_expressions() {
        let program = parse_str("fn main(): i32 { return 1 + 2 * 3; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::Return(expr) = &stmts[0]
            && let Expr::BinaryOp { left, op, right } = expr
        {
            assert_eq!(*op, BinaryOp::Add);
            assert!(matches!(**left, Expr::Number(1)));
            assert!(matches!(**right, Expr::BinaryOp { .. }));
        } else {
            panic!("Expected binary expression");
        }
    }

    #[test]
    fn test_parse_comparison_expressions() {
        let program = parse_str("fn main(): i32 { let x: bool = 1 < 2; return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::Let { value, .. } = &stmts[0]
        {
            if let Expr::BinaryOp { op, .. } = value {
                assert_eq!(*op, BinaryOp::Lt);
            } else {
                panic!("Expected comparison");
            }
        }
    }

    #[test]
    fn test_parse_if_statement() {
        let program = parse_str("fn main(): i32 { if (x < 10) { return 1; } return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            if let Stmt::If {
                cond,
                then_body,
                else_body,
            } = &stmts[0]
            {
                assert!(matches!(cond, Expr::BinaryOp { .. }));
                assert!(matches!(**then_body, Stmt::Block(_)));
                assert!(else_body.is_none());
            } else {
                panic!("Expected If statement");
            }
        }
    }

    #[test]
    fn test_parse_if_else_statement() {
        let program = parse_str("fn main(): i32 { if (x < 10) { return 1; } else { return 0; } }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            if let Stmt::If {
                cond,
                then_body,
                else_body,
            } = &stmts[0]
            {
                assert!(matches!(cond, Expr::BinaryOp { .. }));
                assert!(matches!(**then_body, Stmt::Block(_)));
                assert!(else_body.is_some());
            } else {
                panic!("Expected If statement");
            }
        }
    }

    #[test]
    fn test_parse_while_loop() {
        let program = parse_str("fn main(): i32 { while (x > 0) { x = x - 1; } return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            if let Stmt::While { cond, body } = &stmts[0] {
                assert!(matches!(cond, Expr::BinaryOp { .. }));
                assert!(matches!(**body, Stmt::Block(_)));
            } else {
                panic!("Expected While statement");
            }
        }
    }

    #[test]
    fn test_parse_for_loop() {
        let program = parse_str("fn main(): i32 { for (i in 0..10) { } return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            if let Stmt::For { iter, range, body } = &stmts[0] {
                assert!(matches!(iter, Expr::Variable(_)));
                assert!(matches!(range, Expr::Range { .. }));
                assert!(matches!(**body, Stmt::Block(_)));
            } else {
                panic!("Expected For statement");
            }
        }
    }

    #[test]
    fn test_parse_range_expression() {
        let program = parse_str("fn main(): i32 { for (i in 0..10) { } return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::For { range, .. } = &stmts[0]
        {
            if let Expr::Range { start, end } = range {
                assert!(matches!(**start, Expr::Number(0)));
                assert!(matches!(**end, Expr::Number(10)));
            } else {
                panic!("Expected Range expression");
            }
        }
    }

    #[test]
    fn test_parse_break_statement() {
        let program = parse_str("fn main(): i32 { while (1 < 2) { break; } return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::While { body, .. } = &stmts[0]
            && let Stmt::Block(while_stmts) = &**body
        {
            assert!(matches!(while_stmts[0], Stmt::Break));
        }
    }

    #[test]
    fn test_parse_continue_statement() {
        let program = parse_str("fn main(): i32 { while (1 < 2) { continue; } return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::While { body, .. } = &stmts[0]
            && let Stmt::Block(while_stmts) = &**body
        {
            assert!(matches!(while_stmts[0], Stmt::Continue));
        }
    }

    #[test]
    fn test_parse_function_call_no_args() {
        let program = parse_str("fn main(): i32 { foo(); return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            if let Stmt::Expr(Expr::Call { name, args }) = &stmts[0] {
                assert_eq!(name, "foo");
                assert_eq!(args.len(), 0);
            } else {
                panic!("Expected function call");
            }
        }
    }

    #[test]
    fn test_parse_function_call_with_args() {
        let program = parse_str("fn main(): i32 { add(1, 2); return 0; }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            if let Stmt::Expr(Expr::Call { name, args }) = &stmts[0] {
                assert_eq!(name, "add");
                assert_eq!(args.len(), 2);
                assert!(matches!(args[0], Expr::Number(1)));
                assert!(matches!(args[1], Expr::Number(2)));
            } else {
                panic!("Expected function call");
            }
        }
    }

    #[test]
    fn test_parse_nested_blocks() {
        let program = parse_str("fn main(): i32 { { { return 0; } } }");
        if let Stmt::Block(stmts) = &program.functions[0].body {
            assert_eq!(stmts.len(), 1);
            if let Stmt::Block(inner) = &stmts[0] {
                assert_eq!(inner.len(), 1);
                assert!(matches!(inner[0], Stmt::Block(_)));
            }
        }
    }

    #[test]
    fn test_parse_unary_minus() {
        let program = parse_str("fn main(): i32 { return -5; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::Return(expr) = &stmts[0]
        {
            if let Expr::UnaryOp { op, expr } = expr {
                assert_eq!(*op, UnaryOp::Neg);
                assert!(matches!(**expr, Expr::Number(5)));
            } else {
                panic!("Expected UnaryOp for unary minus");
            }
        }
    }

    #[test]
    fn test_parse_unary_plus() {
        let program = parse_str("fn main(): i32 { return +5; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::Return(expr) = &stmts[0]
        {
            assert!(matches!(expr, Expr::Number(5)));
        }
    }

    #[test]
    fn test_parse_parenthesized_expression() {
        let program = parse_str("fn main(): i32 { return (1 + 2) * 3; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::Return(expr) = &stmts[0]
            && let Expr::BinaryOp { op, .. } = expr
        {
            assert_eq!(*op, BinaryOp::Mul);
        }
    }

    #[test]
    fn test_parse_modulo_operation() {
        let program = parse_str("fn main(): i32 { return 10 % 3; }");
        if let Stmt::Block(stmts) = &program.functions[0].body
            && let Stmt::Return(expr) = &stmts[0]
            && let Expr::BinaryOp { op, .. } = expr
        {
            assert_eq!(*op, BinaryOp::Mod);
        }
    }

    #[test]
    fn test_parse_multiple_functions() {
        let program = parse_str(
            "fn foo(): i32 { return 1; } fn bar(): i32 { return 2; } fn baz(): i32 { return 3; }",
        );
        assert_eq!(program.functions.len(), 3);
        assert_eq!(program.functions[0].name, "foo");
        assert_eq!(program.functions[1].name, "bar");
        assert_eq!(program.functions[2].name, "baz");
    }

    #[test]
    fn test_parse_different_types() {
        let program = parse_str(
            "fn main(): i32 { let a: i8 = 1; let b: i16 = 2; let c: i64 = 3; return 0; }",
        );
        if let Stmt::Block(stmts) = &program.functions[0].body {
            if let Stmt::Let { ty, .. } = &stmts[0] {
                assert_eq!(
                    *ty,
                    BuiltinType::Int {
                        width: IntWidth::W8,
                        signed: Signedness::Signed
                    }
                );
            }
            if let Stmt::Let { ty, .. } = &stmts[1] {
                assert_eq!(
                    *ty,
                    BuiltinType::Int {
                        width: IntWidth::W16,
                        signed: Signedness::Signed
                    }
                );
            }
            if let Stmt::Let { ty, .. } = &stmts[2] {
                assert_eq!(
                    *ty,
                    BuiltinType::Int {
                        width: IntWidth::W64,
                        signed: Signedness::Signed
                    }
                );
            }
        }
    }

    #[test]
    #[should_panic(expected = "Expected")]
    fn test_parse_missing_semicolon() {
        parse_str("fn main(): i32 { return 0 }");
    }

    #[test]
    #[should_panic(expected = "Unknown type")]
    fn test_parse_unknown_type() {
        parse_str("fn main(): unknown { return 0; }");
    }
}
