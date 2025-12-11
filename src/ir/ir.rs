use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reg(pub usize);

impl fmt::Display for Reg {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "%{}", self.0)
    }
}

#[derive(Debug, Clone)]
pub enum Operand {
    Imm(i32),
    Reg(Reg),
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Operand::Imm(val) => write!(f, "{}", val),
            Operand::Reg(reg) => write!(f, "{}", reg),
        }
    }
}

#[derive(Debug, Clone)]
pub enum BinaryOp {
    Add,
}

#[derive(Debug, Clone)]
pub enum Instr {
    BinaryOp {
        op: BinaryOp,
        des: Reg,
        lhs: Operand,
        rhs: Operand,
    },

    Alloc {
        des: Reg,
        size: usize,
    },

    Load {
        des: Reg,
        addr: Reg,
    },

    Store {
        src: Operand,
        addr: Reg,
    },

    Ret(Option<Operand>),
}

impl fmt::Display for Instr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Instr::BinaryOp { op, des, lhs, rhs } => {
                let op_str = match op {
                    BinaryOp::Add => "add",
                };
                write!(f, "{} = {} {}, {}", des, op_str, lhs, rhs)
            }
            Instr::Alloc { des, size } => {
                write!(f, "{} = alloc {}", des, size)
            }
            Instr::Load { des, addr } => {
                write!(f, "{} = load {}", des, addr)
            }
            Instr::Store { src, addr } => {
                write!(f, "store {}, {}", src, addr)
            }
            Instr::Ret(Some(operand)) => {
                write!(f, "ret {}", operand)
            }
            Instr::Ret(None) => {
                write!(f, "ret")
            }
        }
    }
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
