use std::fmt;

use crate::common::{BinaryOp, UnaryOp};
use crate::common::types::BuiltinType;

pub mod analysis;
pub mod generator;
pub mod regalloc;
pub mod typeck;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reg(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Label(pub usize);

#[derive(Debug, Clone)]
pub enum Operand {
    Imm(i32),
    Reg(Reg),
}

#[derive(Debug, Clone)]
pub enum Instr {
    BinaryOp {
        op: BinaryOp,
        ty: BuiltinType,
        dst: Reg,
        lhs: Operand,
        rhs: Operand,
    },

    UnaryOp {
        op: UnaryOp,
        ty: BuiltinType,
        dst: Reg,
        src: Operand,
    },

    Label(Label),

    Branch {
        cond: Operand,
        then_label: Label,
        else_label: Label,
    },

    Jump(Label),

    Alloc {
        dst: Reg,
        size: usize,
    },

    Load {
        dst: Reg,
        addr: Reg,
        ty: BuiltinType,
    },

    Store {
        src: Operand,
        addr: Reg,
        ty: BuiltinType,
    },
    Call {
        name: String,
        args: Vec<Operand>,
        dst: Option<Reg>,
        ret_ty: Option<BuiltinType>,
    },

    Param {
        idx: usize,
        dst: Reg,
        ty: BuiltinType,
    },

    Ret(Option<Operand>),
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub instrs: Vec<Instr>,
}

#[derive(Debug)]
pub struct Program {
    pub functions: Vec<Function>,
}

#[derive(Default)]
pub struct IrBuilder {
    pub ir: Vec<Instr>,
}

impl IrBuilder {
    pub fn emit(&mut self, i: Instr) {
        self.ir.push(i);
    }

    pub fn into_vec(self) -> Vec<Instr> {
        self.ir
    }
}

impl Operand {
    fn uses(&self, f: &mut impl FnMut(Reg)) {
        if let Operand::Reg(r) = self {
            f(*r);
        }
    }
}

impl Instr {
    pub fn uses(&self, f: &mut impl FnMut(Reg)) {
        match self {
            Instr::BinaryOp { lhs, rhs, .. } => {
                lhs.uses(f);
                rhs.uses(f);
            }
            Instr::UnaryOp { src, .. } => {
                src.uses(f);
            }
            Instr::Load { addr, .. } => {
                f(*addr);
            }
            Instr::Store { src, addr, .. } => {
                src.uses(f);
                f(*addr);
            }
            Instr::Call { args, .. } => {
                args.iter().for_each(|arg| arg.uses(f));
            }
            Instr::Param { .. } => {}
            Instr::Ret(Some(operand)) => {
                operand.uses(f);
            }
            Instr::Branch { cond, .. } => {
                cond.uses(f);
            }
            _ => {}
        }
    }

    pub fn defs(&self, f: &mut impl FnMut(Reg)) {
        match self {
            Instr::BinaryOp { dst, .. } => {
                f(*dst);
            }
            Instr::UnaryOp { dst, .. } => {
                f(*dst);
            }
            Instr::Alloc { dst, .. } => {
                f(*dst);
            }
            Instr::Load { dst, .. } => {
                f(*dst);
            }
            Instr::Call { dst: Some(dst), .. } => {
                f(*dst);
            }
            Instr::Param { dst, .. } => {
                f(*dst);
            }
            _ => {}
        }
    }
}

impl fmt::Display for Reg {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "%{}", self.0)
    }
}

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, ".L{}", self.0)
    }
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Operand::Imm(val) => write!(f, "{}", val),
            Operand::Reg(reg) => write!(f, "{}", reg),
        }
    }
}

impl fmt::Display for Instr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Instr::BinaryOp {
                op, dst, lhs, rhs, ..
            } => {
                write!(f, "{} = {} {}, {}", dst, op, lhs, rhs)
            }
            Instr::UnaryOp { op, dst, src, .. } => {
                write!(f, "{} = {} {}", dst, op, src)
            }
            Instr::Alloc { dst, size } => {
                write!(f, "{} = alloc {}", dst, size)
            }
            Instr::Load { dst, addr, ty } => {
                write!(f, "{} = load {:?} {}", dst, ty, addr)
            }
            Instr::Store { src, addr, ty } => {
                write!(f, "store {:?} {}, {}", ty, src, addr)
            }
            Instr::Call {
                name, args, dst, ..
            } => {
                let args = args
                    .iter()
                    .map(|a| format!("{}", a))
                    .collect::<Vec<_>>()
                    .join(", ");
                if let Some(dst) = dst {
                    write!(f, "{} = call {}({})", dst, name, args)
                } else {
                    write!(f, "call {}({})", name, args)
                }
            }
            Instr::Param { idx, dst, .. } => write!(f, "{} = param {}", dst, idx),
            Instr::Ret(Some(operand)) => {
                write!(f, "ret {}", operand)
            }
            Instr::Ret(None) => {
                write!(f, "ret")
            }
            Instr::Label(label) => {
                write!(f, "{}:", label)
            }
            Instr::Branch {
                cond,
                then_label,
                else_label,
            } => {
                write!(f, "branch {}, {}, {}", cond, then_label, else_label)
            }
            Instr::Jump(label) => {
                write!(f, "jump {}", label)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::{IntWidth, Signedness};

    #[test]
    fn test_reg_display() {
        assert_eq!(Reg(0).to_string(), "%0");
        assert_eq!(Reg(42).to_string(), "%42");
        assert_eq!(Reg(100).to_string(), "%100");
    }

    #[test]
    fn test_label_display() {
        assert_eq!(Label(0).to_string(), ".L0");
        assert_eq!(Label(5).to_string(), ".L5");
        assert_eq!(Label(99).to_string(), ".L99");
    }

    #[test]
    fn test_operand_display() {
        assert_eq!(Operand::Imm(42).to_string(), "42");
        assert_eq!(Operand::Imm(-10).to_string(), "-10");
        assert_eq!(Operand::Reg(Reg(5)).to_string(), "%5");
    }

    #[test]
    fn test_ir_builder_emit() {
        let mut builder = IrBuilder::default();
        builder.emit(Instr::Alloc {
            dst: Reg(0),
            size: 4,
        });
        builder.emit(Instr::Alloc {
            dst: Reg(1),
            size: 8,
        });

        let instrs = builder.into_vec();
        assert_eq!(instrs.len(), 2);
    }

    #[test]
    fn test_ir_builder_into_vec() {
        let mut builder = IrBuilder::default();
        builder.emit(Instr::Ret(None));

        let instrs = builder.into_vec();
        assert_eq!(instrs.len(), 1);
        assert!(matches!(instrs[0], Instr::Ret(None)));
    }

    #[test]
    fn test_operand_uses_imm() {
        let mut count = 0;
        Operand::Imm(42).uses(&mut |_| count += 1);
        assert_eq!(count, 0);
    }

    #[test]
    fn test_operand_uses_reg() {
        let mut used_reg = None;
        Operand::Reg(Reg(5)).uses(&mut |r| used_reg = Some(r));
        assert_eq!(used_reg, Some(Reg(5)));
    }

    #[test]
    fn test_instr_uses_binary_op() {
        let instr = Instr::BinaryOp {
            op: BinaryOp::Add,
            ty: BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed,
            },
            dst: Reg(0),
            lhs: Operand::Reg(Reg(1)),
            rhs: Operand::Reg(Reg(2)),
        };

        let mut used = Vec::new();
        instr.uses(&mut |r| used.push(r));
        assert_eq!(used, vec![Reg(1), Reg(2)]);
    }

    #[test]
    fn test_instr_uses_load() {
        let instr = Instr::Load {
            dst: Reg(0),
            addr: Reg(5),
            ty: BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed,
            },
        };

        let mut used = Vec::new();
        instr.uses(&mut |r| used.push(r));
        assert_eq!(used, vec![Reg(5)]);
    }

    #[test]
    fn test_instr_uses_store() {
        let instr = Instr::Store {
            src: Operand::Reg(Reg(1)),
            addr: Reg(2),
            ty: BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed,
            },
        };

        let mut used = Vec::new();
        instr.uses(&mut |r| used.push(r));
        assert_eq!(used, vec![Reg(1), Reg(2)]);
    }

    #[test]
    fn test_instr_uses_call() {
        let instr = Instr::Call {
            name: "foo".to_string(),
            args: vec![Operand::Reg(Reg(1)), Operand::Imm(42), Operand::Reg(Reg(3))],
            dst: Some(Reg(0)),
            ret_ty: None,
        };

        let mut used = Vec::new();
        instr.uses(&mut |r| used.push(r));
        assert_eq!(used, vec![Reg(1), Reg(3)]);
    }

    #[test]
    fn test_instr_uses_ret_some() {
        let instr = Instr::Ret(Some(Operand::Reg(Reg(5))));

        let mut used = Vec::new();
        instr.uses(&mut |r| used.push(r));
        assert_eq!(used, vec![Reg(5)]);
    }

    #[test]
    fn test_instr_uses_ret_none() {
        let instr = Instr::Ret(None);

        let mut used = Vec::new();
        instr.uses(&mut |r| used.push(r));
        assert_eq!(used.len(), 0);
    }

    #[test]
    fn test_instr_uses_branch() {
        let instr = Instr::Branch {
            cond: Operand::Reg(Reg(10)),
            then_label: Label(1),
            else_label: Label(2),
        };

        let mut used = Vec::new();
        instr.uses(&mut |r| used.push(r));
        assert_eq!(used, vec![Reg(10)]);
    }

    #[test]
    fn test_instr_defs_binary_op() {
        let instr = Instr::BinaryOp {
            op: BinaryOp::Add,
            ty: BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed,
            },
            dst: Reg(0),
            lhs: Operand::Imm(1),
            rhs: Operand::Imm(2),
        };

        let mut defined = Vec::new();
        instr.defs(&mut |r| defined.push(r));
        assert_eq!(defined, vec![Reg(0)]);
    }

    #[test]
    fn test_instr_defs_alloc() {
        let instr = Instr::Alloc {
            dst: Reg(5),
            size: 8,
        };

        let mut defined = Vec::new();
        instr.defs(&mut |r| defined.push(r));
        assert_eq!(defined, vec![Reg(5)]);
    }

    #[test]
    fn test_instr_defs_load() {
        let instr = Instr::Load {
            dst: Reg(7),
            addr: Reg(1),
            ty: BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed,
            },
        };

        let mut defined = Vec::new();
        instr.defs(&mut |r| defined.push(r));
        assert_eq!(defined, vec![Reg(7)]);
    }

    #[test]
    fn test_instr_defs_call_with_dst() {
        let instr = Instr::Call {
            name: "foo".to_string(),
            args: vec![],
            dst: Some(Reg(3)),
            ret_ty: Some(BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed,
            }),
        };

        let mut defined = Vec::new();
        instr.defs(&mut |r| defined.push(r));
        assert_eq!(defined, vec![Reg(3)]);
    }

    #[test]
    fn test_instr_defs_call_no_dst() {
        let instr = Instr::Call {
            name: "foo".to_string(),
            args: vec![],
            dst: None,
            ret_ty: None,
        };

        let mut defined = Vec::new();
        instr.defs(&mut |r| defined.push(r));
        assert_eq!(defined.len(), 0);
    }

    #[test]
    fn test_instr_defs_param() {
        let instr = Instr::Param {
            idx: 0,
            dst: Reg(10),
            ty: BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed,
            },
        };

        let mut defined = Vec::new();
        instr.defs(&mut |r| defined.push(r));
        assert_eq!(defined, vec![Reg(10)]);
    }

    #[test]
    fn test_instr_display_binary_op() {
        let instr = Instr::BinaryOp {
            op: BinaryOp::Add,
            ty: BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed,
            },
            dst: Reg(0),
            lhs: Operand::Reg(Reg(1)),
            rhs: Operand::Imm(2),
        };
        assert_eq!(instr.to_string(), "%0 = add %1, 2");
    }

    #[test]
    fn test_instr_display_alloc() {
        let instr = Instr::Alloc {
            dst: Reg(0),
            size: 8,
        };
        assert_eq!(instr.to_string(), "%0 = alloc 8");
    }

    #[test]
    fn test_instr_display_ret() {
        assert_eq!(Instr::Ret(None).to_string(), "ret");
        assert_eq!(Instr::Ret(Some(Operand::Imm(42))).to_string(), "ret 42");
        assert_eq!(Instr::Ret(Some(Operand::Reg(Reg(5)))).to_string(), "ret %5");
    }

    #[test]
    fn test_instr_display_label() {
        let instr = Instr::Label(Label(5));
        assert_eq!(instr.to_string(), ".L5:");
    }

    #[test]
    fn test_instr_display_branch() {
        let instr = Instr::Branch {
            cond: Operand::Reg(Reg(1)),
            then_label: Label(2),
            else_label: Label(3),
        };
        assert_eq!(instr.to_string(), "branch %1, .L2, .L3");
    }

    #[test]
    fn test_instr_display_jump() {
        let instr = Instr::Jump(Label(10));
        assert_eq!(instr.to_string(), "jump .L10");
    }
}
