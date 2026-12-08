// owner: AgentRuntime (supported CLI agent identifier); allowed imports: std; forbidden imports: external crates; callers/tests: cli.rs, runtime.rs, doctor.rs; verification: cargo test.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentRuntime {
    Claude,
    Codex,
    Grok,
    Agy,
}

impl AgentRuntime {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            "grok" => Some(Self::Grok),
            "agy" => Some(Self::Agy),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Grok => "grok",
            Self::Agy => "agy",
        }
    }

    pub fn binary_name(self) -> &'static str {
        self.as_str()
    }
}
