use crate::backend::AsmBuilder;
use std::collections::{HashMap, HashSet};

use crate::ir::ir::{BinaryOp, Instr, Operand, Program, Reg};

#[derive(Debug, Clone, Copy)]
pub struct LiveRange {
    pub reg: Reg,
    pub start: usize,
    pub end: usize,
}

fn compute_live_ranges(instrs: &[Instr], promoted: &HashSet<Reg>) -> Vec<LiveRange> {
    let mut first: HashMap<Reg, usize> = HashMap::new();
    let mut last: HashMap<Reg, usize> = HashMap::new();

    let mut update_range = |r: Reg, i: usize| {
        first.entry(r).or_insert(i);
        last.insert(r, i);
    };

    for (i, instr) in instrs.iter().enumerate() {
        match instr {
            Instr::Store { src, addr } if promoted.contains(addr) => {
                if let Operand::Reg(r) = src {
                    update_range(*r, i);
                }
                update_range(*addr, i);
            }
            Instr::Load { des, addr } if promoted.contains(addr) => {
                update_range(*addr, i);
                update_range(*des, i);
            }
            Instr::Alloc { des, .. } if promoted.contains(des) => {
                update_range(*des, i);
            }
            _ => {
                instr.uses(&mut |r| update_range(r, i));
                instr.defs(&mut |r| update_range(r, i));
            }
        }
    }
    first
        .into_iter()
        .map(|(r, s)| LiveRange {
            reg: r,
            start: s,
            end: *last.get(&r).unwrap_or(&s),
        })
        .collect()
}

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
    // We use a0-a7 and t4-t6.
    // t0-t3 are reserved for scratch registers in codegen.
    // s0-s11 are callee-saved, we skip them for now to avoid save/restore logic.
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

pub enum Location {
    Reg(PhysReg),
    Stack(usize), // Positive offset from SP
}

pub struct AllocResult {
    pub reg_locs: HashMap<Reg, Location>,
    pub alloc_map: HashMap<Reg, usize>, // Map from Alloc-defined Reg to stack offset
    pub frame_size: usize,
    pub promoted: HashSet<Reg>,
}

struct Interval {
    reg: Reg,
    start: usize,
    end: usize,
    loc: Option<Location>,
}

fn alloc_regs(instrs: &[Instr], available: &[PhysReg]) -> AllocResult {
    // 1. Analyze Alloc instructions
    let mut alloc_map = HashMap::new();
    let mut promoted = HashSet::new();
    let mut next_stack_offset = 0;

    for instr in instrs {
        if let Instr::Alloc { des, size } = instr {
            if *size <= 8 {
                promoted.insert(*des);
            } else {
                alloc_map.insert(*des, next_stack_offset);
                next_stack_offset += size;
            }
        }
    }

    // Compute live ranges
    let live_ranges = compute_live_ranges(instrs, &promoted);

    // Transform live ranges into intervals
    let mut intervals: Vec<Interval> = live_ranges
        .into_iter()
        .map(|lr| Interval {
            reg: lr.reg,
            start: lr.start,
            end: lr.end,
            loc: None,
        })
        .collect();

    // Sort by start
    intervals.sort_by_key(|iv| iv.start);
    let mut active: Vec<usize> = Vec::new(); // indices of intervals
    let mut free_regs: Vec<PhysReg> = available.to_vec();

    let cmp_end =
        |a: &usize, b: &usize, intervals: &Vec<Interval>| intervals[*a].end.cmp(&intervals[*b].end);

    for i in 0..intervals.len() {
        let cur_start = intervals[i].start;
        // Remove expired intervals and free their registers
        let mut j = 0;
        while j < active.len() {
            let idx = active[j];
            if intervals[idx].end < cur_start {
                if let Some(Location::Reg(pr)) = intervals[idx].loc {
                    free_regs.push(pr);
                }
                active.remove(j);
            } else {
                j += 1;
            }
        }
        // Assign location to current interval
        if let Some(pr) = free_regs.pop() {
            intervals[i].loc = Some(Location::Reg(pr));
            active.push(i);
        } else {
            // No free registers, need to spill
            if let Some((spill_idx, _)) = active
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| cmp_end(&a, &b, &intervals))
            {
                let spill_idx = active[spill_idx];
                if intervals[spill_idx].end > intervals[i].end {
                    // Case 1: Spill the active interval and reallocate its register
                    let spilled_pr = match intervals[spill_idx].loc {
                        Some(Location::Reg(pr)) => pr,
                        _ => unreachable!(),
                    };
                    // Allocate stack slot for spilled interval
                    intervals[spill_idx].loc = Some(Location::Stack(next_stack_offset));
                    next_stack_offset += 8; // Assume 8 byte spill slots for simplicity

                    // Use its register for current interval
                    intervals[i].loc = Some(Location::Reg(spilled_pr));
                    // Put current interval into active
                    active.retain(|&x| x != spill_idx);
                    active.push(i);
                } else {
                    // Case 2: Current interval is shallower, spill it
                    intervals[i].loc = Some(Location::Stack(next_stack_offset));
                    next_stack_offset += 8;
                }
            } else {
                // unreachable if available regs > 0, but safe fallback
                intervals[i].loc = Some(Location::Stack(next_stack_offset));
                next_stack_offset += 8;
            }
        }
    }
    // Collect location results of intervals
    let mut reg_locs = HashMap::new();
    for it in intervals {
        reg_locs.insert(it.reg, it.loc.expect("every interval must have a loc"));
    }
    // Ensure 16-byte alignment for the frame
    let frame_size = if next_stack_offset % 16 == 0 {
        next_stack_offset
    } else {
        (next_stack_offset / 16 + 1) * 16
    };

    AllocResult {
        reg_locs,
        alloc_map,
        frame_size,
        promoted,
    }
}

pub struct Codegen<'a> {
    alloc: AllocResult,
    asm: &'a mut AsmBuilder,
}

impl<'a> Codegen<'a> {
    pub fn generate(program: &Program) -> Vec<String> {
        let mut asm = AsmBuilder::new();
        program.functions.iter().for_each(|func| {
            let mut codegen = Codegen {
                alloc: alloc_regs(&func.instrs, ALLOCATABLE_REGS.as_ref()),
                asm: &mut asm,
            };

            codegen.emit(&format!("{}:", func.name));
            codegen.emit_prologue();
            codegen.emit("  # Body");
            for instr in &func.instrs {
                codegen.emit_instr(instr);
            }
            codegen.emit_epilogue();
        });

        asm.emit("\n\n.globl _start");
        asm.emit("_start:");
        asm.emit("  call main");
        asm.emit("  li a7, 93");
        asm.emit("  ecall");
        asm.into_vec()
    }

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
            Location::Reg(_) => {} // No-op if destination is a register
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
            Location::Stack(_) => scratch, // If dest is on stack, use scratch reg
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
        let (op, des, lhs, rhs) = match instr {
            Instr::BinaryOp { op, des, lhs, rhs } => (op, des, lhs, rhs),
            _ => unreachable!(),
        };
        let des_vr = *des;
        let lhs = self.load_operand(lhs, PhysReg::T0);
        let rhs = self.load_operand(rhs, PhysReg::T1);
        let des = self.load_vreg_for_write(*des, PhysReg::T2);
        let temp = PhysReg::T3;
        match op {
            BinaryOp::Add => self.emit(&format!("  add {}, {}, {}", des, lhs, rhs)),
            BinaryOp::Sub => self.emit(&format!("  sub {}, {}, {}", des, lhs, rhs)),
            BinaryOp::Mul => self.emit(&format!("  mul {}, {}, {}", des, lhs, rhs)),
            BinaryOp::Div => self.emit(&format!("  div {}, {}, {}", des, lhs, rhs)),
            BinaryOp::Lt => self.emit(&format!("  slt {}, {}, {}", des, lhs, rhs)),
            BinaryOp::Gt => self.emit(&format!("  slt {}, {}, {}", des, rhs, lhs)),
            BinaryOp::Le => {
                self.emit(&format!("  slt {}, {}, {}", des, rhs, lhs));
                self.emit(&format!("  xori {}, {}, 1", des, des));
            }
            BinaryOp::Ge => {
                self.emit(&format!("  slt {}, {}, {}", des, lhs, rhs));
                self.emit(&format!("  xori {}, {}, 1", des, des));
            }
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
                // logic: if cond != 0, goto then. else goto else.
                self.asm.emit(&format!("  bnez {}, {}", cond, then_label));
                self.asm.emit(&format!("  j {}", else_label));
            }
            Instr::Load { des, addr } => {
                if self.alloc.promoted.contains(addr) {
                    // addr is now the value (register). Move it to des.
                    let val_pr = self.load_vreg(*addr, s1);
                    let des_pr = self.load_vreg_for_write(*des, s2);
                    if val_pr != des_pr {
                        self.asm.emit(&format!("  mv {}, {}", des_pr, val_pr));
                    }
                    self.store_vreg(*des, des_pr);
                } else {
                    let addr_pr = self.load_vreg(*addr, s1);
                    let des_pr = self.load_vreg_for_write(*des, s2);
                    self.asm.emit(&format!("  lw {}, 0({})", des_pr, addr_pr));
                    self.store_vreg(*des, des_pr);
                }
            }
            Instr::Store { src, addr } => {
                if self.alloc.promoted.contains(addr) {
                    // addr is now the value register. Move src to it.
                    let src_pr = self.load_operand(src, s1);
                    let addr_pr = self.load_vreg_for_write(*addr, s2);
                    if src_pr != addr_pr {
                        self.asm.emit(&format!("  mv {}, {}", addr_pr, src_pr));
                    }
                    self.store_vreg(*addr, addr_pr);
                } else {
                    let src_pr = self.load_operand(src, s1);
                    let addr_pr = self.load_vreg(*addr, s2);
                    self.asm.emit(&format!("  sw {}, 0({})", src_pr, addr_pr));
                }
            }
            Instr::Ret(v) => {
                if let Some(op) = v {
                    let r = self.load_operand(op, a0);
                    if r != PhysReg::A0 {
                        self.asm.emit(&format!("  mv a0, {}", r));
                    }
                }
            }
            Instr::BinaryOp { .. } => self.emit_binary_op(instr),
            Instr::Alloc { des, size: _ } => {
                if !self.alloc.promoted.contains(des) {
                    let offset = *self.alloc.alloc_map.get(des).expect("alloc missing");
                    let des_pr = self.load_vreg_for_write(*des, s2);
                    self.asm.emit(&format!("  addi {}, sp, {}", des_pr, offset));
                    self.store_vreg(*des, des_pr);
                }
                // If promoted, des is a register. We don't initialize it here.
                // It will be initialized by the subsequent Store (if valid program).
            }
        }
    }
}
