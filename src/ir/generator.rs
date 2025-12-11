use std::collections::HashMap;

use crate::frontend::ast;
use crate::ir::ir;

pub struct Generator {
    instrs: Vec<ir::Instr>,
    reg_coueter: usize,
    symbols: HashMap<String, ir::Reg>,
}

impl Generator {
    pub fn new() -> Self {
        Self {
            instrs: Vec::new(),
            reg_coueter: 0,
            symbols: HashMap::new(),
        }
    }

    pub fn gen_function(mut self, func: &ast::Function) -> ir::Function {
        match &func.body {
            ast::Stmt::Block(stmts) => {
                for stmt in stmts {
                    self.gen_stmt(stmt);
                }
            }
            _ => panic!("Function body must be a block"),
        }

        ir::Function {
            name: func.name.clone(),
            instrs: self.instrs,
        }
    }

    fn new_reg(&mut self) -> ir::Reg {
        let reg = ir::Reg(self.reg_coueter);
        self.reg_coueter += 1;
        reg
    }

    fn emit(&mut self, instr: ir::Instr) {
        self.instrs.push(instr);
    }

    fn gen_stmt(&mut self, stmt: &ast::Stmt) {
        match stmt {
            ast::Stmt::Let { name, value, .. } => {
                let init_val = self.gen_expr(value);
                let addr_reg = self.new_reg();
                self.emit(ir::Instr::Alloc {
                    des: addr_reg,
                    size: 4, // TODO: Assume 4 bytes for simplicity
                });
                self.symbols.insert(name.clone(), addr_reg);
                self.emit(ir::Instr::Store {
                    src: init_val,
                    addr: addr_reg,
                });
            }
            ast::Stmt::Return(expr) => {
                let val = self.gen_expr(expr);
                self.emit(ir::Instr::Ret(Some(val)));
            }
            _ => unimplemented!("Statement type not implemented"),
        }
    }

    fn gen_expr(&mut self, expr: &ast::Expr) -> ir::Operand {
        match expr {
            ast::Expr::Number(n) => ir::Operand::Imm(*n),
            ast::Expr::Variable(name) => {
                let addr_reg = *self
                    .symbols
                    .get(name)
                    .expect(&format!("Undefined variable {}", name));
                let val_reg = self.new_reg();
                self.emit(ir::Instr::Load {
                    des: val_reg,
                    addr: addr_reg,
                });
                ir::Operand::Reg(val_reg)
            }
            ast::Expr::BinaryOp { left, op, right } => {
                let lhs = self.gen_expr(left);
                let rhs = self.gen_expr(right);
                let dest = self.new_reg();
                let operator = match op {
                    ast::BinaryOp::Add => ir::BinaryOp::Add,
                    _ => unimplemented!("Binary operator not implemented"),
                };
                self.emit(ir::Instr::BinaryOp {
                    op: operator,
                    des: dest,
                    lhs,
                    rhs,
                });
                ir::Operand::Reg(dest)
            }
            _ => unimplemented!("Expression type not implemented"),
        }
    }
}
