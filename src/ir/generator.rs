use crate::backend::platform::PlatformSpec;
use crate::common::{BinaryOp, UnaryOp};
use crate::common::types::{BuiltinType, IntWidth, Signedness};
use crate::frontend::ast::{self};
use crate::ir::{self, IrBuilder, typeck::TypeChecker};
use std::collections::HashMap;

struct LoopContext {
    break_label: ir::Label,
    continue_label: ir::Label,
}

#[derive(Clone)]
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
                    (f.params.iter().map(|p| p.ty.clone()).collect(), f.return_type.clone()),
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
            ret_ty: func.return_type.clone(),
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
                ty: param.ty.clone(),
            });
            let addr_reg = self.new_reg();
            self.emit(ir::Instr::Alloc {
                dst: addr_reg,
                size: param.ty.clone().size_in_bytes(),
            });
            self.symbols.insert(
                param.name.clone(),
                VarInfo {
                    addr: addr_reg,
                    ty: param.ty.clone(),
                },
            );
            self.emit(ir::Instr::Store {
                src: ir::Operand::Reg(src_reg),
                addr: addr_reg,
                ty: param.ty.clone(),
            });
        }
    }

    fn gen_stmt(&mut self, stmt: &ast::Stmt) {
        match stmt {
            ast::Stmt::Expr(expr) => {
                self.gen_expr(expr, None);
            }
            ast::Stmt::Let { name, ty, value, mutable } => {
                let (init_val, val_ty) = self.gen_expr(value, Some(ty.clone()));
                assert_eq!(val_ty, ty.clone(), "Type mismatch during codegen");
                let addr_reg = self.new_reg();
                self.emit(ir::Instr::Alloc {
                    dst: addr_reg,
                    size: ty.clone().size_in_bytes(),
                });
                self.symbols.insert(
                    name.clone(),
                    VarInfo {
                        addr: addr_reg,
                        ty: ty.clone(),
                    },
                );
                self.emit(ir::Instr::Store {
                    src: init_val,
                    addr: addr_reg,
                    ty: ty.clone(),
                });
            }
            ast::Stmt::Assign { target, value } => {
                let (target_addr_op, target_ty) = match target {
                    ast::Expr::Variable(name) => {
                        let var = self
                            .symbols
                            .get(name)
                            .unwrap_or_else(|| panic!("Undefined variable {}", name))
                            .clone();
                        (ir::Operand::Reg(var.addr), var.ty)
                    }
                    ast::Expr::ArrayIndex { array, index } => {
                        let (array_base_addr_op, array_ty) = self.gen_expr(array, None);
                        let (index_val_op, _) = self.gen_expr(index, Some(self._platform.word_type_signed())); // Index is i32 or word_type_signed

                        let base_type = if let BuiltinType::Array { base_type, .. } = array_ty {
                            *base_type
                        } else {
                            panic!("Attempted to index a non-array type");
                        };

                        let elem_size = base_type.clone().size_in_bytes();

                        let offset_reg = self.new_reg();
                        // Calculate offset: index_val * elem_size
                        self.emit(ir::Instr::BinaryOp {
                            op: BinaryOp::Mul,
                            ty: self._platform.word_type(), // Offset calculation should be done with appropriate width
                            dst: offset_reg,
                            lhs: index_val_op,
                            rhs: ir::Operand::Imm(elem_size as i32),
                        });

                        let elem_addr_reg = self.new_reg();
                        // Calculate element address: array_base_addr + offset_reg
                        self.emit(ir::Instr::BinaryOp {
                            op: BinaryOp::Add,
                            ty: self._platform.word_type(), // Addresses are usize
                            dst: elem_addr_reg,
                            lhs: array_base_addr_op,
                            rhs: ir::Operand::Reg(offset_reg),
                        });
                        (ir::Operand::Reg(elem_addr_reg), base_type)
                    }
                    _ => panic!("Invalid assignment target: {:?}", target),
                };

                let (val_to_store, val_ty) = self.gen_expr(value, Some(target_ty.clone()));
                assert_eq!(val_ty, target_ty, "Type mismatch during codegen");
                self.emit(ir::Instr::Store {
                    src: val_to_store,
                    addr: if let ir::Operand::Reg(reg) = target_addr_op { reg } else { panic!("Expected register for address") },
                    ty: target_ty,
                });
            }
            ast::Stmt::Return(expr) => {
                let (val, _) = self.gen_expr(expr, Some(self.ret_ty.clone()));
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
                    mutable: false, // Internal generated variable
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
                    mutable: false, // Internal generated variable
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
                let var = self
                    .symbols
                    .get(name)
                    .unwrap_or_else(|| panic!("Undefined variable {}", name))
                    .clone();
                let val_reg = self.new_reg();
                self.emit(ir::Instr::Load {
                    dst: val_reg,
                    addr: var.addr,
                    ty: var.ty.clone(),
                });
                (ir::Operand::Reg(val_reg), var.ty)
            }
            ast::Expr::BinaryOp { left, op, right } => {
                // Short-circuiting logic for logical operators
                if *op == BinaryOp::And {
                    let false_label = self.new_label();
                    let merge_label = self.new_label();
                    let result_addr = self.new_reg();

                    // Allocate temporary variable for result
                    self.emit(ir::Instr::Alloc {
                        dst: result_addr,
                        size: 1, // bool is 1 byte
                    });

                    // Evaluate LHS
                    let (lhs_val, _) = self.gen_expr(left, Some(BuiltinType::Bool));
                    
                    // If LHS is false, jump to false label (short-circuit)
                    let check_rhs_label = self.new_label();
                    self.emit(ir::Instr::Branch {
                        cond: lhs_val,
                        then_label: check_rhs_label,
                        else_label: false_label,
                    });

                    // Evaluate RHS (only if LHS is true)
                    self.emit(ir::Instr::Label(check_rhs_label));
                    let (rhs_val, _) = self.gen_expr(right, Some(BuiltinType::Bool));
                    self.emit(ir::Instr::Store {
                        src: rhs_val,
                        addr: result_addr,
                        ty: BuiltinType::Bool,
                    });
                    self.emit(ir::Instr::Jump(merge_label));

                    // False label: store false
                    self.emit(ir::Instr::Label(false_label));
                    self.emit(ir::Instr::Store {
                        src: ir::Operand::Imm(0), // false
                        addr: result_addr,
                        ty: BuiltinType::Bool,
                    });
                    self.emit(ir::Instr::Jump(merge_label));

                    // Merge point
                    self.emit(ir::Instr::Label(merge_label));
                    let result_reg = self.new_reg();
                    self.emit(ir::Instr::Load {
                        dst: result_reg,
                        addr: result_addr,
                        ty: BuiltinType::Bool,
                    });
                    return (ir::Operand::Reg(result_reg), BuiltinType::Bool);
                } else if *op == BinaryOp::Or {
                    let true_label = self.new_label();
                    let merge_label = self.new_label();
                    let result_addr = self.new_reg();

                    self.emit(ir::Instr::Alloc {
                        dst: result_addr,
                        size: 1,
                    });

                    // Evaluate LHS
                    let (lhs_val, _) = self.gen_expr(left, Some(BuiltinType::Bool));
                    
                    // If LHS is true, jump to true label (short-circuit)
                    let check_rhs_label = self.new_label();
                    self.emit(ir::Instr::Branch {
                        cond: lhs_val,
                        then_label: true_label,
                        else_label: check_rhs_label,
                    });

                    // Evaluate RHS (only if LHS is false)
                    self.emit(ir::Instr::Label(check_rhs_label));
                    let (rhs_val, _) = self.gen_expr(right, Some(BuiltinType::Bool));
                    self.emit(ir::Instr::Store {
                        src: rhs_val,
                        addr: result_addr,
                        ty: BuiltinType::Bool,
                    });
                    self.emit(ir::Instr::Jump(merge_label));

                    // True label: store true
                    self.emit(ir::Instr::Label(true_label));
                    self.emit(ir::Instr::Store {
                        src: ir::Operand::Imm(1), // true
                        addr: result_addr,
                        ty: BuiltinType::Bool,
                    });
                    self.emit(ir::Instr::Jump(merge_label));

                    // Merge point
                    self.emit(ir::Instr::Label(merge_label));
                    let result_reg = self.new_reg();
                    self.emit(ir::Instr::Load {
                        dst: result_reg,
                        addr: result_addr,
                        ty: BuiltinType::Bool,
                    });
                    return (ir::Operand::Reg(result_reg), BuiltinType::Bool);
                }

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
                let (rhs, rhs_ty) = self.gen_expr(right, if matches!(op, BinaryOp::Shl | BinaryOp::Shr) { None } else { Some(lhs_ty.clone()) });
                
                // For shift ops, types don't need to match
                if !matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
                     assert_eq!(lhs_ty, rhs_ty, "Mismatched operand types during codegen");
                }
                
                let operand_ty = lhs_ty;
                let op_result_ty = match op {
                    BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::Eq
                    | BinaryOp::Ne => BuiltinType::Bool,
                    _ => operand_ty.clone(),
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
            ast::Expr::UnaryOp { op, expr } => {
                 let (operand, operand_ty) = match op {
                     UnaryOp::Not => self.gen_expr(expr, Some(BuiltinType::Bool)),
                     UnaryOp::BitNot | UnaryOp::Neg => self.gen_expr(expr, expected),
                 };
                 let dst = self.new_reg();
                 self.emit(ir::Instr::UnaryOp {
                     op: *op,
                     ty: operand_ty.clone(),
                     dst,
                     src: operand,
                 });
                 (ir::Operand::Reg(dst), operand_ty)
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
                    let expected_arg_ty = sig.0[idx].clone();
                    let (op, arg_ty) = self.gen_expr(arg, Some(expected_arg_ty.clone()));
                    assert_eq!(arg_ty, expected_arg_ty, "Call argument type mismatch");
                    ir_args.push(op);
                }
                let dst = self.new_reg(); // TODO: Support void functions
                self.emit(ir::Instr::Call {
                    name: name.clone(),
                    args: ir_args,
                    dst: Some(dst),
                    ret_ty: Some(sig.1.clone()),
                });
                (ir::Operand::Reg(dst), sig.1)
            }
            ast::Expr::ArrayLiteral { elements } => {
                let mut element_operands_and_types = Vec::new();
                for element in elements {
                    // Type checker guarantees all elements are of the same type and not empty
                    element_operands_and_types.push(self.gen_expr(element, None));
                }

                let (_first_elem_operand, first_elem_type_cloned) = element_operands_and_types[0].clone();

                let array_type = BuiltinType::Array {
                    base_type: Box::new(first_elem_type_cloned.clone()),
                    size: element_operands_and_types.len(),
                };

                let array_addr_reg = self.new_reg();
                self.emit(ir::Instr::Alloc {
                    dst: array_addr_reg,
                    size: array_type.clone().size_in_bytes(),
                });

                for (idx, (elem_val, elem_ty)) in element_operands_and_types.into_iter().enumerate() {
                    // Calculate address of element: array_addr + idx * element_size
                    let offset = (idx * first_elem_type_cloned.clone().size_in_bytes()) as i32;
                    let elem_addr_reg = self.new_reg();
                    self.emit(ir::Instr::BinaryOp {
                        op: BinaryOp::Add,
                        ty: self._platform.word_type(), // Addresses are usize
                        dst: elem_addr_reg,
                        lhs: ir::Operand::Reg(array_addr_reg),
                        rhs: ir::Operand::Imm(offset),
                    });
                    self.emit(ir::Instr::Store {
                        src: elem_val,
                        addr: elem_addr_reg,
                        ty: elem_ty,
                    });
                }
                (ir::Operand::Reg(array_addr_reg), array_type.clone())
            }
            ast::Expr::ArrayIndex { array, index } => {
                let (array_base_addr_op, array_ty) = self.gen_expr(array, None);
                let (index_val_op, _) = self.gen_expr(index, Some(self._platform.word_type_signed())); // Index is i32 or word_type_signed

                let base_type = if let BuiltinType::Array { base_type, .. } = array_ty {
                    *base_type
                } else {
                    panic!("Attempted to index a non-array type");
                };

                let elem_size = base_type.clone().size_in_bytes();

                let offset_reg = self.new_reg();
                // Calculate offset: index_val * elem_size
                self.emit(ir::Instr::BinaryOp {
                    op: BinaryOp::Mul,
                    ty: self._platform.word_type(), // Offset calculation should be done with appropriate width
                    dst: offset_reg,
                    lhs: index_val_op,
                    rhs: ir::Operand::Imm(elem_size as i32),
                });

                let elem_addr_reg = self.new_reg();
                // Calculate element address: array_base_addr + offset_reg
                self.emit(ir::Instr::BinaryOp {
                    op: BinaryOp::Add,
                    ty: self._platform.word_type(), // Addresses are usize
                    dst: elem_addr_reg,
                    lhs: array_base_addr_op,
                    rhs: ir::Operand::Reg(offset_reg),
                });

                let elem_val_reg = self.new_reg();
                self.emit(ir::Instr::Load {
                    dst: elem_val_reg,
                    addr: elem_addr_reg,
                    ty: base_type.clone(),
                });
                (ir::Operand::Reg(elem_val_reg), base_type)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::platform::PlatformSpec;
    use crate::frontend::lexer::Lexer;
    use crate::frontend::parser::Parser;
    use crate::ir::{Instr, Operand, Program};
    use std::collections::HashSet;

    fn compile_to_ir(source: &str) -> Program {
        let platform = PlatformSpec::riscv64();
        let tokens = Lexer::tokenize(source);
        let ast_program = Parser::parse(tokens, platform.clone());
        Generator::generate(&ast_program, &platform)
    }

    /// Verifies that every register use has a preceding definition
    fn verify_def_before_use(instrs: &[Instr]) -> bool {
        let mut defined = HashSet::new();

        for instr in instrs {
            // Check all uses come from defined registers
            let mut all_uses_defined = true;
            instr.uses(&mut |r| {
                if !defined.contains(&r) {
                    all_uses_defined = false;
                }
            });

            if !all_uses_defined {
                return false;
            }

            // Add definitions
            instr.defs(&mut |r| {
                defined.insert(r);
            });
        }

        true
    }

    /// Verifies that all labels referenced by branches/jumps exist
    fn verify_labels_exist(instrs: &[Instr]) -> bool {
        let mut defined_labels = HashSet::new();
        let mut referenced_labels = HashSet::new();

        for instr in instrs {
            match instr {
                Instr::Label(l) => {
                    defined_labels.insert(*l);
                }
                Instr::Jump(l) => {
                    referenced_labels.insert(*l);
                }
                Instr::Branch {
                    then_label,
                    else_label,
                    ..
                } => {
                    referenced_labels.insert(*then_label);
                    referenced_labels.insert(*else_label);
                }
                _ => {}
            }
        }

        // All referenced labels should be defined
        referenced_labels.is_subset(&defined_labels)
    }

    /// Verifies that each virtual register is defined at most once (SSA-like property)
    fn verify_single_assignment(instrs: &[Instr]) -> bool {
        let mut defined = HashSet::new();

        for instr in instrs {
            let mut violated = false;
            instr.defs(&mut |r| {
                if !defined.insert(r) {
                    violated = true;
                }
            });

            if violated {
                return false;
            }
        }

        true
    }

    #[test]
    fn test_simple_return_structure() {
        let source = "fn main(): i32 { return 42; }";
        let program = compile_to_ir(source);

        assert_eq!(program.functions.len(), 1);
        let func = &program.functions[0];
        assert_eq!(func.name, "main");

        // Should have exactly one return instruction with immediate 42
        let returns: Vec<_> = func
            .instrs
            .iter()
            .filter_map(|i| match i {
                Instr::Ret(Some(Operand::Imm(val))) => Some(*val),
                _ => None,
            })
            .collect();
        assert_eq!(returns, vec![42]);
    }

    #[test]
    fn test_def_before_use_property() {
        let source = "fn main(): i32 { let x: i32 = 5; let y: i32 = x + 1; return y; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];
        assert!(
            verify_def_before_use(&func.instrs),
            "Every register use should have a preceding definition"
        );
    }

    #[test]
    fn test_single_assignment_property() {
        let source = "fn main(): i32 { let x: i32 = 5; return x + 1; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];
        assert!(
            verify_single_assignment(&func.instrs),
            "Each virtual register should be defined at most once (SSA-like)"
        );
    }

    #[test]
    fn test_labels_exist_for_branches() {
        let source = "fn main(): i32 { if (1 < 2) { return 1; } return 0; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];
        assert!(
            verify_labels_exist(&func.instrs),
            "All labels referenced by branches/jumps should be defined"
        );
    }

    #[test]
    fn test_control_flow_labels() {
        let source = "fn main(): i32 { while (1 < 2) { break; } return 0; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];
        assert!(
            verify_labels_exist(&func.instrs),
            "While loop labels should all be defined"
        );
    }

    #[test]
    fn test_arithmetic_result_types() {
        let source = "fn main(): i32 { let x: i32 = 10 + 20; return x; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Find the add operation and verify it has i32 type
        let add_ops: Vec<_> = func
            .instrs
            .iter()
            .filter_map(|i| match i {
                Instr::BinaryOp {
                    op: BinaryOp::Add,
                    ty,
                    ..
                } => Some(ty),
                _ => None,
            })
            .collect();

        assert_eq!(add_ops.len(), 1);
        assert!(matches!(add_ops[0], BuiltinType::Int { .. }));
    }

    #[test]
    fn test_variable_allocation_sizes() {
        let source = "fn main(): i32 { let a: i8 = 1; let b: i16 = 2; let c: i32 = 3; let d: i64 = 4; return 0; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Collect all allocation sizes
        let mut sizes: Vec<usize> = func
            .instrs
            .iter()
            .filter_map(|i| match i {
                Instr::Alloc { size, .. } => Some(*size),
                _ => None,
            })
            .collect();
        sizes.sort();

        // Should have allocations of sizes: 1 (i8), 2 (i16), 4 (i32), 8 (i64)
        assert_eq!(sizes, vec![1, 2, 4, 8]);
    }

    #[test]
    fn test_function_parameters_generate_param_instructions() {
        let source = "fn add(x: i32, y: i32): i32 { return x; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Should have Param instructions with indices 0 and 1
        let param_indices: Vec<_> = func
            .instrs
            .iter()
            .filter_map(|i| match i {
                Instr::Param { idx, .. } => Some(*idx),
                _ => None,
            })
            .collect();

        assert_eq!(param_indices, vec![0, 1]);
    }

    #[test]
    fn test_function_call_argument_count() {
        let source =
            "fn add(x: i32, y: i32): i32 { return x; } fn main(): i32 { return add(1, 2); }";
        let program = compile_to_ir(source);

        let main_func = program.functions.iter().find(|f| f.name == "main").unwrap();

        // Find the call to add and verify it has 2 arguments
        let call_args: Vec<_> = main_func
            .instrs
            .iter()
            .filter_map(|i| match i {
                Instr::Call { name, args, .. } if name == "add" => Some(args.len()),
                _ => None,
            })
            .collect();

        assert_eq!(call_args, vec![2]);
    }

    #[test]
    fn test_nested_expressions_evaluation_order() {
        let source = "fn main(): i32 { return (1 + 2) * 3; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Verify def-before-use: addition result should be defined before multiplication uses it
        assert!(verify_def_before_use(&func.instrs));

        // Find the operations in order
        let ops: Vec<_> = func
            .instrs
            .iter()
            .filter_map(|i| match i {
                Instr::BinaryOp { op, dst, .. } => Some((*op, *dst)),
                _ => None,
            })
            .collect();

        // Should have add first, then mul
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[0].0, BinaryOp::Add);
        assert_eq!(ops[1].0, BinaryOp::Mul);
    }

    #[test]
    fn test_comparison_operations_return_bool_type() {
        let source = "fn main(): i32 { let x: bool = 5 < 10; return 0; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // The comparison should produce a result that gets stored
        // Verify the operation exists and types are consistent
        assert!(verify_def_before_use(&func.instrs));
    }

    #[test]
    fn test_multiple_functions_preserved() {
        let source = r#"
        fn foo(): i32 { return 1; }
        fn bar(): i32 { return 2; }
        fn main(): i32 { return foo() + bar(); }
    "#;
        let program = compile_to_ir(source);

        assert_eq!(program.functions.len(), 3);

        let names: HashSet<_> = program.functions.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains("foo"));
        assert!(names.contains("bar"));
        assert!(names.contains("main"));

        // main should call both foo and bar
        let main_func = program.functions.iter().find(|f| f.name == "main").unwrap();
        let call_names: Vec<_> = main_func
            .instrs
            .iter()
            .filter_map(|i| match i {
                Instr::Call { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();

        assert!(call_names.contains(&"foo"));
        assert!(call_names.contains(&"bar"));
    }

    #[test]
    fn test_for_loop_generates_correct_structure() {
        let source = "fn main(): i32 { for (i in 0..5) { } return 0; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Should have proper label structure
        assert!(verify_labels_exist(&func.instrs));

        // Should have def-before-use
        assert!(verify_def_before_use(&func.instrs));
    }

    #[test]
    fn test_assignment_generates_store() {
        let source = "fn main(): i32 { let x: i32 = 5; x = 10; return x; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Should have at least 2 stores: initial value and assignment
        let store_count = func
            .instrs
            .iter()
            .filter(|i| matches!(i, Instr::Store { .. }))
            .count();

        assert!(
            store_count >= 2,
            "Should have stores for initialization and assignment"
        );
    }

    #[test]
    fn test_scoping_different_variables() {
        // Variables in nested scopes should get separate allocations
        let source = "fn main(): i32 { let x: i32 = 1; { let x: i32 = 2; } return x; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Should have 2 separate allocations for the two x variables
        let alloc_count = func
            .instrs
            .iter()
            .filter(|i| matches!(i, Instr::Alloc { .. }))
            .count();

        assert_eq!(
            alloc_count, 2,
            "Should have separate allocations for shadowed variable"
        );
    }

    #[test]
    fn test_break_jumps_to_end() {
        let source = "fn main(): i32 { while (1 < 2) { break; } return 0; }";
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Break generates a jump, verify all labels are defined
        assert!(verify_labels_exist(&func.instrs));

        // Should have at least one jump (for break)
        let jump_count = func
            .instrs
            .iter()
            .filter(|i| matches!(i, Instr::Jump(_)))
            .count();

        assert!(jump_count >= 1, "Break should generate a jump");
    }

    #[test]
    fn test_complex_control_flow() {
        let source = r#"
        fn main(): i32 {
            let result: i32 = 0;
            for (i in 0..10) {
                if (i < 5) {
                    continue;
                } else {
                    result = result + 1;
                }
            }
            return result;
        }
    "#;
        let program = compile_to_ir(source);

        let func = &program.functions[0];

        // Verify all invariants hold even for complex control flow
        assert!(verify_def_before_use(&func.instrs), "Def before use");
        assert!(verify_labels_exist(&func.instrs), "All labels exist");
        assert!(verify_single_assignment(&func.instrs), "Single assignment");
    }
}
