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

#[cfg(test)]
mod tests {

    use super::*;
    use crate::common::types::{BuiltinType, IntWidth, Signedness};
    use crate::ir::analysis::LiveRange;
    use crate::ir::regalloc::{Location, alloc_regs};
    use crate::ir::{BinaryOp, Instr, Operand, Reg};
    use std::collections::{HashMap, HashSet};

    // Define a simple physical register type for testing
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum TestReg {
        R0,
        R1,
        R2,
        R3,
    }

    /// Verify that no two overlapping live ranges are assigned the same physical register
    fn verify_no_register_conflicts<R: Copy + Eq + std::hash::Hash>(
        instrs: &[Instr],
        reg_locs: &HashMap<Reg, Location<R>>,
    ) -> bool {
        let promoted = HashSet::new(); // No promoted allocations for test purposes
        let live_ranges_vec = crate::ir::analysis::compute_live_ranges(instrs, &promoted);

        // Convert to HashMap for easy lookup
        let mut live_ranges: HashMap<Reg, LiveRange> = HashMap::new();
        for range in live_ranges_vec {
            live_ranges.insert(range.reg, range);
        }

        // Group virtual registers by their physical register assignment
        let mut phys_to_virt: HashMap<R, Vec<Reg>> = HashMap::new();
        for (virt, loc) in reg_locs {
            if let Location::Reg(phys) = loc {
                phys_to_virt.entry(*phys).or_default().push(*virt);
            }
        }

        // For each physical register, verify no overlapping live ranges
        for (_phys, virts) in phys_to_virt {
            for i in 0..virts.len() {
                for j in (i + 1)..virts.len() {
                    let r1 = virts[i];
                    let r2 = virts[j];

                    if let (Some(range1), Some(range2)) =
                        (live_ranges.get(&r1), live_ranges.get(&r2))
                        && ranges_overlap(range1, range2)
                    {
                        return false;
                    }
                }
            }
        }

        true
    }

    fn ranges_overlap(r1: &LiveRange, r2: &LiveRange) -> bool {
        r1.start < r2.end && r2.start < r1.end
    }

    /// Verify that promoted allocations are not in alloc_map and vice versa
    fn verify_promotion_consistency(
        promoted: &HashSet<Reg>,
        alloc_map: &HashMap<Reg, usize>,
    ) -> bool {
        for reg in promoted {
            if alloc_map.contains_key(reg) {
                return false;
            }
        }
        true
    }

    /// Verify frame size is 16-byte aligned
    fn verify_frame_alignment(frame_size: usize) -> bool {
        frame_size.is_multiple_of(16)
    }

    /// Verify all stack offsets are within frame size
    fn verify_offsets_within_frame(alloc_map: &HashMap<Reg, usize>, frame_size: usize) -> bool {
        alloc_map.values().all(|&offset| offset < frame_size)
    }

    #[test]
    fn test_register_conflict_detection() {
        // Two overlapping live ranges should not get the same register
        let instrs = vec![
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(0),
                lhs: Operand::Imm(1),
                rhs: Operand::Imm(2),
            },
            Instr::BinaryOp {
                op: BinaryOp::Mul,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(1),
                lhs: Operand::Reg(Reg(0)), // Reg(0) still live here
                rhs: Operand::Imm(3),
            },
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(2),
                lhs: Operand::Reg(Reg(0)), // Reg(0) still live
                rhs: Operand::Reg(Reg(1)), // Reg(1) still live
            },
            Instr::Ret(Some(Operand::Reg(Reg(2)))),
        ];

        let available = vec![TestReg::R0, TestReg::R1, TestReg::R2];
        let result = alloc_regs(&instrs, &available);

        assert!(
            verify_no_register_conflicts(&instrs, &result.reg_locs),
            "Overlapping live ranges should not share physical registers"
        );
    }

    #[test]
    fn test_variable_promotion_boundary() {
        // Test the exact boundary: ≤8 bytes should be promoted, >8 should not
        let instrs = vec![
            Instr::Alloc {
                dst: Reg(0),
                size: 8,
            }, // Should be promoted
            Instr::Alloc {
                dst: Reg(1),
                size: 9,
            }, // Should NOT be promoted
            Instr::Ret(None),
        ];

        let available = vec![TestReg::R0, TestReg::R1];
        let result = alloc_regs(&instrs, &available);

        assert!(
            result.promoted.contains(&Reg(0)),
            "8-byte allocation should be promoted"
        );
        assert!(
            !result.promoted.contains(&Reg(1)),
            "9-byte allocation should NOT be promoted"
        );
        assert!(
            verify_promotion_consistency(&result.promoted, &result.alloc_map),
            "Promoted registers should not be in alloc_map"
        );
    }

    #[test]
    fn test_frame_size_calculation() {
        // Frame should accommodate all non-promoted allocations and be 16-byte aligned
        let instrs = vec![
            Instr::Alloc {
                dst: Reg(0),
                size: 16,
            },
            Instr::Alloc {
                dst: Reg(1),
                size: 32,
            },
            Instr::Alloc {
                dst: Reg(2),
                size: 20,
            },
            Instr::Ret(None),
        ];

        let available = vec![TestReg::R0];
        let result = alloc_regs(&instrs, &available);

        // Total allocation: 16 + 32 + 20 = 68 bytes
        // Should be rounded up to next multiple of 16: 80
        assert!(result.frame_size >= 68, "Frame should fit all allocations");
        assert!(
            verify_frame_alignment(result.frame_size),
            "Frame should be 16-byte aligned"
        );
        assert!(
            verify_offsets_within_frame(&result.alloc_map, result.frame_size),
            "All offsets should be within frame"
        );
    }

    #[test]
    fn test_non_overlapping_ranges_can_share_register() {
        // If reg A dies before reg B is born, they can share the same physical register
        let instrs = vec![
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(0),
                lhs: Operand::Imm(1),
                rhs: Operand::Imm(2),
            },
            Instr::Ret(Some(Operand::Reg(Reg(0)))), // Reg(0) dies here
            // After this point, Reg(0) is dead
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(1),
                lhs: Operand::Imm(3),
                rhs: Operand::Imm(4),
            },
            Instr::Ret(Some(Operand::Reg(Reg(1)))),
        ];

        let available = vec![TestReg::R0]; // Only one register
        let result = alloc_regs(&instrs, &available);

        // Both should be allocated (they can share the same physical register)
        assert!(result.reg_locs.contains_key(&Reg(0)));
        assert!(result.reg_locs.contains_key(&Reg(1)));
    }

    #[test]
    fn test_spilling_correctness() {
        // More live ranges than registers should cause spilling
        let instrs = vec![
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(0),
                lhs: Operand::Imm(1),
                rhs: Operand::Imm(2),
            },
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(1),
                lhs: Operand::Imm(3),
                rhs: Operand::Imm(4),
            },
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(2),
                lhs: Operand::Imm(5),
                rhs: Operand::Imm(6),
            },
            // All three are still live
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(3),
                lhs: Operand::Reg(Reg(0)),
                rhs: Operand::Reg(Reg(1)),
            },
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(4),
                lhs: Operand::Reg(Reg(2)),
                rhs: Operand::Reg(Reg(3)),
            },
            Instr::Ret(Some(Operand::Reg(Reg(4)))),
        ];

        let available = vec![TestReg::R0, TestReg::R1]; // Only 2 registers for 5 virtual regs
        let result = alloc_regs(&instrs, &available);

        // Some should be spilled
        let stack_count = result
            .reg_locs
            .values()
            .filter(|loc| matches!(loc, Location::Stack(_)))
            .count();

        assert!(stack_count > 0, "Should have spilled some registers");

        // No conflicts in register assignments
        assert!(verify_no_register_conflicts(&instrs, &result.reg_locs));
    }

    #[test]
    fn test_promotion_doesnt_conflict_with_allocation() {
        let instrs = vec![
            Instr::Alloc {
                dst: Reg(0),
                size: 4,
            }, // Should be promoted
            Instr::Alloc {
                dst: Reg(1),
                size: 16,
            }, // Should be in alloc_map
            Instr::Ret(None),
        ];

        let available = vec![TestReg::R0, TestReg::R1];
        let result = alloc_regs(&instrs, &available);

        assert!(result.promoted.contains(&Reg(0)));
        assert!(!result.alloc_map.contains_key(&Reg(0)));
        assert!(!result.promoted.contains(&Reg(1)));
        assert!(result.alloc_map.contains_key(&Reg(1)));
    }

    #[test]
    fn test_stack_offset_uniqueness() {
        // Different allocations should get different stack offsets
        let instrs = vec![
            Instr::Alloc {
                dst: Reg(0),
                size: 16,
            },
            Instr::Alloc {
                dst: Reg(1),
                size: 16,
            },
            Instr::Alloc {
                dst: Reg(2),
                size: 16,
            },
            Instr::Ret(None),
        ];

        let available = vec![TestReg::R0];
        let result = alloc_regs(&instrs, &available);

        let offsets: Vec<_> = vec![
            result.alloc_map.get(&Reg(0)).copied(),
            result.alloc_map.get(&Reg(1)).copied(),
            result.alloc_map.get(&Reg(2)).copied(),
        ];

        // All should have offsets
        assert!(offsets.iter().all(|o| o.is_some()));

        // All offsets should be different
        let offset_set: HashSet<_> = offsets.into_iter().flatten().collect();
        assert_eq!(
            offset_set.len(),
            3,
            "All allocations should have unique offsets"
        );
    }

    #[test]
    fn test_all_defined_registers_allocated() {
        // Every register that is defined should be allocated somewhere
        let instrs = vec![
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(0),
                lhs: Operand::Imm(1),
                rhs: Operand::Imm(2),
            },
            Instr::BinaryOp {
                op: BinaryOp::Mul,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(1),
                lhs: Operand::Reg(Reg(0)),
                rhs: Operand::Imm(3),
            },
            Instr::Ret(Some(Operand::Reg(Reg(1)))),
        ];

        let available = vec![TestReg::R0, TestReg::R1, TestReg::R2];
        let result = alloc_regs(&instrs, &available);

        // Collect all defined registers
        let mut defined = HashSet::new();
        for instr in &instrs {
            instr.defs(&mut |r| {
                defined.insert(r);
            });
        }

        // All defined registers should be allocated
        for reg in defined {
            assert!(
                result.reg_locs.contains_key(&reg),
                "Register {:?} was defined but not allocated",
                reg
            );
        }
    }

    #[test]
    fn test_param_registers_allocated() {
        let instrs = vec![
            Instr::Param {
                idx: 0,
                dst: Reg(0),
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
            },
            Instr::Param {
                idx: 1,
                dst: Reg(1),
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
            },
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(2),
                lhs: Operand::Reg(Reg(0)),
                rhs: Operand::Reg(Reg(1)),
            },
            Instr::Ret(Some(Operand::Reg(Reg(2)))),
        ];

        let available = vec![TestReg::R0, TestReg::R1, TestReg::R2];
        let result = alloc_regs(&instrs, &available);

        assert!(result.reg_locs.contains_key(&Reg(0)));
        assert!(result.reg_locs.contains_key(&Reg(1)));
        assert!(result.reg_locs.contains_key(&Reg(2)));
    }

    #[test]
    fn test_call_return_value_allocated() {
        let instrs = vec![
            Instr::Call {
                name: "foo".to_string(),
                args: vec![Operand::Imm(1)],
                dst: Some(Reg(0)),
                ret_ty: Some(BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                }),
            },
            Instr::Ret(Some(Operand::Reg(Reg(0)))),
        ];

        let available = vec![TestReg::R0, TestReg::R1];
        let result = alloc_regs(&instrs, &available);

        assert!(
            result.reg_locs.contains_key(&Reg(0)),
            "Call return value should be allocated"
        );
    }

    #[test]
    fn test_zero_size_allocation_promoted() {
        let instrs = vec![
            Instr::Alloc {
                dst: Reg(0),
                size: 0,
            },
            Instr::Ret(None),
        ];

        let available = vec![TestReg::R0];
        let result = alloc_regs(&instrs, &available);

        assert!(
            result.promoted.contains(&Reg(0)),
            "Zero-size allocation should be promoted"
        );
    }

    #[test]
    fn test_complex_program_invariants() {
        // A realistic program with multiple operations
        let instrs = vec![
            Instr::Alloc {
                dst: Reg(0),
                size: 4,
            }, // Will be promoted
            Instr::Store {
                src: Operand::Imm(5),
                addr: Reg(0),
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
            },
            Instr::Load {
                dst: Reg(1),
                addr: Reg(0),
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
            },
            Instr::BinaryOp {
                op: BinaryOp::Add,
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
                dst: Reg(2),
                lhs: Operand::Reg(Reg(1)),
                rhs: Operand::Imm(10),
            },
            Instr::Store {
                src: Operand::Reg(Reg(2)),
                addr: Reg(0),
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
            },
            Instr::Load {
                dst: Reg(3),
                addr: Reg(0),
                ty: BuiltinType::Int {
                    width: IntWidth::W32,
                    signed: Signedness::Signed,
                },
            },
            Instr::Ret(Some(Operand::Reg(Reg(3)))),
        ];

        let available = vec![TestReg::R0, TestReg::R1, TestReg::R2, TestReg::R3];
        let result = alloc_regs(&instrs, &available);

        // Verify all invariants
        assert!(
            verify_no_register_conflicts(&instrs, &result.reg_locs),
            "No register conflicts"
        );
        assert!(
            verify_promotion_consistency(&result.promoted, &result.alloc_map),
            "Promotion consistency"
        );
        assert!(verify_frame_alignment(result.frame_size), "Frame alignment");
        assert!(
            verify_offsets_within_frame(&result.alloc_map, result.frame_size),
            "Offsets within frame"
        );
    }

    #[test]
    fn test_allocation_size_accumulation() {
        // Verify that alloc_map offsets correctly accumulate sizes
        let instrs = vec![
            Instr::Alloc {
                dst: Reg(0),
                size: 16,
            },
            Instr::Alloc {
                dst: Reg(1),
                size: 32,
            },
            Instr::Ret(None),
        ];

        let available = vec![TestReg::R0];
        let result = alloc_regs(&instrs, &available);

        let offset0 = *result.alloc_map.get(&Reg(0)).unwrap();
        let offset1 = *result.alloc_map.get(&Reg(1)).unwrap();

        // The second allocation should be at least 16 bytes after the first
        // (allowing for alignment)
        assert!(
            offset1 >= offset0 + 16 || offset0 >= offset1 + 32,
            "Allocations should not overlap"
        );
    }
}
