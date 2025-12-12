pub mod platform;
pub mod riscv;

use crate::backend::platform::PlatformSpec;
use crate::ir::Program;

pub trait Backend {
    fn generate(program: &Program, platform: &PlatformSpec) -> Vec<String>;
}

#[derive(Default)]
pub struct AsmBuilder {
    pub asm: Vec<String>,
}

impl AsmBuilder {
    pub fn emit(&mut self, s: &str) {
        self.asm.push(s.into());
    }

    pub fn into_vec(self) -> Vec<String> {
        self.asm
    }
}
