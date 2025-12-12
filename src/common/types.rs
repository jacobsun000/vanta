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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinType {
    Bool,
    Int { width: IntWidth, signed: Signedness },
    F32,
    F64,
    Char,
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
        }
    }
}
