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
            BinaryOp::BitAnd,
            BinaryOp::BitOr,
            BinaryOp::BitXor,
            BinaryOp::Shl,
            BinaryOp::Shr,
        ]
        .into_iter()
        .collect();

        let bool_ops: HashSet<BinaryOp> = [
            BinaryOp::Eq,
            BinaryOp::Ne,
            BinaryOp::And,
            BinaryOp::Or,
            BinaryOp::BitAnd,
            BinaryOp::BitOr,
            BinaryOp::BitXor,
        ]
        .into_iter()
        .collect();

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
        match ty {
            BuiltinType::Array { base_type, .. } => self.supports_type(base_type),
            _ => self.type_support.contains_key(ty),
        }
    }

    pub fn supports_binary_op(&self, ty: &BuiltinType, op: BinaryOp) -> bool {
        match ty {
            BuiltinType::Array { base_type, .. } => {
                // Arrays can be compared for equality (pointer comparison)
                matches!(op, BinaryOp::Eq | BinaryOp::Ne)
            },
            _ => self.type_support
                        .get(ty)
                        .map(|ts| ts.supports_binop(op))
                        .unwrap_or(false)
        }
    }

    pub fn type_support(&self, ty: &BuiltinType) -> Option<&TypeSupport> {
        self.type_support.get(ty)
    }

    pub fn word_type(&self) -> BuiltinType {
        BuiltinType::Int {
            width: IntWidth::W64, // Assuming RISC-V 64-bit
            signed: Signedness::Unsigned,
        }
    }

    pub fn word_type_signed(&self) -> BuiltinType {
        BuiltinType::Int {
            width: IntWidth::W64, // Assuming RISC-V 64-bit
            signed: Signedness::Signed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_riscv64_platform_spec() {
        let platform = PlatformSpec::riscv64();
        assert_eq!(platform.name, "riscv64");
        assert_eq!(platform.word_size, 8);
        assert_eq!(
            platform.pointer_type,
            BuiltinType::Int {
                width: IntWidth::W64,
                signed: Signedness::Unsigned
            }
        );
    }

    #[test]
    fn test_supports_integer_types() {
        let platform = PlatformSpec::riscv64();
        assert!(platform.supports_type(&BuiltinType::Int {
            width: IntWidth::W8,
            signed: Signedness::Signed
        }));
        assert!(platform.supports_type(&BuiltinType::Int {
            width: IntWidth::W16,
            signed: Signedness::Unsigned
        }));
        assert!(platform.supports_type(&BuiltinType::Int {
            width: IntWidth::W32,
            signed: Signedness::Signed
        }));
        assert!(platform.supports_type(&BuiltinType::Int {
            width: IntWidth::W64,
            signed: Signedness::Unsigned
        }));
    }

    #[test]
    fn test_supports_other_types() {
        let platform = PlatformSpec::riscv64();
        assert!(platform.supports_type(&BuiltinType::Bool));
        assert!(platform.supports_type(&BuiltinType::F32));
        assert!(platform.supports_type(&BuiltinType::F64));
        assert!(platform.supports_type(&BuiltinType::Char));
    }

    #[test]
    fn test_integer_binary_ops() {
        let platform = PlatformSpec::riscv64();
        let int_type = BuiltinType::Int {
            width: IntWidth::W32,
            signed: Signedness::Signed,
        };

        assert!(platform.supports_binary_op(&int_type, BinaryOp::Add));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Sub));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Mul));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Div));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Mod));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Lt));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Le));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Gt));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Ge));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Eq));
        assert!(platform.supports_binary_op(&int_type, BinaryOp::Ne));
    }

    #[test]
    fn test_bool_binary_ops() {
        let platform = PlatformSpec::riscv64();
        let bool_type = BuiltinType::Bool;

        assert!(platform.supports_binary_op(&bool_type, BinaryOp::Eq));
        assert!(platform.supports_binary_op(&bool_type, BinaryOp::Ne));
        assert!(!platform.supports_binary_op(&bool_type, BinaryOp::Add));
        assert!(!platform.supports_binary_op(&bool_type, BinaryOp::Lt));
    }

    #[test]
    fn test_float_binary_ops() {
        let platform = PlatformSpec::riscv64();
        let float_type = BuiltinType::F32;

        assert!(platform.supports_binary_op(&float_type, BinaryOp::Add));
        assert!(platform.supports_binary_op(&float_type, BinaryOp::Sub));
        assert!(platform.supports_binary_op(&float_type, BinaryOp::Mul));
        assert!(platform.supports_binary_op(&float_type, BinaryOp::Div));
        assert!(platform.supports_binary_op(&float_type, BinaryOp::Lt));
        assert!(platform.supports_binary_op(&float_type, BinaryOp::Eq));
        assert!(!platform.supports_binary_op(&float_type, BinaryOp::Mod));
    }

    #[test]
    fn test_char_binary_ops() {
        let platform = PlatformSpec::riscv64();
        let char_type = BuiltinType::Char;

        assert!(platform.supports_binary_op(&char_type, BinaryOp::Eq));
        assert!(platform.supports_binary_op(&char_type, BinaryOp::Ne));
        assert!(!platform.supports_binary_op(&char_type, BinaryOp::Add));
        assert!(!platform.supports_binary_op(&char_type, BinaryOp::Lt));
    }

    #[test]
    fn test_type_support_getter() {
        let platform = PlatformSpec::riscv64();
        let int_type = BuiltinType::Int {
            width: IntWidth::W32,
            signed: Signedness::Signed,
        };

        let support = platform.type_support(&int_type);
        assert!(support.is_some());
        let support = support.unwrap();
        assert_eq!(support.ty, int_type);
        assert!(support.supports_binop(BinaryOp::Add));
    }

    #[test]
    fn test_type_support_supports_binop() {
        let platform = PlatformSpec::riscv64();
        let int_type = BuiltinType::Int {
            width: IntWidth::W32,
            signed: Signedness::Signed,
        };

        let support = platform.type_support(&int_type).unwrap();
        assert!(support.supports_binop(BinaryOp::Add));
        assert!(support.supports_binop(BinaryOp::Eq));
    }

    #[test]
    fn test_all_integer_widths_supported() {
        let platform = PlatformSpec::riscv64();
        for width in [IntWidth::W8, IntWidth::W16, IntWidth::W32, IntWidth::W64] {
            for signed in [Signedness::Signed, Signedness::Unsigned] {
                let ty = BuiltinType::Int { width, signed };
                assert!(
                    platform.supports_type(&ty),
                    "Platform should support {:?}",
                    ty
                );
            }
        }
    }
}
