pub mod riscv;

pub struct AsmBuilder {
    pub asm: Vec<String>,
}

impl AsmBuilder {
    pub fn new() -> Self {
        Self { asm: Vec::new() }
    }

    pub fn emit(&mut self, s: &str) {
        self.asm.push(s.into());
    }

    pub fn into_vec(self) -> Vec<String> {
        self.asm
    }
}
