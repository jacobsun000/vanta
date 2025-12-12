use std::fmt;

#[derive(Debug, Clone, Copy)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Le,
    Ne,
    Eq,
    Gt,
    Ge,
}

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
    },

    Store {
        src: Operand,
        addr: Reg,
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
            Instr::Store { src, addr } => {
                src.uses(f);
                f(*addr);
            }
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
            _ => {}
        }
    }
}

impl fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let op_str = match self {
            BinaryOp::Add => "add",
            BinaryOp::Sub => "sub",
            BinaryOp::Mul => "mul",
            BinaryOp::Div => "div",
            BinaryOp::Lt => "lt",
            BinaryOp::Le => "le",
            BinaryOp::Ne => "ne",
            BinaryOp::Eq => "eq",
            BinaryOp::Gt => "gt",
            BinaryOp::Ge => "ge",
        };
        write!(f, "{}", op_str)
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
            Instr::BinaryOp { op, des, lhs, rhs } => {
                write!(f, "{} = {} {}, {}", des, op, lhs, rhs)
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
