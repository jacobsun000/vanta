use crate::ir::{Instr, Operand, Reg};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy)]
pub struct LiveRange {
    pub reg: Reg,
    pub start: usize,
    pub end: usize,
}

pub fn compute_live_ranges(instrs: &[Instr], promoted: &HashSet<Reg>) -> Vec<LiveRange> {
    let mut first: HashMap<Reg, usize> = HashMap::new();
    let mut last: HashMap<Reg, usize> = HashMap::new();

    let mut update_range = |r: Reg, i: usize| {
        first.entry(r).or_insert(i);
        last.insert(r, i);
    };

    for (i, instr) in instrs.iter().enumerate() {
        match instr {
            Instr::Store { src, addr, .. } if promoted.contains(addr) => {
                if let Operand::Reg(r) = src {
                    update_range(*r, i);
                }
                update_range(*addr, i);
            }
            Instr::Load { dst, addr, .. } if promoted.contains(addr) => {
                update_range(*addr, i);
                update_range(*dst, i);
            }
            Instr::Alloc { dst, .. } if promoted.contains(dst) => {
                update_range(*dst, i);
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
