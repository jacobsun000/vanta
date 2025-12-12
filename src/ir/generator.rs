use crate::backend::platform::PlatformSpec;
use crate::common::BinaryOp;
use crate::common::types::{BuiltinType, IntWidth, Signedness};
use crate::frontend::ast::{self};
use crate::ir::{self, IrBuilder, typeck::TypeChecker};
use std::collections::HashMap;

struct LoopContext {
    break_label: ir::Label,
    continue_label: ir::Label,
}

#[derive(Clone, Copy)]
struct VarInfo {
    addr: ir::Reg,
    ty: BuiltinType,
}

pub struct Generator<'a> {
    // Current function context
    next_reg: usize,
    next_label: usize,
    symbols: HashMap<String, VarInfo>,
    loop_stack: Vec<LoopContext>,
    ir: &'a mut IrBuilder,
    _platform: &'a PlatformSpec,
    ret_ty: BuiltinType,
    fn_sigs: HashMap<String, (Vec<BuiltinType>, BuiltinType)>,
}

impl<'a> Generator<'a> {
    pub fn generate(program: &ast::Program, platform: &'a PlatformSpec) -> ir::Program {
        TypeChecker::check(program, platform);
        let fn_sigs: HashMap<String, (Vec<BuiltinType>, BuiltinType)> = program
            .functions
            .iter()
            .map(|f| {
                (
                    f.name.clone(),
                    (f.params.iter().map(|p| p.ty).collect(), f.return_type),
                )
            })
            .collect();

        let functions = program
            .functions
            .iter()
            .map(|f| Self::gen_func(f, platform, &fn_sigs))
            .collect();
        ir::Program { functions }
    }

    fn gen_func(
        func: &ast::Function,
        platform: &'a PlatformSpec,
        fn_sigs: &HashMap<String, (Vec<BuiltinType>, BuiltinType)>,
    ) -> ir::Function {
        let mut ir: IrBuilder = IrBuilder::default();
        let mut generator = Generator {
            next_reg: 0,
            next_label: 0,
            symbols: HashMap::new(),
            loop_stack: Vec::new(),
            ir: &mut ir,
            _platform: platform,
            ret_ty: func.return_type,
            fn_sigs: fn_sigs.clone(),
        };
        generator.init_params(&func.params);
        match &func.body {
            ast::Stmt::Block(stmts) => {
                for stmt in stmts {
                    generator.gen_stmt(stmt);
                }
            }
            _ => panic!("Function body must be a block"),
        }

        ir::Function {
            name: func.name.clone(),
            instrs: ir.into_vec(),
        }
    }

    fn emit(&mut self, instr: ir::Instr) {
        self.ir.emit(instr);
    }

    fn new_reg(&mut self) -> ir::Reg {
        let reg = ir::Reg(self.next_reg);
        self.next_reg += 1;
        reg
    }

    fn new_label(&mut self) -> ir::Label {
        let label = ir::Label(self.next_label);
        self.next_label += 1;
        label
    }

    fn init_params(&mut self, params: &[ast::Param]) {
        for (idx, param) in params.iter().enumerate() {
            let src_reg = self.new_reg();
            self.emit(ir::Instr::Param {
                idx,
                dst: src_reg,
                ty: param.ty,
            });
            let addr_reg = self.new_reg();
            self.emit(ir::Instr::Alloc {
                dst: addr_reg,
                size: param.ty.size_in_bytes(),
            });
            self.symbols.insert(
                param.name.clone(),
                VarInfo {
                    addr: addr_reg,
                    ty: param.ty,
                },
            );
            self.emit(ir::Instr::Store {
                src: ir::Operand::Reg(src_reg),
                addr: addr_reg,
                ty: param.ty,
            });
        }
    }

    fn gen_stmt(&mut self, stmt: &ast::Stmt) {
        match stmt {
            ast::Stmt::Expr(expr) => {
                self.gen_expr(expr, None);
            }
            ast::Stmt::Let { name, ty, value } => {
                let (init_val, val_ty) = self.gen_expr(value, Some(*ty));
                assert_eq!(val_ty, *ty, "Type mismatch during codegen");
                let addr_reg = self.new_reg();
                self.emit(ir::Instr::Alloc {
                    dst: addr_reg,
                    size: ty.size_in_bytes(),
                });
                self.symbols.insert(
                    name.clone(),
                    VarInfo {
                        addr: addr_reg,
                        ty: *ty,
                    },
                );
                self.emit(ir::Instr::Store {
                    src: init_val,
                    addr: addr_reg,
                    ty: *ty,
                });
            }
            ast::Stmt::Assign { name, value } => {
                let var = *self
                    .symbols
                    .get(name)
                    .unwrap_or_else(|| panic!("Undefined variable {}", name));
                let (val, ty) = self.gen_expr(value, Some(var.ty));
                assert_eq!(ty, var.ty, "Type mismatch during codegen");
                self.emit(ir::Instr::Store {
                    src: val,
                    addr: var.addr,
                    ty: var.ty,
                });
            }
            ast::Stmt::Return(expr) => {
                let (val, _) = self.gen_expr(expr, Some(self.ret_ty));
                self.emit(ir::Instr::Ret(Some(val)));
            }
            ast::Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let (cond_val, _) = self.gen_expr(cond, Some(BuiltinType::Bool));
                let then_label = self.new_label();
                let else_label = self.new_label();
                let end_label = self.new_label();
                // self.next_reg += 1; // Unnecessary line from previous code?

                self.emit(ir::Instr::Branch {
                    cond: cond_val,
                    then_label,
                    else_label,
                });

                self.emit(ir::Instr::Label(then_label));
                self.gen_stmt(then_body);
                self.emit(ir::Instr::Jump(end_label));

                self.emit(ir::Instr::Label(else_label));
                if let Some(else_stmt) = else_body {
                    self.gen_stmt(else_stmt);
                }
                self.emit(ir::Instr::Label(end_label));
            }
            ast::Stmt::For { iter, range, body } => {
                let start_label = self.new_label();
                let body_label = self.new_label();
                let end_label = self.new_label();
                self.loop_stack.push(LoopContext {
                    break_label: end_label,
                    continue_label: start_label,
                });
                let (start, end) = if let ast::Expr::Range { start, end } = range {
                    (start, end)
                } else {
                    unreachable!()
                };
                // Init iter ident
                self.gen_stmt(&ast::Stmt::Let {
                    name: if let ast::Expr::Variable(name) = iter {
                        name.clone()
                    } else {
                        panic!("Iterator must be a variable");
                    },
                    ty: BuiltinType::Int {
                        width: IntWidth::W32,
                        signed: Signedness::Signed,
                    }, // TODO: Carry actual iter type
                    value: (**start).clone(),
                });
                self.emit(ir::Instr::Label(start_label));

                // Condition
                let (cond_val, _) = self.gen_expr(
                    &ast::Expr::BinaryOp {
                        left: Box::new(iter.clone()),
                        op: BinaryOp::Lt,
                        right: end.clone(),
                    },
                    Some(BuiltinType::Bool),
                );
                self.emit(ir::Instr::Branch {
                    cond: cond_val,
                    then_label: body_label,
                    else_label: end_label,
                });

                self.emit(ir::Instr::Label(body_label));
                self.gen_stmt(body);

                // Increment
                let iter_ident = if let ast::Expr::Variable(name) = iter {
                    name.clone()
                } else {
                    panic!("Iterator must be a variable");
                };
                self.gen_stmt(&ast::Stmt::Let {
                    name: iter_ident,
                    ty: BuiltinType::Int {
                        width: IntWidth::W32,
                        signed: Signedness::Signed,
                    }, // TODO: Carry actual iter type
                    value: ast::Expr::BinaryOp {
                        left: Box::new(iter.clone()),
                        op: BinaryOp::Add,
                        right: Box::new(ast::Expr::Number(1)),
                    },
                });
                self.emit(ir::Instr::Jump(start_label));
                self.emit(ir::Instr::Label(end_label));
                self.loop_stack.pop().unwrap();
            }
            ast::Stmt::While { cond, body } => {
                let start_label = self.new_label();
                let body_label = self.new_label();
                let end_label = self.new_label();
                self.loop_stack.push(LoopContext {
                    break_label: end_label,
                    continue_label: start_label,
                });

                self.emit(ir::Instr::Label(start_label));
                let (cond_val, _) = self.gen_expr(cond, Some(BuiltinType::Bool));
                self.emit(ir::Instr::Branch {
                    cond: cond_val,
                    then_label: body_label,
                    else_label: end_label,
                });

                self.emit(ir::Instr::Label(body_label));
                self.gen_stmt(body);
                self.emit(ir::Instr::Jump(start_label));

                self.emit(ir::Instr::Label(end_label));
                self.loop_stack.pop().unwrap();
            }
            ast::Stmt::Break => {
                let target_ctx = self.loop_stack.last().expect("break outside loop");
                self.emit(ir::Instr::Jump(target_ctx.break_label));
            }
            ast::Stmt::Continue => {
                let target_ctx = self.loop_stack.last().expect("continue outside loop");
                self.emit(ir::Instr::Jump(target_ctx.continue_label));
            }
            ast::Stmt::Block(stmts) => {
                for s in stmts {
                    self.gen_stmt(s);
                }
            }
        }
    }

    fn gen_expr(
        &mut self,
        expr: &ast::Expr,
        expected: Option<BuiltinType>,
    ) -> (ir::Operand, BuiltinType) {
        match expr {
            ast::Expr::Number(n) => {
                let ty = expected.unwrap_or(BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                });
                (ir::Operand::Imm(*n), ty)
            }
            ast::Expr::Variable(name) => {
                let var = *self
                    .symbols
                    .get(name)
                    .unwrap_or_else(|| panic!("Undefined variable {}", name));
                let val_reg = self.new_reg();
                self.emit(ir::Instr::Load {
                    dst: val_reg,
                    addr: var.addr,
                    ty: var.ty,
                });
                (ir::Operand::Reg(val_reg), var.ty)
            }
            ast::Expr::BinaryOp { left, op, right } => {
                let lhs_expected = match op {
                    BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::Eq
                    | BinaryOp::Ne => None,
                    _ => expected,
                };
                let (lhs, lhs_ty) = self.gen_expr(left, lhs_expected);
                let (rhs, rhs_ty) = self.gen_expr(right, Some(lhs_ty));
                assert_eq!(lhs_ty, rhs_ty, "Mismatched operand types during codegen");
                let operand_ty = lhs_ty;
                let op_result_ty = match op {
                    BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::Eq
                    | BinaryOp::Ne => BuiltinType::Bool,
                    _ => operand_ty,
                };
                let dst = self.new_reg();
                self.emit(ir::Instr::BinaryOp {
                    op: *op,
                    ty: operand_ty,
                    dst,
                    lhs,
                    rhs,
                });
                (ir::Operand::Reg(dst), op_result_ty)
            }
            ast::Expr::Range { .. } => unreachable!(),
            ast::Expr::Call { name, args } => {
                let sig = self
                    .fn_sigs
                    .get(name)
                    .unwrap_or_else(|| panic!("Unknown function {}", name))
                    .clone();
                let mut ir_args = Vec::new();
                for (idx, arg) in args.iter().enumerate() {
                    let expected_arg_ty = sig.0[idx];
                    let (op, arg_ty) = self.gen_expr(arg, Some(expected_arg_ty));
                    assert_eq!(arg_ty, expected_arg_ty, "Call argument type mismatch");
                    ir_args.push(op);
                }
                let dst = self.new_reg(); // TODO: Support void functions
                self.emit(ir::Instr::Call {
                    name: name.clone(),
                    args: ir_args,
                    dst: Some(dst),
                    ret_ty: Some(sig.1),
                });
                (ir::Operand::Reg(dst), sig.1)
            }
        }
    }
}
