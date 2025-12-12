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
        }
    }
}
