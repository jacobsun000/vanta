use std::fmt;

pub mod types;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
    Mod,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    Neg,
    Not,
    BitNot,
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
            BinaryOp::Mod => "mod",
            BinaryOp::BitAnd => "bitand",
            BinaryOp::BitOr => "bitor",
            BinaryOp::BitXor => "bitxor",
            BinaryOp::Shl => "shl",
            BinaryOp::Shr => "shr",
            BinaryOp::And => "and",
            BinaryOp::Or => "or",
        };
        write!(f, "{}", op_str)
    }
}

impl fmt::Display for UnaryOp {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let op_str = match self {
            UnaryOp::Neg => "neg",
            UnaryOp::Not => "not",
            UnaryOp::BitNot => "bitnot",
        };
        write!(f, "{}", op_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_binary_op_display() {
        assert_eq!(BinaryOp::Add.to_string(), "add");
        assert_eq!(BinaryOp::Sub.to_string(), "sub");
        assert_eq!(BinaryOp::Mul.to_string(), "mul");
        assert_eq!(BinaryOp::Div.to_string(), "div");
        assert_eq!(BinaryOp::Lt.to_string(), "lt");
        assert_eq!(BinaryOp::Gt.to_string(), "gt");
        assert_eq!(BinaryOp::Le.to_string(), "le");
        assert_eq!(BinaryOp::Ge.to_string(), "ge");
        assert_eq!(BinaryOp::Eq.to_string(), "eq");
        assert_eq!(BinaryOp::Ne.to_string(), "ne");
        assert_eq!(BinaryOp::Mod.to_string(), "mod");
    }

    #[test]
    fn test_binary_op_equality() {
        assert_eq!(BinaryOp::Add, BinaryOp::Add);
        assert_ne!(BinaryOp::Add, BinaryOp::Sub);
        assert_eq!(BinaryOp::Eq, BinaryOp::Eq);
        assert_ne!(BinaryOp::Eq, BinaryOp::Ne);
    }

    #[test]
    fn test_binary_op_clone() {
        let op = BinaryOp::Mul;
        #[allow(clippy::clone_on_copy)]
        let cloned = op.clone();
        assert_eq!(op, cloned);
    }
}
