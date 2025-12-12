use crate::backend::platform::PlatformSpec;
use crate::backend::{AsmBuilder, Backend};
use crate::common::BinaryOp;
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

    fn store_vreg(&mut self, dest: Reg, value: PhysReg) {
        match self.alloc.reg_locs.get(&dest).expect("missing vreg loc") {
            Location::Reg(_) => {} // No-op
            Location::Stack(off) => {
                self.asm.emit(&format!("  sw {}, {}(sp)", value, off));
            }
        }
    }

    fn load_imm(&mut self, imm: i32, dest: PhysReg) {
        self.asm.emit(&format!("  li {}, {}", dest, imm));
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

    fn load_vreg_for_write(&mut self, dest: Reg, scratch: PhysReg) -> PhysReg {
        match self.alloc.reg_locs.get(&dest).expect("missing dest loc") {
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
        let (op, ty, des, lhs, rhs) = match instr {
            Instr::BinaryOp {
                op,
                ty,
                des,
                lhs,
                rhs,
            } => (op, *ty, des, lhs, rhs),
            _ => unreachable!(),
        };
        let des_vr = *des;
        let lhs = self.load_operand(lhs, PhysReg::T0);
        let rhs = self.load_operand(rhs, PhysReg::T1);
        let des = self.load_vreg_for_write(*des, PhysReg::T2);
        let temp = PhysReg::T3;
        let signed = match ty {
            BuiltinType::Int { signed, .. } => signed,
            BuiltinType::Bool => Signedness::Unsigned,
            BuiltinType::Char => Signedness::Unsigned,
            _ => panic!("Binary operations for non-integer types are not supported yet"),
        };
        match op {
            BinaryOp::Add => self.emit(&format!("  add {}, {}, {}", des, lhs, rhs)),
            BinaryOp::Sub => self.emit(&format!("  sub {}, {}, {}", des, lhs, rhs)),
            BinaryOp::Mul => self.emit(&format!("  mul {}, {}, {}", des, lhs, rhs)),
            BinaryOp::Div => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  div {}, {}, {}", des, lhs, rhs))
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  divu {}, {}, {}", des, lhs, rhs))
                }
            },
            BinaryOp::Mod => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  rem {}, {}, {}", des, lhs, rhs))
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  remu {}, {}, {}", des, lhs, rhs))
                }
            },
            BinaryOp::Lt => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  slt {}, {}, {}", des, lhs, rhs))
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  sltu {}, {}, {}", des, lhs, rhs))
                }
            },
            BinaryOp::Gt => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  slt {}, {}, {}", des, rhs, lhs))
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  sltu {}, {}, {}", des, rhs, lhs))
                }
            },
            BinaryOp::Le => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  slt {}, {}, {}", des, rhs, lhs));
                    self.emit(&format!("  xori {}, {}, 1", des, des));
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  sltu {}, {}, {}", des, rhs, lhs));
                    self.emit(&format!("  xori {}, {}, 1", des, des));
                }
            },
            BinaryOp::Ge => match signed {
                crate::common::types::Signedness::Signed => {
                    self.emit(&format!("  slt {}, {}, {}", des, lhs, rhs));
                    self.emit(&format!("  xori {}, {}, 1", des, des));
                }
                crate::common::types::Signedness::Unsigned => {
                    self.emit(&format!("  sltu {}, {}, {}", des, lhs, rhs));
                    self.emit(&format!("  xori {}, {}, 1", des, des));
                }
            },
            BinaryOp::Eq => {
                self.emit(&format!("  sub {}, {}, {}", temp, lhs, rhs));
                self.emit(&format!("  seqz {}, {}", des, temp));
            }
            BinaryOp::Ne => {
                self.emit(&format!("  sub {}, {}, {}", temp, lhs, rhs));
                self.emit(&format!("  snez {}, {}", des, temp));
            }
        }
        self.store_vreg(des_vr, des);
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
            Instr::Load { des, addr, ty } => {
                if self.alloc.promoted.contains(addr) {
                    let val_pr = self.load_vreg(*addr, s1);
                    let des_pr = self.load_vreg_for_write(*des, s2);
                    if val_pr != des_pr {
                        self.asm.emit(&format!("  mv {}, {}", des_pr, val_pr));
                    }
                    self.store_vreg(*des, des_pr);
                } else {
                    let addr_pr = self.load_vreg(*addr, s1);
                    let des_pr = self.load_vreg_for_write(*des, s2);
                    let inst = match ty {
                        BuiltinType::Int { width, signed } => match (width, signed) {
                            (IntWidth::W8, Signedness::Signed) => "lb",
                            (IntWidth::W8, Signedness::Unsigned) => "lbu",
                            (IntWidth::W16, Signedness::Signed) => "lh",
                            (IntWidth::W16, Signedness::Unsigned) => "lhu",
                            (IntWidth::W32, Signedness::Signed) => "lw",
                            (IntWidth::W32, Signedness::Unsigned) => "lwu",
                            (IntWidth::W64, _) => "ld",
                        },
                        BuiltinType::Bool => "lbu",
                        BuiltinType::Char => "lwu",
                        _ => panic!("Typed load for non-integer types not supported"),
                    };
                    self.asm
                        .emit(&format!("  {} {}, 0({})", inst, des_pr, addr_pr));
                    self.store_vreg(*des, des_pr);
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
                        _ => panic!("Typed store for non-integer types not supported"),
                    };
                    self.asm
                        .emit(&format!("  {} {}, 0({})", inst, src_pr, addr_pr));
                }
            }
            Instr::Param { idx, des, .. } => {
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
                let des_pr = self.load_vreg_for_write(*des, s1);
                if des_pr != src {
                    self.asm.emit(&format!("  mv {}, {}", des_pr, src));
                }
                self.store_vreg(*des, des_pr);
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
                if let Some(des) = dst {
                    let des_pr = self.load_vreg_for_write(*des, s1);
                    if PhysReg::A0 != des_pr {
                        self.asm.emit(&format!("  mv {}, a0", des_pr));
                    }
                    self.store_vreg(*des, des_pr);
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
            Instr::Alloc { des, .. } => {
                if !self.alloc.promoted.contains(des) {
                    let offset = *self.alloc.alloc_map.get(des).expect("alloc missing");
                    let des_pr = self.load_vreg_for_write(*des, s2);
                    self.asm.emit(&format!("  addi {}, sp, {}", des_pr, offset));
                    self.store_vreg(*des, des_pr);
                }
            }
        }
    }
}
