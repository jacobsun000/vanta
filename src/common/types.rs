#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntWidth {
    W8,
    W16,
    W32,
    W64,
}

impl IntWidth {
    pub fn bits(self) -> u32 {
        match self {
            IntWidth::W8 => 8,
            IntWidth::W16 => 16,
            IntWidth::W32 => 32,
            IntWidth::W64 => 64,
        }
    }

    pub fn bytes(self) -> usize {
        (self.bits() / 8) as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Signedness {
    Signed,
    Unsigned,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BuiltinType {
    Bool,
    Int { width: IntWidth, signed: Signedness },
    F32,
    F64,
    Char,
    Array { base_type: Box<BuiltinType>, size: usize },
}

impl BuiltinType {
    pub fn is_integer(self) -> bool {
        matches!(self, BuiltinType::Int { .. })
    }

    pub fn is_float(self) -> bool {
        matches!(self, BuiltinType::F32 | BuiltinType::F64)
    }

    pub fn size_in_bytes(self) -> usize {
        match self {
            BuiltinType::Bool => 1,
            BuiltinType::Int { width, .. } => width.bytes(),
            BuiltinType::F32 => 4,
            BuiltinType::F64 => 8,
            BuiltinType::Char => 4, // Unicode scalar value
            BuiltinType::Array { base_type, size } => base_type.size_in_bytes() * size,
        }
    }
}

pub fn parse_builtin(name: &str, word_size: usize) -> Option<BuiltinType> {
    let int = |width, signed| BuiltinType::Int { width, signed };
    let signed = Signedness::Signed;
    let unsigned = Signedness::Unsigned;
    match name {
        "i8" => Some(int(IntWidth::W8, signed)),
        "i16" => Some(int(IntWidth::W16, signed)),
        "i32" => Some(int(IntWidth::W32, signed)),
        "i64" => Some(int(IntWidth::W64, signed)),
        "isize" => Some(int(
            match word_size {
                1..=1 => IntWidth::W8,
                2..=2 => IntWidth::W16,
                3..=4 => IntWidth::W32,
                _ => IntWidth::W64,
            },
            signed,
        )),
        "u8" => Some(int(IntWidth::W8, unsigned)),
        "u16" => Some(int(IntWidth::W16, unsigned)),
        "u32" => Some(int(IntWidth::W32, unsigned)),
        "u64" => Some(int(IntWidth::W64, unsigned)),
        "usize" => Some(int(
            match word_size {
                1..=1 => IntWidth::W8,
                2..=2 => IntWidth::W16,
                3..=4 => IntWidth::W32,
                _ => IntWidth::W64,
            },
            unsigned,
        )),
        "bool" => Some(BuiltinType::Bool),
        "f32" => Some(BuiltinType::F32),
        "f64" => Some(BuiltinType::F64),
        "char" => Some(BuiltinType::Char),
        _ => None,
    }
}

impl std::fmt::Display for BuiltinType {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            BuiltinType::Bool => write!(f, "bool"),
            BuiltinType::Int { width, signed } => {
                let sign_str = match signed {
                    Signedness::Signed => "i",
                    Signedness::Unsigned => "u",
                };
                let width_str = match width {
                    IntWidth::W8 => "8",
                    IntWidth::W16 => "16",
                    IntWidth::W32 => "32",
                    IntWidth::W64 => "64",
                };
                write!(f, "{}{}", sign_str, width_str)
            }
            BuiltinType::F32 => write!(f, "f32"),
            BuiltinType::F64 => write!(f, "f64"),
            BuiltinType::Char => write!(f, "char"),
            BuiltinType::Array { base_type, size } => write!(f, "[{}; {}]", base_type, size),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_int_width_bits() {
        assert_eq!(IntWidth::W8.bits(), 8);
        assert_eq!(IntWidth::W16.bits(), 16);
        assert_eq!(IntWidth::W32.bits(), 32);
        assert_eq!(IntWidth::W64.bits(), 64);
    }

    #[test]
    fn test_int_width_bytes() {
        assert_eq!(IntWidth::W8.bytes(), 1);
        assert_eq!(IntWidth::W16.bytes(), 2);
        assert_eq!(IntWidth::W32.bytes(), 4);
        assert_eq!(IntWidth::W64.bytes(), 8);
    }

    #[test]
    fn test_builtin_type_is_integer() {
        assert!(BuiltinType::Int {
            width: IntWidth::W32,
            signed: Signedness::Signed
        }
        .is_integer());
        assert!(BuiltinType::Int {
            width: IntWidth::W64,
            signed: Signedness::Unsigned
        }
        .is_integer());
        assert!(!BuiltinType::Bool.is_integer());
        assert!(!BuiltinType::F32.is_integer());
        assert!(!BuiltinType::F64.is_integer());
        assert!(!BuiltinType::Char.is_integer());
    }

    #[test]
    fn test_builtin_type_is_float() {
        assert!(BuiltinType::F32.is_float());
        assert!(BuiltinType::F64.is_float());
        assert!(!BuiltinType::Bool.is_float());
        assert!(!BuiltinType::Int {
            width: IntWidth::W32,
            signed: Signedness::Signed
        }
        .is_float());
        assert!(!BuiltinType::Char.is_float());
    }

    #[test]
    fn test_builtin_type_size_in_bytes() {
        assert_eq!(BuiltinType::Bool.size_in_bytes(), 1);
        assert_eq!(
            BuiltinType::Int {
                width: IntWidth::W8,
                signed: Signedness::Signed
            }
            .size_in_bytes(),
            1
        );
        assert_eq!(
            BuiltinType::Int {
                width: IntWidth::W16,
                signed: Signedness::Unsigned
            }
            .size_in_bytes(),
            2
        );
        assert_eq!(
            BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed
            }
            .size_in_bytes(),
            4
        );
        assert_eq!(
            BuiltinType::Int {
                width: IntWidth::W64,
                signed: Signedness::Unsigned
            }
            .size_in_bytes(),
            8
        );
        assert_eq!(BuiltinType::F32.size_in_bytes(), 4);
        assert_eq!(BuiltinType::F64.size_in_bytes(), 8);
        assert_eq!(BuiltinType::Char.size_in_bytes(), 4);
    }

    #[test]
    fn test_parse_builtin_signed_integers() {
        assert_eq!(
            parse_builtin("i8", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W8,
                signed: Signedness::Signed
            })
        );
        assert_eq!(
            parse_builtin("i16", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W16,
                signed: Signedness::Signed
            })
        );
        assert_eq!(
            parse_builtin("i32", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed
            })
        );
        assert_eq!(
            parse_builtin("i64", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W64,
                signed: Signedness::Signed
            })
        );
    }

    #[test]
    fn test_parse_builtin_unsigned_integers() {
        assert_eq!(
            parse_builtin("u8", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W8,
                signed: Signedness::Unsigned
            })
        );
        assert_eq!(
            parse_builtin("u16", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W16,
                signed: Signedness::Unsigned
            })
        );
        assert_eq!(
            parse_builtin("u32", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Unsigned
            })
        );
        assert_eq!(
            parse_builtin("u64", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W64,
                signed: Signedness::Unsigned
            })
        );
    }

    #[test]
    fn test_parse_builtin_isize_word_sizes() {
        assert_eq!(
            parse_builtin("isize", 1),
            Some(BuiltinType::Int {
                width: IntWidth::W8,
                signed: Signedness::Signed
            })
        );
        assert_eq!(
            parse_builtin("isize", 2),
            Some(BuiltinType::Int {
                width: IntWidth::W16,
                signed: Signedness::Signed
            })
        );
        assert_eq!(
            parse_builtin("isize", 4),
            Some(BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed
            })
        );
        assert_eq!(
            parse_builtin("isize", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W64,
                signed: Signedness::Signed
            })
        );
    }

    #[test]
    fn test_parse_builtin_usize_word_sizes() {
        assert_eq!(
            parse_builtin("usize", 1),
            Some(BuiltinType::Int {
                width: IntWidth::W8,
                signed: Signedness::Unsigned
            })
        );
        assert_eq!(
            parse_builtin("usize", 2),
            Some(BuiltinType::Int {
                width: IntWidth::W16,
                signed: Signedness::Unsigned
            })
        );
        assert_eq!(
            parse_builtin("usize", 4),
            Some(BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Unsigned
            })
        );
        assert_eq!(
            parse_builtin("usize", 8),
            Some(BuiltinType::Int {
                width: IntWidth::W64,
                signed: Signedness::Unsigned
            })
        );
    }

    #[test]
    fn test_parse_builtin_other_types() {
        assert_eq!(parse_builtin("bool", 8), Some(BuiltinType::Bool));
        assert_eq!(parse_builtin("f32", 8), Some(BuiltinType::F32));
        assert_eq!(parse_builtin("f64", 8), Some(BuiltinType::F64));
        assert_eq!(parse_builtin("char", 8), Some(BuiltinType::Char));
    }

    #[test]
    fn test_parse_builtin_invalid() {
        assert_eq!(parse_builtin("invalid", 8), None);
        assert_eq!(parse_builtin("string", 8), None);
        assert_eq!(parse_builtin("i128", 8), None);
        assert_eq!(parse_builtin("", 8), None);
    }

    #[test]
    fn test_builtin_type_display() {
        assert_eq!(BuiltinType::Bool.to_string(), "bool");
        assert_eq!(
            BuiltinType::Int {
                width: IntWidth::W32,
                signed: Signedness::Signed
            }
            .to_string(),
            "i32"
        );
        assert_eq!(
            BuiltinType::Int {
                width: IntWidth::W64,
                signed: Signedness::Unsigned
            }
            .to_string(),
            "u64"
        );
        assert_eq!(BuiltinType::F32.to_string(), "f32");
        assert_eq!(BuiltinType::F64.to_string(), "f64");
        assert_eq!(BuiltinType::Char.to_string(), "char");
    }
}
