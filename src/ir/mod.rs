use std::fmt;

use crate::common::BinaryOp;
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
        des: Reg,
        lhs: Operand,
        rhs: Operand,
    },

    Label(Label),

    Branch {
        cond: Operand,
        then_label: Label,
        else_label: Label,
    },

    Jump(Label),

    Alloc {
        des: Reg,
        size: usize,
    },

    Load {
        des: Reg,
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
        des: Reg,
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
            Instr::BinaryOp { des, .. } => {
                f(*des);
            }
            Instr::Alloc { des, .. } => {
                f(*des);
            }
            Instr::Load { des, .. } => {
                f(*des);
            }
            Instr::Call { dst: Some(dst), .. } => {
                f(*dst);
            }
            Instr::Param { des, .. } => {
                f(*des);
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
                op, des, lhs, rhs, ..
            } => {
                write!(f, "{} = {} {}, {}", des, op, lhs, rhs)
            }
            Instr::Alloc { des, size } => {
                write!(f, "{} = alloc {}", des, size)
            }
            Instr::Load { des, addr, ty } => {
                write!(f, "{} = load {:?} {}", des, ty, addr)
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
                if let Some(des) = dst {
                    write!(f, "{} = call {}({})", des, name, args)
                } else {
                    write!(f, "call {}({})", name, args)
                }
            }
            Instr::Param { idx, des, .. } => write!(f, "{} = param {}", des, idx),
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
