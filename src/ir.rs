#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Register(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Label(pub usize);

#[derive(Debug, Clone)]
pub enum Operand {
    Immediate(i32),
    Register(Register),
}

#[derive(Debug, Clone)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Ne,
    Lt,
    Gt,
}

#[derive(Debug, Clone)]
pub enum Instruction {
    BinaryOp {
        op: BinaryOp,
        dest: Register,
        lhs: Operand,
        rhs: Operand,
    },

    Move {
        dest: Register,
        src: Operand,
    },

    Alloca {
        dest: Register,
        size: usize,
    },

    Load {
        dest: Register,
        addr: Register,
    },

    Store {
        src: Operand,
        addr: Register,
    },

    Label(Label),

    Jmp(Label),

    Branch {
        cond: Operand,
        true_target: Label,
        false_target: Label,
    },

    Call {
        dest: Option<Register>,
        func_name: String,
        args: Vec<Operand>,
    },

    Ret(Option<Operand>),
}

#[derive(Debug)]
pub struct Function {
    pub name: String,
    pub params: Vec<Register>,
    pub instrs: Vec<Instruction>,
}

#[derive(Debug)]
pub struct Program {
    pub functions: Vec<Function>,
}
