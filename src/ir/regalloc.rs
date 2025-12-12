use crate::ir::analysis::compute_live_ranges;
use crate::ir::{Instr, Reg};
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::Hash;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location<P> {
    Reg(P),
    Stack(usize), // Offset from SP/Frame Pointer
}

pub struct AllocResult<P> {
    pub reg_locs: HashMap<Reg, Location<P>>,
    pub alloc_map: HashMap<Reg, usize>,
    pub frame_size: usize,
    pub promoted: HashSet<Reg>,
}

struct Interval<P> {
    reg: Reg,
    start: usize,
    end: usize,
    loc: Option<Location<P>>,
}

pub fn alloc_regs<P: Copy + PartialEq + Eq + Hash + Debug>(
    instrs: &[Instr],
    available: &[P],
) -> AllocResult<P> {
    // 1. Analyze Alloc instructions
    let mut alloc_map = HashMap::new();
    let mut promoted = HashSet::new();
    let mut next_stack_offset = 0;

    for instr in instrs {
        if let Instr::Alloc { dst, size } = instr {
            // Heuristic: promote variables <= 8 bytes
            if *size <= 8 {
                promoted.insert(*dst);
            } else {
                alloc_map.insert(*dst, next_stack_offset);
                next_stack_offset += size;
            }
        }
    }

    // Compute live ranges
    let live_ranges = compute_live_ranges(instrs, &promoted);

    // Transform live ranges into intervals
    let mut intervals: Vec<Interval<P>> = live_ranges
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
    let mut free_regs: Vec<P> = available.to_vec();

    // Helper to compare end points
    let cmp_end = |a: &usize, b: &usize, intervals: &Vec<Interval<P>>| {
        intervals[*a].end.cmp(&intervals[*b].end)
    };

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
                .max_by(|(_, a), (_, b)| cmp_end(a, b, &intervals))
            {
                let spill_idx = active[spill_idx];
                if intervals[spill_idx].end > intervals[i].end {
                    // Case 1: Spill the active interval (which ends later) and use its register for current
                    let spilled_pr = match intervals[spill_idx].loc {
                        Some(Location::Reg(pr)) => pr,
                        _ => unreachable!(),
                    };
                    // Spill the active interval
                    intervals[spill_idx].loc = Some(Location::Stack(next_stack_offset));
                    next_stack_offset += 8; // Assume 8 byte slot

                    // Assign register to current
                    intervals[i].loc = Some(Location::Reg(spilled_pr));

                    // Update active list
                    active.retain(|&x| x != spill_idx);
                    active.push(i);
                } else {
                    // Case 2: Current interval ends later (or same), so spill current
                    intervals[i].loc = Some(Location::Stack(next_stack_offset));
                    next_stack_offset += 8;
                }
            } else {
                // If active is empty but no regs? Should not happen if available > 0.
                intervals[i].loc = Some(Location::Stack(next_stack_offset));
                next_stack_offset += 8;
            }
        }
    }

    // Collect location results
    let mut reg_locs = HashMap::new();
    for it in intervals {
        reg_locs.insert(it.reg, it.loc.expect("every interval must have a loc"));
    }

    // Alignment logic (16 byte alignment for stack frame)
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
