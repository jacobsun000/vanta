use std::collections::{HashMap, HashSet};

use crate::common::BinaryOp;
use crate::common::types::{BuiltinType, IntWidth, Signedness};

#[derive(Debug, Clone)]
pub struct TypeSupport {
    pub ty: BuiltinType,
    pub binary_ops: HashSet<BinaryOp>,
}

impl TypeSupport {
    pub fn supports_binop(&self, op: BinaryOp) -> bool {
        self.binary_ops.contains(&op)
    }
}

#[derive(Debug, Clone)]
pub struct PlatformSpec {
    pub name: &'static str,
    pub pointer_type: BuiltinType,
    pub word_size: usize,
    pub type_support: HashMap<BuiltinType, TypeSupport>,
}

impl PlatformSpec {
    pub fn riscv64() -> Self {
        let pointer_type = BuiltinType::Int {
            width: IntWidth::W64,
            signed: Signedness::Unsigned,
        };

        let integer_ops: HashSet<BinaryOp> = [
            BinaryOp::Add,
            BinaryOp::Sub,
            BinaryOp::Mul,
            BinaryOp::Div,
            BinaryOp::Mod,
            BinaryOp::Lt,
            BinaryOp::Le,
            BinaryOp::Gt,
            BinaryOp::Ge,
            BinaryOp::Eq,
            BinaryOp::Ne,
        ]
        .into_iter()
        .collect();

        let bool_ops: HashSet<BinaryOp> = [BinaryOp::Eq, BinaryOp::Ne].into_iter().collect();

        let float_ops: HashSet<BinaryOp> = [
            BinaryOp::Add,
            BinaryOp::Sub,
            BinaryOp::Mul,
            BinaryOp::Div,
            BinaryOp::Lt,
            BinaryOp::Le,
            BinaryOp::Gt,
            BinaryOp::Ge,
            BinaryOp::Eq,
            BinaryOp::Ne,
        ]
        .into_iter()
        .collect();

        let mut type_support = HashMap::new();
        for width in [IntWidth::W8, IntWidth::W16, IntWidth::W32, IntWidth::W64] {
            type_support.insert(
                BuiltinType::Int {
                    width,
                    signed: Signedness::Signed,
                },
                TypeSupport {
                    ty: BuiltinType::Int {
                        width,
                        signed: Signedness::Signed,
                    },
                    binary_ops: integer_ops.clone(),
                },
            );
            type_support.insert(
                BuiltinType::Int {
                    width,
                    signed: Signedness::Unsigned,
                },
                TypeSupport {
                    ty: BuiltinType::Int {
                        width,
                        signed: Signedness::Unsigned,
                    },
                    binary_ops: integer_ops.clone(),
                },
            );
        }

        type_support.insert(
            BuiltinType::Bool,
            TypeSupport {
                ty: BuiltinType::Bool,
                binary_ops: bool_ops,
            },
        );

        type_support.insert(
            BuiltinType::Char,
            TypeSupport {
                ty: BuiltinType::Char,
                binary_ops: [BinaryOp::Eq, BinaryOp::Ne].into_iter().collect(),
            },
        );

        type_support.insert(
            BuiltinType::F32,
            TypeSupport {
                ty: BuiltinType::F32,
                binary_ops: float_ops.clone(),
            },
        );
        type_support.insert(
            BuiltinType::F64,
            TypeSupport {
                ty: BuiltinType::F64,
                binary_ops: float_ops,
            },
        );

        PlatformSpec {
            name: "riscv64",
            pointer_type,
            word_size: 8,
            type_support,
        }
    }

    pub fn supports_type(&self, ty: &BuiltinType) -> bool {
        self.type_support.contains_key(ty)
    }

    pub fn supports_binary_op(&self, ty: &BuiltinType, op: BinaryOp) -> bool {
        self.type_support
            .get(ty)
            .map(|ts| ts.supports_binop(op))
            .unwrap_or(false)
    }

    pub fn type_support(&self, ty: &BuiltinType) -> Option<&TypeSupport> {
        self.type_support.get(ty)
    }
}
