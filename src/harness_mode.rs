// owner: HarnessMode (resolved launch harness mode); allowed imports: std; forbidden imports: external crates; callers/tests: harness.rs, runtime.rs, main.rs; verification: cargo test.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessMode {
    Bridge,
    Injected,
    Raw,
}

impl HarnessMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bridge => "bridge",
            Self::Injected => "injected",
            Self::Raw => "raw",
        }
    }
}
