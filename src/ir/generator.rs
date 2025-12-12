use std::collections::HashMap;

use crate::frontend::ast;
use crate::ir::ir;

pub struct Generator {
    reg_coueter: usize,
    label_counter: usize,
    symbols: HashMap<String, ir::Reg>,
}

impl Generator {
    pub fn new() -> Self {
        Self {
            reg_coueter: 0,
            label_counter: 0,
            symbols: HashMap::new(),
        }
    }

    pub fn generate(&mut self, program: &ast::Program) -> ir::Program {
        let functions = program
            .functions
            .iter()
            .map(|func| self.gen_func(func))
            .collect();
        ir::Program { functions }
    }

    fn gen_func(&mut self, func: &ast::Function) -> ir::Function {
        let mut output: Vec<ir::Instr> = Vec::new();
        match &func.body {
            ast::Stmt::Block(stmts) => {
                for stmt in stmts {
                    self.gen_stmt(stmt, &mut output);
                }
            }
            _ => panic!("Function body must be a block"),
        }

        ir::Function {
            name: func.name.clone(),
            instrs: output,
        }
    }

    fn new_reg(&mut self) -> ir::Reg {
        let reg = ir::Reg(self.reg_coueter);
        self.reg_coueter += 1;
        reg
    }

    fn new_label(&mut self) -> ir::Label {
        let label = ir::Label(self.label_counter);
        self.label_counter += 1;
        label
    }

    fn gen_stmt(&mut self, stmt: &ast::Stmt, output: &mut Vec<ir::Instr>) {
        match stmt {
            // ast::Stmt::Let { name, value, .. } => {
            //     let init_val = self.gen_expr(value, output);
            //     let addr_reg = self.new_reg();
            //     output.push(ir::Instr::Alloc {
            //         des: addr_reg,
            //         size: 4, // TODO: Assume 4 bytes for simplicity
            //     });
            //     self.symbols.insert(name.clone(), addr_reg);
            //     output.push(ir::Instr::Store {
            //         src: init_val,
            //         addr: addr_reg,
            //     });
            // }
            ast::Stmt::Let { name, value, .. } => {
                let init_val = self.gen_expr(value, output);
                let addr_reg = self.new_reg();
                output.push(ir::Instr::Store {
                    src: init_val,
                    addr: addr_reg,
                });
                self.symbols.insert(name.clone(), addr_reg);
            }
            ast::Stmt::Return(expr) => {
                let val = self.gen_expr(expr, output);
                output.push(ir::Instr::Ret(Some(val)));
            }
            ast::Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let cond_val = self.gen_expr(cond, output);
                let then_label = self.new_label();
                let else_label = self.new_label();
                let end_label = self.new_label();
                self.reg_coueter += 1;

                output.push(ir::Instr::Branch {
                    cond: cond_val,
                    then_label,
                    else_label,
                });

                output.push(ir::Instr::Label(then_label));
                self.gen_stmt(then_body, output);
                output.push(ir::Instr::Jump(end_label));

                output.push(ir::Instr::Label(else_label));
                if let Some(else_stmt) = else_body {
                    self.gen_stmt(else_stmt, output);
                }
                output.push(ir::Instr::Label(end_label));
            }
            ast::Stmt::Block(stmts) => {
                for s in stmts {
                    self.gen_stmt(s, output);
                }
            }
        }
    }

    fn gen_expr(&mut self, expr: &ast::Expr, output: &mut Vec<ir::Instr>) -> ir::Operand {
        match expr {
            ast::Expr::Number(n) => ir::Operand::Imm(*n),
            ast::Expr::Variable(name) => {
                let addr_reg = *self
                    .symbols
                    .get(name)
                    .unwrap_or_else(|| panic!("Undefined variable {}", name));
                let val_reg = self.new_reg();
                output.push(ir::Instr::Load {
                    des: val_reg,
                    addr: addr_reg,
                });
                ir::Operand::Reg(val_reg)
            }
            ast::Expr::BinaryOp { left, op, right } => {
                let lhs = self.gen_expr(left, output);
                let rhs = self.gen_expr(right, output);
                let dest = self.new_reg();
                output.push(ir::Instr::BinaryOp {
                    op: *op,
                    des: dest,
                    lhs,
                    rhs,
                });
                ir::Operand::Reg(dest)
            }
        }
    }
}
