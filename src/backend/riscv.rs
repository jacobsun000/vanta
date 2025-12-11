use std::collections::HashMap;

use crate::ir::ir::{BinaryOp, Function, Instr, Operand, Program, Reg};

pub struct RiscvBackend {
    stack_map: HashMap<Reg, i64>,
    alloc_map: HashMap<Reg, i64>,
    stack_size: usize,
    instructions: Vec<String>,
}

impl RiscvBackend {
    pub fn new() -> Self {
        Self {
            stack_map: HashMap::new(),
            alloc_map: HashMap::new(),
            stack_size: 0,
            instructions: Vec::new(),
        }
    }

    pub fn generate(&mut self, program: &Program) -> Vec<String> {
        self.instructions.clear();
        program
            .functions
            .iter()
            .for_each(|func| self.emit_func(func));
        self.emit("\n\n.globl _start");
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
        self.emit(&format!("\n\n{}:", func.name));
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
                Instr::Branch { cond, .. } => match cond {
                    Operand::Reg(r) => vec![*r],
                    _ => vec![],
                },
                Instr::Label(_) | Instr::Jump(_) => vec![],
            })
            .map(|Reg(r)| r)
            .max()
            .unwrap_or(0);

        let mut current_offset = -16; // Start after saved s0/ra

        // 1. Assign spill slots for virtual registers (8 bytes each)
        for reg_id in 0..=max_reg {
            current_offset -= 8;
            self.stack_map.insert(Reg(reg_id), current_offset);
        }

        // 2. Assign stack space for Alloc instructions
        for instr in &func.instrs {
            if let Instr::Alloc { des, size } = instr {
                // Align allocation size to 8 bytes
                let alloc_size = (*size as i64 + 7) & !7;
                current_offset -= alloc_size;
                self.alloc_map.insert(*des, current_offset);
            }
        }

        // Calculate total stack size needed, aligned to 16 bytes
        // current_offset is negative relative to s0.
        // sp needs to be at s0 + current_offset (or lower).
        // The prologue already does `addi sp, sp, -16` (setting s0 = old_sp - 16? No, s0 = sp + 16).
        // Prologue:
        //   addi sp, sp, -16
        //   sd ra, 8(sp)
        //   sd s0, 0(sp)
        //   addi s0, sp, 16  <- s0 points to old sp (top of frame)
        //   addi sp, sp, -stack_size
        //
        // Final sp = s0 - 16 - stack_size.
        // We need valid memory down to `s0 + current_offset`.
        // So `s0 - 16 - stack_size` <= `s0 + current_offset`.
        // `-16 - stack_size <= current_offset`
        // `stack_size >= -16 - current_offset`
        // Since `current_offset` starts at -16 and goes down:
        // `stack_size >= -(current_offset + 16)` ?
        // Example: offset = -24 (one reg).
        // stack_size >= -(-24 + 16) = -(-8) = 8.
        //
        // But simply: `stack_size` is the *additional* space allocated.
        // Total used space below s0 is `-current_offset`.
        // 16 bytes are already allocated.
        // So `stack_size` needs to cover `(-current_offset) - 16`.

        let used_size = -current_offset;
        let extra_needed = if used_size > 16 { used_size - 16 } else { 0 };
        self.stack_size = (extra_needed as usize + 15) & !15;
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
                    BinaryOp::Sub => self.emit("  sub t0, t0, t1"),
                    BinaryOp::Mul => self.emit("  mul t0, t0, t1"),
                    BinaryOp::Div => self.emit("  div t0, t0, t1"),
                    BinaryOp::Lt => self.emit("  slt t0, t0, t1"),
                    BinaryOp::Le => {
                        self.emit("  slt t2, t1, t0");
                        self.emit("  xori t0, t2, 1");
                    }
                    BinaryOp::Eq => {
                        self.emit("  xor t2, t0, t1");
                        self.emit("  seqz t0, t2");
                    }
                    BinaryOp::Ne => {
                        self.emit("  xor t2, t0, t1");
                        self.emit("  snez t0, t2");
                    }
                    BinaryOp::Gt => {
                        self.emit("  slt t0, t1, t0");
                    }
                    BinaryOp::Ge => {
                        self.emit("  slt t2, t0, t1");
                        self.emit("  xori t0, t2, 1");
                    }
                }
                self.store_reg("t0", des);
            }
            Instr::Alloc { des, .. } => {
                let offset = self.alloc_map.get(des).unwrap();
                self.emit(&format!("  addi t0, s0, {}", offset));
                self.store_reg("t0", des);
            }
            Instr::Load { des, addr } => {
                self.load_reg("t0", addr);
                self.emit("  lw t1, 0(t0)"); // Load 32-bit int
                self.store_reg("t1", des);
            }
            Instr::Store { src, addr } => {
                self.load_operand("t0", src);
                self.load_reg("t1", addr);
                self.emit("  sw t0, 0(t1)"); // Store 32-bit int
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
            Instr::Label(label) => {
                self.emit(&format!("{}:", label));
            }
            Instr::Jump(label) => {
                self.emit(&format!("  j {}", label));
            }
            Instr::Branch {
                cond,
                then_label,
                else_label,
            } => {
                self.load_operand("t0", cond);
                self.emit(&format!("  bne t0, zero, {}", then_label));
                self.emit(&format!("  j {}", else_label));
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
        self.emit(&format!("  ld {}, {}(s0)", reg, offset));
    }

    fn store_reg(&mut self, reg: &str, r: &Reg) {
        let offset = self.stack_map.get(r).unwrap();
        self.emit(&format!("  sd {}, {}(s0)", reg, offset));
    }
}
