use crate::backend::platform::PlatformSpec;
use crate::backend::{AsmBuilder, Backend};
use crate::common::{BinaryOp, UnaryOp};
use crate::common::types::{BuiltinType, IntWidth, Signedness};
use crate::ir::regalloc::{AllocResult, Location, alloc_regs};
use crate::ir::{Instr, Operand, Program, Reg};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhysReg {
    Zero,
    Ra,
    Sp,
    Gp,
    Tp,
    T0,
    T1,
    T2,
    T3,
    T4,
    T5,
    T6,
    S0,
    S1,
    S2,
    S3,
    S4,
    S5,
    S6,
    S7,
    S8,
    S9,
    S10,
    S11,
    A0,
    A1,
    A2,
    A3,
    A4,
    A5,
    A6,
    A7,
}

impl std::fmt::Display for PhysReg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            PhysReg::Zero => "zero",
            PhysReg::Ra => "ra",
            PhysReg::Sp => "sp",
            PhysReg::Gp => "gp",
            PhysReg::Tp => "tp",
            PhysReg::T0 => "t0",
            PhysReg::T1 => "t1",
            PhysReg::T2 => "t2",
            PhysReg::T3 => "t3",
            PhysReg::T4 => "t4",
            PhysReg::T5 => "t5",
            PhysReg::T6 => "t6",
            PhysReg::S0 => "s0",
            PhysReg::S1 => "s1",
            PhysReg::S2 => "s2",
            PhysReg::S3 => "s3",
            PhysReg::S4 => "s4",
            PhysReg::S5 => "s5",
            PhysReg::S6 => "s6",
            PhysReg::S7 => "s7",
            PhysReg::S8 => "s8",
            PhysReg::S9 => "s9",
            PhysReg::S10 => "s10",
            PhysReg::S11 => "s11",
            PhysReg::A0 => "a0",
            PhysReg::A1 => "a1",
            PhysReg::A2 => "a2",
            PhysReg::A3 => "a3",
            PhysReg::A4 => "a4",
            PhysReg::A5 => "a5",
            PhysReg::A6 => "a6",
            PhysReg::A7 => "a7",
        };
        write!(f, "{}", s)
    }
}

pub const ALLOCATABLE_REGS: [PhysReg; 11] = [
    PhysReg::A0,
    PhysReg::A1,
    PhysReg::A2,
    PhysReg::A3,
    PhysReg::A4,
    PhysReg::A5,
    PhysReg::A6,
    PhysReg::A7,
    PhysReg::T4,
    PhysReg::T5,
    PhysReg::T6,
];

pub struct RiscvBackend<'a> {
    alloc: AllocResult<PhysReg>,
    asm: &'a mut AsmBuilder,
    #[allow(dead_code)]
    platform: PlatformSpec,
}

impl<'a> Backend for RiscvBackend<'a> {
    fn generate(program: &Program, platform: &PlatformSpec) -> Vec<String> {
        let mut asm = AsmBuilder::default();
        program.functions.iter().for_each(|func| {
            let mut codegen = RiscvBackend {
                alloc: alloc_regs(&func.instrs, ALLOCATABLE_REGS.as_ref()),
                asm: &mut asm,
                platform: platform.clone(),
            };

            codegen.emit(&format!("{}:", func.name));
            codegen.emit_prologue();
            codegen.emit("  # Body");
            for instr in &func.instrs {
                codegen.emit_instr(instr);
            }
        });

        asm.emit("\n\n.globl _start");
        asm.emit("_start:");
        asm.emit("  call main");
        asm.emit("  li a7, 93");
        asm.emit("  ecall");
        asm.into_vec()
    }
}

impl<'a> RiscvBackend<'a> {
    fn load_vreg(&mut self, vr: Reg, scratch: PhysReg) -> PhysReg {
        match self.alloc.reg_locs.get(&vr).expect("missing vreg loc") {
            Location::Reg(pr) => *pr,
            Location::Stack(off) => {
                self.asm.emit(&format!("  lw {}, {}(sp)", scratch, off));
                scratch
            }
        }
    }

    fn store_vreg(&mut self, dst: Reg, value: PhysReg) {
        match self.alloc.reg_locs.get(&dst).expect("missing vreg loc") {
            Location::Reg(_) => {} // No-op
            Location::Stack(off) => {
                self.asm.emit(&format!("  sw {}, {}(sp)", value, off));
            }
        }
    }

    fn load_imm(&mut self, imm: i32, dst: PhysReg) {
        self.asm.emit(&format!("  li {}, {}", dst, imm));
    }

    fn load_operand(&mut self, op: &Operand, scratch: PhysReg) -> PhysReg {
        match op {
            Operand::Imm(imm) => {
                self.load_imm(*imm, scratch);
                scratch
            }
            Operand::Reg(r) => self.load_vreg(*r, scratch),
        }
    }

    fn load_vreg_for_write(&mut self, dst: Reg, scratch: PhysReg) -> PhysReg {
        match self.alloc.reg_locs.get(&dst).expect("missing dst loc") {
            Location::Reg(pr) => *pr,
            Location::Stack(_) => scratch,
        }
    }

    fn emit(&mut self, s: &str) {
        self.asm.emit(s);
    }

    fn emit_prologue(&mut self) {
        self.asm.emit("  # Prologue");
        let total_frame_size = self.alloc.frame_size + 16;
        self.asm
            .emit(&format!("  addi sp, sp, -{}", total_frame_size));
        self.asm
            .emit(&format!("  sd ra, {}(sp)", total_frame_size - 8));
        self.asm
            .emit(&format!("  sd s0, {}(sp)", total_frame_size - 16));
        self.asm
            .emit(&format!("  addi s0, sp, {}", total_frame_size));
    }

    fn emit_epilogue(&mut self) {
        self.asm.emit("  # Epilogue");
        let total_frame_size = self.alloc.frame_size + 16;
        self.asm
            .emit(&format!("  ld s0, {}(sp)", total_frame_size - 16));
        self.asm
            .emit(&format!("  ld ra, {}(sp)", total_frame_size - 8));
        self.asm
            .emit(&format!("  addi sp, sp, {}", total_frame_size));
        self.asm.emit("  ret");
    }

    fn emit_binary_op(&mut self, instr: &Instr) {
        let (op, ty, dst, lhs, rhs) = match instr {
            Instr::BinaryOp {
                op,
                ty,
                dst,
                lhs,
                rhs,
            } => (op, ty.clone(), dst, lhs, rhs),
            _ => unreachable!(),
        };
        let dst_vr = *dst;
        let lhs = self.load_operand(lhs, PhysReg::T0);
        let rhs = self.load_operand(rhs, PhysReg::T1);
        let dst = self.load_vreg_for_write(*dst, PhysReg::T2);
        let temp = PhysReg::T3;
        let signed = match ty {
            BuiltinType::Int { signed, .. } => signed,
            BuiltinType::Bool => Signedness::Unsigned,
            BuiltinType::Char => Signedness::Unsigned,
            _ => panic!("Binary operations for non-integer types are not supported yet"),
        };
        match op {
            BinaryOp::Add => self.emit(&format!("  add {}, {}, {}", dst, lhs, rhs)),
            BinaryOp::Sub => self.emit(&format!("  sub {}, {}, {}", dst, lhs, rhs)),
            BinaryOp::Mul => self.emit(&format!("  mul {}, {}, {}", dst, lhs, rhs)),
            BinaryOp::Div => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  div {}, {}, {}", dst, lhs, rhs))
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  divu {}, {}, {}", dst, lhs, rhs))
                }
            },
            BinaryOp::Mod => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  rem {}, {}, {}", dst, lhs, rhs))
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  remu {}, {}, {}", dst, lhs, rhs))
                }
            },
            BinaryOp::Lt => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  slt {}, {}, {}", dst, lhs, rhs))
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  sltu {}, {}, {}", dst, lhs, rhs))
                }
            },
            BinaryOp::Gt => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  slt {}, {}, {}", dst, rhs, lhs))
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  sltu {}, {}, {}", dst, rhs, lhs))
                }
            },
            BinaryOp::Le => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  slt {}, {}, {}", dst, rhs, lhs));
                    self.emit(&format!("  xori {}, {}, 1", dst, dst));
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  sltu {}, {}, {}", dst, rhs, lhs));
                    self.emit(&format!("  xori {}, {}, 1", dst, dst));
                }
            },
            BinaryOp::Ge => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  slt {}, {}, {}", dst, lhs, rhs));
                    self.emit(&format!("  xori {}, {}, 1", dst, dst));
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  sltu {}, {}, {}", dst, lhs, rhs));
                    self.emit(&format!("  xori {}, {}, 1", dst, dst));
                }
            },
            BinaryOp::Eq => {
                self.emit(&format!("  sub {}, {}, {}", temp, lhs, rhs));
                self.emit(&format!("  seqz {}, {}", dst, temp));
            }
            BinaryOp::Ne => {
                self.emit(&format!("  sub {}, {}, {}", temp, lhs, rhs));
                self.emit(&format!("  snez {}, {}", dst, temp));
            }
            BinaryOp::BitAnd => self.emit(&format!("  and {}, {}, {}", dst, lhs, rhs)),
            BinaryOp::BitOr => self.emit(&format!("  or {}, {}, {}", dst, lhs, rhs)),
            BinaryOp::BitXor => self.emit(&format!("  xor {}, {}, {}", dst, lhs, rhs)),
            BinaryOp::Shl => self.emit(&format!("  sll {}, {}, {}", dst, lhs, rhs)),
            BinaryOp::Shr => match signed {
                Signedness::Signed => self.emit(&format!("  sra {}, {}, {}", dst, lhs, rhs)),
                Signedness::Unsigned => self.emit(&format!("  srl {}, {}, {}", dst, lhs, rhs)),
            },
            // Logic And/Or are handled via control flow in IR gen, should not appear here
            BinaryOp::And | BinaryOp::Or => unreachable!("Logical ops should be desugared"),
        }
        self.store_vreg(dst_vr, dst);
    }

    fn emit_unary_op(&mut self, instr: &Instr) {
         let (op, dst, src) = match instr {
             Instr::UnaryOp { op, dst, src, .. } => (op, dst, src),
             _ => unreachable!(),
         };
         let dst_vr = *dst;
         let src_reg = self.load_operand(src, PhysReg::T0);
         let dst_reg = self.load_vreg_for_write(*dst, PhysReg::T1);

         match op {
             UnaryOp::Neg => self.emit(&format!("  neg {}, {}", dst_reg, src_reg)),
             UnaryOp::Not => self.emit(&format!("  seqz {}, {}", dst_reg, src_reg)), // !x == (x == 0)
             UnaryOp::BitNot => self.emit(&format!("  not {}, {}", dst_reg, src_reg)),
         }
         self.store_vreg(dst_vr, dst_reg);
    }

    fn emit_instr(&mut self, instr: &Instr) {
        let a0 = PhysReg::A0;
        let s1 = PhysReg::T0;
        let s2 = PhysReg::T1;

        match instr {
            Instr::Label(l) => self.asm.emit(&format!("{}:", l)),
            Instr::Jump(l) => self.asm.emit(&format!("  j {}", l)),
            Instr::Branch {
                cond,
                then_label,
                else_label,
            } => {
                let cond = self.load_operand(cond, s1);
                self.asm.emit(&format!("  bnez {}, {}", cond, then_label));
                self.asm.emit(&format!("  j {}", else_label));
            }
            Instr::Load { dst, addr, ty } => {
                if self.alloc.promoted.contains(addr) {
                    let val_pr = self.load_vreg(*addr, s1);
                    let dst_pr = self.load_vreg_for_write(*dst, s2);
                    if val_pr != dst_pr {
                        self.asm.emit(&format!("  mv {}, {}", dst_pr, val_pr));
                    }
                    self.store_vreg(*dst, dst_pr);
                } else {
                    let addr_pr = self.load_vreg(*addr, s1);
                    let dst_pr = self.load_vreg_for_write(*dst, s2);
                    let inst = match ty {
                        BuiltinType::Int { width, signed } => match (width, signed) {
                            (IntWidth::W8, Signedness::Signed) => "lb",
                            (IntWidth::W8, Signedness::Unsigned) => "lbu",
                            (IntWidth::W16, Signedness::Signed) => "lh",
                            (IntWidth::W16, Signedness::Unsigned) => "lhu",
                            (IntWidth::W32, Signedness::Signed) => "lw",
                            (IntWidth::W32, Signedness::Unsigned) => "lwu",
                            (IntWidth::W64, _) => "ld",
                            _ => panic!("Unsupported integer width/signedness combination for load"),
                        },
                        BuiltinType::Bool => "lbu",
                        BuiltinType::Char => "lwu",
                        BuiltinType::Array { .. } => "ld", // Load the array base address
                        _ => panic!("Typed load for unsupported type"),
                    };
                    self.asm
                        .emit(&format!("  {} {}, 0({})", inst, dst_pr, addr_pr));
                    self.store_vreg(*dst, dst_pr);
                }
            }
            Instr::Store { src, addr, ty } => {
                if self.alloc.promoted.contains(addr) {
                    let src_pr = self.load_operand(src, s1);
                    let addr_pr = self.load_vreg_for_write(*addr, s2);
                    if src_pr != addr_pr {
                        self.asm.emit(&format!("  mv {}, {}", addr_pr, src_pr));
                    }
                    self.store_vreg(*addr, addr_pr);
                } else {
                    let src_pr = self.load_operand(src, s1);
                    let addr_pr = self.load_vreg(*addr, s2);
                    let inst = match ty {
                        BuiltinType::Int {
                            width: IntWidth::W8,
                            ..
                        }
                        | BuiltinType::Bool => "sb",
                        BuiltinType::Int {
                            width: IntWidth::W16,
                            ..
                        } => "sh",
                        BuiltinType::Int {
                            width: IntWidth::W32,
                            ..
                        }
                        | BuiltinType::Char => "sw",
                        BuiltinType::Int {
                            width: IntWidth::W64,
                            ..
                        } => "sd",
                        BuiltinType::Char => "sw",
                        BuiltinType::Array { .. } => "sd", // Store the array base address
                        _ => panic!("Typed store for unsupported type"),
                    };
                    self.asm
                        .emit(&format!("  {} {}, 0({})", inst, src_pr, addr_pr));
                }
            }
            Instr::Param { idx, dst, .. } => {
                let src = match idx {
                    0 => PhysReg::A0,
                    1 => PhysReg::A1,
                    2 => PhysReg::A2,
                    3 => PhysReg::A3,
                    4 => PhysReg::A4,
                    5 => PhysReg::A5,
                    6 => PhysReg::A6,
                    7 => PhysReg::A7,
                    _ => panic!("Only up to 8 function parameters supported"),
                };
                let dst_pr = self.load_vreg_for_write(*dst, s1);
                if dst_pr != src {
                    self.asm.emit(&format!("  mv {}, {}", dst_pr, src));
                }
                self.store_vreg(*dst, dst_pr);
            }
            Instr::Call {
                name, args, dst, ..
            } => {
                let arg_regs = [
                    PhysReg::A0,
                    PhysReg::A1,
                    PhysReg::A2,
                    PhysReg::A3,
                    PhysReg::A4,
                    PhysReg::A5,
                    PhysReg::A6,
                    PhysReg::A7,
                ];
                for (i, arg) in args.iter().enumerate() {
                    let target = *arg_regs
                        .get(i)
                        .unwrap_or_else(|| panic!("Only up to 8 call arguments supported"));
                    let loaded = self.load_operand(arg, s1);
                    if loaded != target {
                        self.asm.emit(&format!("  mv {}, {}", target, loaded));
                    }
                }
                self.asm.emit(&format!("  call {}", name));
                if let Some(dst) = dst {
                    let dst_pr = self.load_vreg_for_write(*dst, s1);
                    if PhysReg::A0 != dst_pr {
                        self.asm.emit(&format!("  mv {}, a0", dst_pr));
                    }
                    self.store_vreg(*dst, dst_pr);
                }
            }
            Instr::Ret(v) => {
                if let Some(op) = v {
                    let r = self.load_operand(op, a0);
                    if r != PhysReg::A0 {
                        self.asm.emit(&format!("  mv a0, {}", r));
                    }
                }
                self.emit_epilogue();
            }
            Instr::BinaryOp { .. } => self.emit_binary_op(instr),
            Instr::UnaryOp { .. } => self.emit_unary_op(instr),
            Instr::Alloc { dst, .. } => {
                if !self.alloc.promoted.contains(dst) {
                    let offset = *self.alloc.alloc_map.get(dst).expect("alloc missing");
                    let dst_pr = self.load_vreg_for_write(*dst, s2);
                    self.asm.emit(&format!("  addi {}, sp, {}", dst_pr, offset));
                    self.store_vreg(*dst, dst_pr);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::{IntWidth, Signedness};
    use crate::ir::{Function, Label};

    #[test]
    fn test_allocatable_regs_correctness() {
        // Verify allocatable registers don't include special-purpose ones
        assert!(!ALLOCATABLE_REGS.contains(&PhysReg::Zero), "Zero register should not be allocatable");
        assert!(!ALLOCATABLE_REGS.contains(&PhysReg::Sp), "Stack pointer should not be allocatable");
        assert!(!ALLOCATABLE_REGS.contains(&PhysReg::Ra), "Return address should not be allocatable");

        // Should include argument registers
        assert!(ALLOCATABLE_REGS.contains(&PhysReg::A0), "A0 should be allocatable");
        assert!(ALLOCATABLE_REGS.len() > 5, "Should have sufficient allocatable registers");
    }

    #[test]
    fn test_signedness_handling() {
        let platform = PlatformSpec::riscv64();

        // Signed division
        let signed_prog = Program {
            functions: vec![Function {
                name: "test".to_string(),
                instrs: vec![
                    Instr::BinaryOp {
                        op: BinaryOp::Div,
                        ty: BuiltinType::Int { width: IntWidth::W32, signed: Signedness::Signed },
                        dst: Reg(0),
                        lhs: Operand::Imm(10),
                        rhs: Operand::Imm(2),
                    },
                    Instr::Ret(Some(Operand::Reg(Reg(0)))),
                ],
            }],
        };
        let signed_asm = RiscvBackend::generate(&signed_prog, &platform);

        // Unsigned division
        let unsigned_prog = Program {
            functions: vec![Function {
                name: "test".to_string(),
                instrs: vec![
                    Instr::BinaryOp {
                        op: BinaryOp::Div,
                        ty: BuiltinType::Int { width: IntWidth::W32, signed: Signedness::Unsigned },
                        dst: Reg(0),
                        lhs: Operand::Imm(10),
                        rhs: Operand::Imm(2),
                    },
                    Instr::Ret(Some(Operand::Reg(Reg(0)))),
                ],
            }],
        };
        let unsigned_asm = RiscvBackend::generate(&unsigned_prog, &platform);

        // Verify different instructions for signed vs unsigned
        assert!(signed_asm.iter().any(|l| l.contains("div ")), "Signed should use div");
        assert!(unsigned_asm.iter().any(|l| l.contains("divu")), "Unsigned should use divu");
    }

    #[test]
    fn test_control_flow_labels() {
        let platform = PlatformSpec::riscv64();
        let program = Program {
            functions: vec![Function {
                name: "test".to_string(),
                instrs: vec![
                    Instr::Branch {
                        cond: Operand::Reg(Reg(0)),
                        then_label: Label(1),
                        else_label: Label(2),
                    },
                    Instr::Label(Label(1)),
                    Instr::Jump(Label(3)),
                    Instr::Label(Label(2)),
                    Instr::Label(Label(3)),
                    Instr::Ret(None),
                ],
            }],
        };

        let asm = RiscvBackend::generate(&program, &platform);

        // All labels should appear exactly once
        assert_eq!(asm.iter().filter(|l| l.contains(".L1:")).count(), 1);
        assert_eq!(asm.iter().filter(|l| l.contains(".L2:")).count(), 1);
        assert_eq!(asm.iter().filter(|l| l.contains(".L3:")).count(), 1);
    }

    #[test]
    fn test_calling_convention() {
        let platform = PlatformSpec::riscv64();
        let program = Program {
            functions: vec![Function {
                name: "test".to_string(),
                instrs: vec![
                    Instr::Param { idx: 0, dst: Reg(0), ty: BuiltinType::Int { width: IntWidth::W32, signed: Signedness::Signed } },
                    Instr::Param { idx: 1, dst: Reg(1), ty: BuiltinType::Int { width: IntWidth::W32, signed: Signedness::Signed } },
                    Instr::BinaryOp {
                        op: BinaryOp::Add,
                        ty: BuiltinType::Int { width: IntWidth::W32, signed: Signedness::Signed },
                        dst: Reg(2),
                        lhs: Operand::Reg(Reg(0)),
                        rhs: Operand::Reg(Reg(1)),
                    },
                    Instr::Ret(Some(Operand::Reg(Reg(2)))),
                ],
            }],
        };

        let asm = RiscvBackend::generate(&program, &platform);

        // Parameters come from a0, a1 (argument registers)
        // Result goes to a0 (return register)
        // Prologue and epilogue should be present
        assert!(asm.iter().any(|l| l.contains("# Prologue")));
        assert!(asm.iter().any(|l| l.contains("# Epilogue")));
        assert!(asm.iter().any(|l| l.trim() == "ret"));
    }

    #[test]
    fn test_start_section_correctness() {
        let platform = PlatformSpec::riscv64();
        let program = Program {
            functions: vec![Function {
                name: "main".to_string(),
                instrs: vec![Instr::Ret(Some(Operand::Imm(42)))],
            }],
        };

        let asm = RiscvBackend::generate(&program, &platform);

        // _start should: call main, move result to a0, exit via syscall
        let start_idx = asm.iter().position(|l| l.contains("_start:")).expect("Missing _start");
        let after_start: Vec<_> = asm.iter().skip(start_idx).take(10).collect();

        assert!(after_start.iter().any(|l| l.contains("call main")), "Missing call to main");
        assert!(after_start.iter().any(|l| l.contains("li a7, 93")), "Missing exit syscall number");
        assert!(after_start.iter().any(|l| l.contains("ecall")), "Missing ecall instruction");
    }

    #[test]
    fn test_all_arithmetic_ops_generate() {
        let platform = PlatformSpec::riscv64();

        let ops = vec![
            (BinaryOp::Add, "add"),
            (BinaryOp::Sub, "sub"),
            (BinaryOp::Mul, "mul"),
        ];

        for (op, expected_instr) in ops {
            let program = Program {
                functions: vec![Function {
                    name: "test".to_string(),
                    instrs: vec![
                        Instr::BinaryOp {
                            op,
                            ty: BuiltinType::Int { width: IntWidth::W32, signed: Signedness::Signed },
                            dst: Reg(0),
                            lhs: Operand::Imm(1),
                            rhs: Operand::Imm(2),
                        },
                        Instr::Ret(Some(Operand::Reg(Reg(0)))),
                    ],
                }],
            };

            let asm = RiscvBackend::generate(&program, &platform);
            assert!(asm.iter().any(|l| l.trim().starts_with(expected_instr)),
                    "Missing {} instruction for {:?}", expected_instr, op);
        }
    }

    #[test]
    fn test_comparison_ops_generate() {
        let platform = PlatformSpec::riscv64();

        // Test that comparisons generate appropriate RISC-V instructions
        let lt_prog = Program {
            functions: vec![Function {
                name: "test".to_string(),
                instrs: vec![
                    Instr::BinaryOp {
                        op: BinaryOp::Lt,
                        ty: BuiltinType::Int { width: IntWidth::W32, signed: Signedness::Signed },
                        dst: Reg(0),
                        lhs: Operand::Imm(1),
                        rhs: Operand::Imm(2),
                    },
                    Instr::Ret(Some(Operand::Reg(Reg(0)))),
                ],
            }],
        };

        let asm = RiscvBackend::generate(&lt_prog, &platform);
        assert!(asm.iter().any(|l| l.trim().starts_with("slt")), "Missing slt for less-than");
    }
}
