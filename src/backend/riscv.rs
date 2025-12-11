use std::collections::HashMap;

use crate::ir::ir::{BinaryOp, Function, Instr, Operand, Reg};

pub struct RiscvBackend {
    stack_map: HashMap<Reg, i64>,
    stack_size: usize,
    instructions: Vec<String>,
}

impl RiscvBackend {
    pub fn new() -> Self {
        Self {
            stack_map: HashMap::new(),
            stack_size: 0,
            instructions: Vec::new(),
        }
    }

    pub fn generate(&mut self, func: &Function) -> Vec<String> {
        self.instructions.clear();
        self.emit_func(func);
        self.emit("  .globl _start");
        self.emit("_start:");
        self.emit("  call main");
        self.emit("  mv a0, a0");
        self.emit("  li a7, 93");
        self.emit("  ecall");
        self.instructions.clone()
    }

    fn emit_func(&mut self, func: &Function) {
        self.analyze_stack(func);

        // 1. Prologue
        self.emit(&format!("{}:", func.name));
        self.emit("  # Prologue");
        // Save return address and old frame pointer
        self.emit("  addi sp, sp, -16");
        self.emit("  sd ra, 8(sp)");
        self.emit("  sd s0, 0(sp)");
        self.emit("  addi s0, sp, 16");
        // Offset stack pointer for local variables
        self.emit(&format!("  addi sp, sp, -{}", self.stack_size));

        // 2. Body
        self.emit("  # Body");
        for instr in &func.instrs {
            self.emit_instr(instr);
        }
    }

    fn analyze_stack(&mut self, func: &Function) {
        let max_reg = func
            .instrs
            .iter()
            .flat_map(|instr| match instr {
                Instr::BinaryOp { des, lhs, rhs, .. } => {
                    let mut regs = vec![*des];
                    if let Operand::Reg(r) = lhs {
                        regs.push(*r);
                    }
                    if let Operand::Reg(r) = rhs {
                        regs.push(*r);
                    }
                    regs
                }
                Instr::Alloc { des, .. } => vec![*des],
                Instr::Load { des, addr } => vec![*des, *addr],
                Instr::Store { addr, .. } => vec![*addr],
                Instr::Ret(op) => match op {
                    Some(Operand::Reg(r)) => vec![*r],
                    _ => vec![],
                },
            })
            .map(|Reg(r)| r)
            .max()
            .unwrap_or(0);

        for reg_id in 0..=max_reg {
            let offset = -4 * (reg_id as i64 + 1);
            self.stack_map.insert(Reg(reg_id), offset);
        }

        let raw_size = (max_reg + 1) * 4;
        self.stack_size = raw_size.div_ceil(16) * 16;
    }

    pub fn emit(&mut self, s: &str) {
        self.instructions.push(s.into());
    }

    fn emit_instr(&mut self, instr: &Instr) {
        // log the instruction as a comment for now
        self.emit(&format!("  # {:?}", instr));

        match instr {
            Instr::BinaryOp { op, des, lhs, rhs } => {
                self.load_operand("t0", lhs);
                self.load_operand("t1", rhs);
                match op {
                    BinaryOp::Add => self.emit("  add t0, t0, t1"),
                    _ => unimplemented!("Not implemented operation {:?}", op),
                }
                self.store_reg("t0", des);
            }
            Instr::Alloc { des, .. } => {
                let offset = self.stack_map.get(des).unwrap();
                self.emit(&format!("  addi t0, s0, {}", offset));
                self.store_reg("t0", des);
            }
            Instr::Load { des, addr } => {
                self.load_reg("t0", addr);
                self.emit("  lw t1, 0(t0)");
                self.store_reg("t1", des);
            }
            Instr::Store { src, addr } => {
                self.load_operand("t0", src);
                self.load_reg("t1", addr);
                self.emit("  sw t0, 0(t1)");
            }
            Instr::Ret(val) => {
                if let Some(v) = val {
                    self.load_operand("a0", v);
                }
                self.emit("  # Epilogue");
                self.emit(&format!("  addi sp, sp, {}", self.stack_size));
                self.emit("  ld s0, 0(sp)");
                self.emit("  ld ra, 8(sp)");
                self.emit("  addi sp, sp, 16");
                self.emit("  ret");
            }
            _ => {
                self.emit("  # Instruction not implemented yet");
            }
        }
    }

    fn load_operand(&mut self, reg: &str, op: &Operand) {
        match op {
            Operand::Imm(val) => {
                self.emit(&format!("  li {}, {}", reg, val));
            }
            Operand::Reg(r) => self.load_reg(reg, r),
        }
    }

    fn load_reg(&mut self, reg: &str, r: &Reg) {
        let offset = self.stack_map.get(r).unwrap();
        self.emit(&format!("  lw {}, {}(s0)", reg, offset));
    }

    fn store_reg(&mut self, reg: &str, r: &Reg) {
        let offset = self.stack_map.get(r).unwrap();
        self.emit(&format!("  sw {}, {}(s0)", reg, offset));
    }
}
