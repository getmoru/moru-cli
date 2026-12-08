// owner: AgentRuntime (supported CLI agent identifier); allowed imports: std; forbidden imports: external crates; callers/tests: cli.rs, harness.rs, runtime.rs, doctor.rs; verification: cargo test.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentRuntime {
    Claude,
    Codex,
    Gemini,
    Agy,
    Grok,
}

impl AgentRuntime {
    pub const ALL: [Self; 5] = [
        Self::Claude,
        Self::Codex,
        Self::Gemini,
        Self::Agy,
        Self::Grok,
    ];

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            "gemini" => Some(Self::Gemini),
            "agy" => Some(Self::Agy),
            "grok" => Some(Self::Grok),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Gemini => "gemini",
            Self::Agy => "agy",
            Self::Grok => "grok",
        }
    }

    pub fn binary_name(self) -> &'static str {
        self.as_str()
    }
}
