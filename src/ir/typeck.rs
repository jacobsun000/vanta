use std::collections::HashMap;

use crate::backend::platform::PlatformSpec;
use crate::common::{BinaryOp, UnaryOp};
use crate::common::types::{BuiltinType, Signedness};
use crate::frontend::ast::{Expr, Function, Param, Program, Stmt};

#[derive(Clone)]
struct FunctionSig {
    params: Vec<BuiltinType>,
    ret: BuiltinType,
}

#[derive(Clone)]
enum ExprTy {
    Concrete(BuiltinType),
    IntLiteral,
}

impl ExprTy {
    fn concrete(self) -> BuiltinType {
        match self {
            ExprTy::Concrete(t) => t,
            ExprTy::IntLiteral => BuiltinType::Int {
                width: crate::common::types::IntWidth::W32,
                signed: Signedness::Signed,
            },
        }
    }
}

pub struct TypeChecker<'a> {
    platform: &'a PlatformSpec,
    functions: HashMap<String, FunctionSig>,
    scopes: Vec<HashMap<String, BuiltinType>>,
}

impl<'a> TypeChecker<'a> {
    pub fn check(program: &Program, platform: &'a PlatformSpec) {
        let mut checker = TypeChecker {
            platform,
            functions: HashMap::new(),
            scopes: Vec::new(),
        };

        checker.collect_functions(program);
        for func in &program.functions {
            checker.check_function(func);
        }
    }

    fn collect_functions(&mut self, program: &Program) {
        for func in &program.functions {
            if self.functions.contains_key(&func.name) {
                panic!("Duplicate function '{}'", func.name);
            }
            self.ensure_supported_type(func.return_type.clone());
            for param in &func.params {
                self.ensure_supported_type(param.ty.clone());
            }
            self.functions.insert(
                func.name.clone(),
                FunctionSig {
                    params: func.params.iter().map(|p| p.ty.clone()).collect(),
                    ret: func.return_type.clone(),
                },
            );
        }
    }

    fn check_function(&mut self, func: &Function) {
        self.scopes.push(HashMap::new());
        for Param { name, ty } in &func.params {
            self.insert_var(name, ty.clone());
        }
        self.check_stmt(&func.body, func.return_type.clone());
        self.scopes.pop();
    }

    fn check_stmt(&mut self, stmt: &Stmt, ret_ty: BuiltinType) {
        match stmt {
            Stmt::Let { name, ty, value, mutable } => {
                self.ensure_supported_type(ty.clone());
                let expr_ty = self.check_expr(value, Some(ty.clone()));
                self.expect_type(expr_ty, ty.clone());
                self.insert_var(name, ty.clone());
            }
            Stmt::Assign { target, value } => {
                let target_ty_exprty = self.check_expr(target, None);
                let target_ty = target_ty_exprty.concrete();
                
                // Ensure target is an L-value
                match target {
                    Expr::Variable(_) | Expr::ArrayIndex { .. } => {}
                    _ => panic!("Invalid assignment target: {:?}", target),
                }

                let expr_ty = self.check_expr(value, Some(target_ty.clone()));
                self.expect_type(expr_ty, target_ty);
            }
            Stmt::Expr(expr) => {
                self.check_expr(expr, None);
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let cond_ty = self.check_expr(cond, Some(BuiltinType::Bool));
                self.expect_type(cond_ty, BuiltinType::Bool);
                self.push_scope();
                self.check_stmt(then_body, ret_ty.clone());
                self.pop_scope();
                if let Some(else_b) = else_body {
                    self.push_scope();
                    self.check_stmt(else_b, ret_ty.clone());
                    self.pop_scope();
                }
            }
            Stmt::For { iter, range, body } => {
                let (start_ty, end_ty) = match range {
                    Expr::Range { start, end } => {
                        let start_ty = self.check_expr(start, None);
                        let end_ty = self.check_expr(end, Some(start_ty.clone().concrete()));
                        (start_ty, end_ty)
                    }
                    _ => panic!("For loop range must be '..' expression"),
                };
                let element_ty = self.expect_integer_range(start_ty, end_ty);
                let iter_name = match iter {
                    Expr::Variable(name) => name.clone(),
                    _ => panic!("Iterator must be a variable"),
                };
                self.push_scope();
                self.insert_var(&iter_name, element_ty);
                self.check_stmt(body, ret_ty);
                self.pop_scope();
            }
            Stmt::While { cond, body } => {
                let cond_ty = self.check_expr(cond, Some(BuiltinType::Bool));
                self.expect_type(cond_ty, BuiltinType::Bool);
                self.push_scope();
                self.check_stmt(body, ret_ty);
                self.pop_scope();
            }
            Stmt::Break | Stmt::Continue => {}
            Stmt::Return(expr) => {
                let ty = self.check_expr(expr, Some(ret_ty.clone()));
                self.expect_type(ty, ret_ty.clone());
            }
            Stmt::Block(stmts) => {
                self.push_scope();
                for s in stmts {
                    self.check_stmt(s, ret_ty.clone());
                }
                self.pop_scope();
            }
        }
    }

    fn check_expr(&mut self, expr: &Expr, expected: Option<BuiltinType>) -> ExprTy {
        match expr {
            Expr::Number(_) => {
                if let Some(exp) = expected
                    && matches!(exp, BuiltinType::Int { .. })
                {
                    return ExprTy::Concrete(exp);
                }
                ExprTy::IntLiteral
            }
            Expr::Variable(name) => ExprTy::Concrete(self.lookup_var(name)),
            Expr::BinaryOp { left, op, right } => self.check_binary_op(left, *op, right, expected),
            Expr::UnaryOp { op, expr } => self.check_unary_op(*op, expr, expected),
            Expr::Range { .. } => panic!("Range should be handled in statements"),
            Expr::Call { name, args } => {
                let sig = self
                    .functions
                    .get(name)
                    .unwrap_or_else(|| panic!("Unknown function '{}'", name))
                    .clone();
                if sig.params.len() != args.len() {
                    panic!(
                        "Function '{}' expects {} args, found {}",
                        name,
                        sig.params.len(),
                        args.len()
                    );
                }
                for (idx, arg) in args.iter().enumerate() {
                    let expected_ty = sig.params[idx].clone();
                    let arg_ty = self.check_expr(arg, Some(expected_ty.clone()));
                    self.expect_type(arg_ty, expected_ty);
                }
                ExprTy::Concrete(sig.ret.clone())
            }
            Expr::ArrayLiteral { elements } => {
                if elements.is_empty() {
                    // TODO: Handle empty array literals, possibly infer from context
                    panic!("Empty array literals are not yet supported");
                }

                let first_elem_ty = self.check_expr(&elements[0], None).concrete();
                
                for element in elements.iter().skip(1) {
                    let elem_ty = self.check_expr(element, Some(first_elem_ty.clone())).concrete();
                    self.expect_type(ExprTy::Concrete(elem_ty), first_elem_ty.clone());
                }

                ExprTy::Concrete(BuiltinType::Array { base_type: Box::new(first_elem_ty.clone()), size: elements.len() })
            }
            Expr::ArrayIndex { array, index } => {
                let array_ty = self.check_expr(array, None).concrete();
                let index_ty = self.check_expr(index, None).concrete();

                let base_type = if let BuiltinType::Array { base_type, .. } = array_ty {
                    *base_type
                } else {
                    panic!("Attempted to index a non-array type: {:?}", array_ty);
                };

                if !index_ty.clone().is_integer() {
                    panic!("Array index must be an integer, found {:?}", index_ty);
                }

                ExprTy::Concrete(base_type)
            }
        }
    }

    fn check_unary_op(
        &mut self,
        op: UnaryOp,
        expr: &Expr,
        expected: Option<BuiltinType>,
    ) -> ExprTy {
        match op {
            UnaryOp::Neg => {
                let ty = self.check_expr(expr, expected);
                match ty.clone().concrete() {
                    BuiltinType::Int { .. } | BuiltinType::F32 | BuiltinType::F64 => ty,
                    _ => panic!("Unary negation only supported for numeric types"),
                }
            }
            UnaryOp::Not => {
                let ty = self.check_expr(expr, Some(BuiltinType::Bool));
                self.expect_type(ty, BuiltinType::Bool);
                ExprTy::Concrete(BuiltinType::Bool)
            }
            UnaryOp::BitNot => {
                let ty = self.check_expr(expr, expected);
                if !matches!(ty.clone().concrete(), BuiltinType::Int { .. }) {
                    panic!("Bitwise not only supported for integers");
                }
                ty
            }
        }
    }

    fn check_binary_op(
        &mut self,
        left: &Expr,
        op: BinaryOp,
        right: &Expr,
        expected: Option<BuiltinType>,
    ) -> ExprTy {
        // Special case for logical AND/OR: both sides must be bool
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            let lhs_ty = self.check_expr(left, Some(BuiltinType::Bool));
            self.expect_type(lhs_ty, BuiltinType::Bool);
            let rhs_ty = self.check_expr(right, Some(BuiltinType::Bool));
            self.expect_type(rhs_ty, BuiltinType::Bool);
            return ExprTy::Concrete(BuiltinType::Bool);
        }

        let lhs_ty = self.check_expr(left, expected);
        // Shift operations: right operand must be integer, but doesn't need to match left
        if matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
             let rhs_ty = self.check_expr(right, None);
             if !matches!(rhs_ty.concrete(), BuiltinType::Int { .. }) {
                 panic!("Shift amount must be an integer");
             }
             if !matches!(lhs_ty.clone().concrete(), BuiltinType::Int { .. }) {
                 panic!("Shift target must be an integer");
             }
             return lhs_ty;
        }

        let rhs_ty = self.check_expr(right, Some(lhs_ty.clone().concrete()));
        let lhs_concrete = lhs_ty.concrete();
        let rhs_concrete = rhs_ty.concrete();

        match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                let ty = self.unify_numeric(lhs_concrete, rhs_concrete, op);
                ExprTy::Concrete(ty)
            }
            BinaryOp::Mod => {
                let ty = self.unify_numeric(lhs_concrete, rhs_concrete, op);
                if !matches!(ty, BuiltinType::Int { .. }) {
                    panic!("Modulo only allowed on integers");
                }
                ExprTy::Concrete(ty)
            }
            BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor => {
                let ty = self.unify_numeric(lhs_concrete, rhs_concrete, op);
                if !matches!(ty, BuiltinType::Int { .. } | BuiltinType::Bool) {
                    panic!("Bitwise operations only allowed on integers or bools");
                }
                ExprTy::Concrete(ty)
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                let ty = self.unify_numeric(lhs_concrete, rhs_concrete, op);
                self.ensure_op_supported(ty, op);
                ExprTy::Concrete(BuiltinType::Bool)
            }
            BinaryOp::Eq | BinaryOp::Ne => {
                self.expect_type(ExprTy::Concrete(lhs_concrete.clone()), rhs_concrete);
                self.ensure_op_supported(lhs_concrete, op);
                ExprTy::Concrete(BuiltinType::Bool)
            }
            _ => unreachable!(),
        }
    }

    fn unify_numeric(&self, lhs: BuiltinType, rhs: BuiltinType, op: BinaryOp) -> BuiltinType {
        if lhs == rhs {
            self.ensure_op_supported(lhs.clone(), op);
            return lhs;
        }
        if matches!(lhs, BuiltinType::Int { .. }) && matches!(rhs, BuiltinType::Int { .. }) {
            panic!(
                "Mismatched integer types {} and {} for operation {}",
                lhs, rhs, op
            );
        }
        panic!(
            "Unsupported operand types {} and {} for operation {}",
            lhs, rhs, op
        );
    }

    fn expect_type(&self, actual: ExprTy, expected: BuiltinType) {
        match actual {
            ExprTy::Concrete(t) if t == expected => {}
            ExprTy::IntLiteral if matches!(expected, BuiltinType::Int { .. }) => {}
            _ => panic!(
                "Type mismatch: expected {:?}, found {:?}",
                expected,
                actual.concrete()
            ),
        }
    }

    fn expect_integer_range(&self, start_ty: ExprTy, end_ty: ExprTy) -> BuiltinType {
        let start = start_ty.concrete();
        let end = end_ty.concrete();
        if matches!(start, BuiltinType::Int { .. }) && matches!(end, BuiltinType::Int { .. }) {
            if start != end {
                panic!(
                    "Range bounds must have the same type, got {:?} and {:?}",
                    start, end
                );
            }
            return start;
        }
        panic!("Range bounds must be integers");
    }

    fn ensure_op_supported(&self, ty: BuiltinType, op: BinaryOp) {
        if !self.platform.supports_binary_op(&ty, op) {
            panic!("Type {:?} does not support operation {:?}", ty, op);
        }
    }

    fn ensure_supported_type(&self, ty: BuiltinType) {
        if !self.platform.supports_type(&ty) {
            panic!("Type {:?} not supported on {}", ty, self.platform.name);
        }
    }

    fn insert_var(&mut self, name: &str, ty: BuiltinType) {
        let scope = self
            .scopes
            .last_mut()
            .expect("No active scope when inserting variable");
        if scope.contains_key(name) {
            panic!("Variable '{}' already defined in this scope", name);
        }
        scope.insert(name.to_string(), ty);
    }

    fn lookup_var(&self, name: &str) -> BuiltinType {
        for scope in self.scopes.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return ty.clone();
            }
        }
        panic!("Undefined variable '{}'", name);
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::lexer::Lexer;
    use crate::frontend::parser::Parser;

    fn parse_and_check(input: &str) {
        let platform = PlatformSpec::riscv64();
        let tokens = Lexer::tokenize(input);
        let program = Parser::parse(tokens, platform.clone());
        TypeChecker::check(&program, &platform);
    }

    #[test]
    fn test_simple_function() {
        parse_and_check("fn main(): i32 { return 42; }");
    }

    #[test]
    fn test_function_with_params() {
        parse_and_check("fn add(x: i32, y: i32): i32 { return x; }");
    }

    #[test]
    fn test_let_statement() {
        parse_and_check("fn main(): i32 { let x: i32 = 42; return x; }");
    }

    #[test]
    fn test_assign_statement() {
        parse_and_check("fn main(): i32 { let x: i32 = 0; x = 10; return x; }");
    }

    #[test]
    fn test_binary_ops() {
        parse_and_check("fn main(): i32 { let x: i32 = 1 + 2; return x; }");
        parse_and_check("fn main(): i32 { let x: i32 = 10 - 5; return x; }");
        parse_and_check("fn main(): i32 { let x: i32 = 3 * 4; return x; }");
        parse_and_check("fn main(): i32 { let x: i32 = 10 / 2; return x; }");
        parse_and_check("fn main(): i32 { let x: i32 = 10 % 3; return x; }");
    }

    #[test]
    fn test_comparison_ops() {
        parse_and_check("fn main(): i32 { let x: bool = 1 < 2; return 0; }");
        parse_and_check("fn main(): i32 { let x: bool = 1 <= 2; return 0; }");
        parse_and_check("fn main(): i32 { let x: bool = 2 > 1; return 0; }");
        parse_and_check("fn main(): i32 { let x: bool = 2 >= 1; return 0; }");
        parse_and_check("fn main(): i32 { let x: bool = 1 == 1; return 0; }");
        parse_and_check("fn main(): i32 { let x: bool = 1 != 2; return 0; }");
    }

    #[test]
    fn test_if_statement() {
        parse_and_check("fn main(): i32 { if (1 < 2) { return 1; } return 0; }");
    }

    #[test]
    fn test_if_else_statement() {
        parse_and_check("fn main(): i32 { if (1 < 2) { return 1; } else { return 0; } }");
    }

    #[test]
    fn test_while_loop() {
        parse_and_check("fn main(): i32 { let x: i32 = 0; while (x < 10) { x = x + 1; } return x; }");
    }

    #[test]
    fn test_for_loop() {
        parse_and_check("fn main(): i32 { for (i in 0..10) { } return 0; }");
    }

    #[test]
    fn test_function_call() {
        parse_and_check(
            "fn add(x: i32, y: i32): i32 { return x; } fn main(): i32 { return add(1, 2); }",
        );
    }

    #[test]
    fn test_scoped_variables() {
        parse_and_check(
            "fn main(): i32 { let x: i32 = 1; { let y: i32 = 2; } return x; }",
        );
    }

    #[test]
    fn test_break_continue() {
        parse_and_check("fn main(): i32 { while (1 < 2) { break; } return 0; }");
        parse_and_check("fn main(): i32 { while (1 < 2) { continue; } return 0; }");
    }

    #[test]
    fn test_different_int_types() {
        parse_and_check("fn main(): i32 { let a: i8 = 1; let b: i16 = 2; let c: i64 = 3; return 0; }");
        parse_and_check("fn main(): i32 { let a: u8 = 1; let b: u16 = 2; let c: u64 = 3; return 0; }");
    }

    #[test]
    #[should_panic(expected = "Type mismatch")]
    fn test_type_mismatch_let() {
        parse_and_check("fn main(): i32 { let x: bool = 42; return 0; }");
    }

    #[test]
    #[should_panic(expected = "Type mismatch")]
    fn test_type_mismatch_return() {
        parse_and_check("fn main(): i32 { return 1 < 2; }");
    }

    #[test]
    #[should_panic(expected = "Undefined variable")]
    fn test_undefined_variable() {
        parse_and_check("fn main(): i32 { return x; }");
    }

    #[test]
    #[should_panic(expected = "already defined")]
    fn test_duplicate_variable() {
        parse_and_check("fn main(): i32 { let x: i32 = 1; let x: i32 = 2; return 0; }");
    }

    #[test]
    #[should_panic(expected = "Duplicate function")]
    fn test_duplicate_function() {
        parse_and_check("fn foo(): i32 { return 1; } fn foo(): i32 { return 2; }");
    }

    #[test]
    #[should_panic(expected = "Unknown function")]
    fn test_unknown_function() {
        parse_and_check("fn main(): i32 { return foo(); }");
    }

    #[test]
    #[should_panic(expected = "expects")]
    fn test_wrong_arg_count() {
        parse_and_check(
            "fn add(x: i32, y: i32): i32 { return x; } fn main(): i32 { return add(1); }",
        );
    }

    #[test]
    #[should_panic(expected = "Type mismatch")]
    fn test_assign_type_mismatch() {
        parse_and_check("fn main(): i32 { let x: i32 = 0; x = 1 < 2; return x; }");
    }

    #[test]
    #[should_panic(expected = "Type mismatch")]
    fn test_if_condition_not_bool() {
        parse_and_check("fn main(): i32 { if (42) { return 1; } return 0; }");
    }

    #[test]
    #[should_panic(expected = "Type mismatch")]
    fn test_while_condition_not_bool() {
        parse_and_check("fn main(): i32 { while (42) { } return 0; }");
    }

    #[test]
    #[should_panic(expected = "Mismatched integer types")]
    fn test_mismatched_int_types() {
        parse_and_check("fn main(): i32 { let x: i32 = 1; let y: i64 = 2; let z: i32 = x + y; return 0; }");
    }

    // Note: Can't test modulo on floats as parser doesn't support float literals
    // and integer literals can't be assigned to float types

    #[test]
    #[should_panic(expected = "Range bounds must be integers")]
    fn test_range_non_integer() {
        parse_and_check("fn main(): i32 { let x: bool = 1 < 2; for (i in x..x) { } return 0; }");
    }

    #[test]
    #[should_panic(expected = "Range bounds must have the same type")]
    fn test_range_mismatched_types() {
        parse_and_check("fn main(): i32 { let x: i32 = 1; let y: i64 = 10; for (i in x..y) { } return 0; }");
    }
}
