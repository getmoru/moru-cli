// owner: AgentRuntime & RuntimeSpec (single source of truth for supported runtimes and aliases); allowed imports: std; forbidden imports: external crates; callers/tests: cli.rs, bridge.rs, config.rs, doctor.rs, harness.rs, main.rs, runtime.rs, runtimes.rs, setup.rs, agent::tests; verification: cargo test.

pub(crate) const RESERVED_SUBCOMMANDS: &[&str] = &[
    "setup", "status", "doctor", "update", "run", "runtimes", "help", "version",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentRuntime {
    Claude,
    Codex,
    Agy,
    Grok,
    Muse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RuntimeSpec {
    pub runtime: AgentRuntime,
    pub id: &'static str,
    pub aliases: &'static [&'static str],
    pub display_name: &'static str,
    pub binary: &'static str,
    pub injection: &'static str,
}

impl AgentRuntime {
    const SPECS: [RuntimeSpec; 5] = [
        RuntimeSpec {
            runtime: Self::Claude,
            id: "claude",
            aliases: &["cc"],
            display_name: "Claude Code",
            binary: "claude",
            injection: "--append-system-prompt + --add-dir",
        },
        RuntimeSpec {
            runtime: Self::Codex,
            id: "codex",
            aliases: &["cx"],
            display_name: "Codex CLI",
            binary: "codex",
            injection: "-c developer_instructions + --add-dir",
        },
        RuntimeSpec {
            runtime: Self::Agy,
            id: "agy",
            aliases: &["ag"],
            display_name: "Antigravity (Google)",
            binary: "agy",
            injection: "--add-dir + -i (or prepend prompt flag)",
        },
        RuntimeSpec {
            runtime: Self::Grok,
            id: "grok",
            aliases: &["gk"],
            display_name: "Grok Build",
            binary: "grok",
            injection: "--rules",
        },
        RuntimeSpec {
            runtime: Self::Muse,
            id: "muse",
            aliases: &["mu"],
            display_name: "Muse Code",
            binary: "muse",
            // Muse Code has no --append-system-prompt equivalent (verified
            // 2026-12-10 against the official launch-flags docs). The harness
            // is prepended to the initial positional prompt instead (AGY style).
            injection: "prepend to initial prompt (positional)",
        },
    ];

    pub const ALL: [Self; 5] = [
        Self::Claude,
        Self::Codex,
        Self::Agy,
        Self::Grok,
        Self::Muse,
    ];

    pub fn parse(raw: &str) -> Option<Self> {
        for spec in &Self::SPECS {
            if spec.id == raw || spec.aliases.contains(&raw) {
                return Some(spec.runtime);
            }
        }
        None
    }

    fn spec(self) -> &'static RuntimeSpec {
        match self {
            Self::Claude => &Self::SPECS[0],
            Self::Codex => &Self::SPECS[1],
            Self::Agy => &Self::SPECS[2],
            Self::Grok => &Self::SPECS[3],
            Self::Muse => &Self::SPECS[4],
        }
    }

    pub fn as_str(self) -> &'static str {
        self.spec().id
    }

    pub fn aliases(self) -> &'static [&'static str] {
        self.spec().aliases
    }

    pub fn display_name(self) -> &'static str {
        self.spec().display_name
    }

    pub fn binary_name(self) -> &'static str {
        self.spec().binary
    }

    pub fn injection(self) -> &'static str {
        self.spec().injection
    }

    pub fn expected_names() -> String {
        Self::SPECS
            .iter()
            .map(|spec| {
                if spec.aliases.is_empty() {
                    spec.id.to_string()
                } else {
                    format!("{} ({})", spec.id, spec.aliases.join(", "))
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

const fn str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut i = 0;
    while i < ab.len() {
        if ab[i] != bb[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn is_invalid_token(token: &str) -> bool {
    let bytes = token.as_bytes();
    bytes.is_empty() || bytes[0] == b'-'
}

const fn contains_str(list: &[&str], needle: &str) -> bool {
    let mut i = 0;
    while i < list.len() {
        if str_eq(list[i], needle) {
            return true;
        }
        i += 1;
    }
    false
}

const fn validate_runtime_table(specs: &[RuntimeSpec], reserved: &[&str]) -> Option<&'static str> {
    let mut i = 0;
    while i < specs.len() {
        let spec = &specs[i];
        if is_invalid_token(spec.id) {
            return Some("runtime id must be non-empty and not start with '-'");
        }
        if contains_str(reserved, spec.id) {
            return Some("runtime id collides with reserved subcommand");
        }
        if str_eq(spec.id, "gemini") || str_eq(spec.binary, "gemini") {
            return Some("gemini runtime is removed; use agy");
        }

        let mut j = i + 1;
        while j < specs.len() {
            if str_eq(spec.id, specs[j].id) {
                return Some("duplicate runtime id");
            }
            j += 1;
        }

        let mut a = 0;
        while a < spec.aliases.len() {
            let alias = spec.aliases[a];
            if is_invalid_token(alias) {
                return Some("runtime alias must be non-empty and not start with '-'");
            }
            if contains_str(reserved, alias) {
                return Some("runtime alias collides with reserved subcommand");
            }
            if str_eq(alias, "gemini") {
                return Some("gemini alias is removed; use agy");
            }
            let mut k = 0;
            while k < specs.len() {
                if str_eq(alias, specs[k].id) {
                    return Some("runtime alias collides with runtime id");
                }
                let mut b = 0;
                while b < specs[k].aliases.len() {
                    if !(k == i && b == a) && str_eq(alias, specs[k].aliases[b]) {
                        return Some("duplicate runtime alias");
                    }
                    b += 1;
                }
                k += 1;
            }
            a += 1;
        }
        i += 1;
    }
    None
}

const _: () = {
    if validate_runtime_table(&AgentRuntime::SPECS, RESERVED_SUBCOMMANDS).is_some() {
        panic!("AgentRuntime::SPECS contains invalid or colliding id/alias");
    }
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_names_and_two_letter_aliases() {
        assert_eq!(AgentRuntime::parse("claude"), Some(AgentRuntime::Claude));
        assert_eq!(AgentRuntime::parse("cc"), Some(AgentRuntime::Claude));
        assert_eq!(AgentRuntime::parse("codex"), Some(AgentRuntime::Codex));
        assert_eq!(AgentRuntime::parse("cx"), Some(AgentRuntime::Codex));
        assert_eq!(AgentRuntime::parse("agy"), Some(AgentRuntime::Agy));
        assert_eq!(AgentRuntime::parse("ag"), Some(AgentRuntime::Agy));
        assert_eq!(AgentRuntime::parse("grok"), Some(AgentRuntime::Grok));
        assert_eq!(AgentRuntime::parse("gk"), Some(AgentRuntime::Grok));
        assert_eq!(AgentRuntime::parse("muse"), Some(AgentRuntime::Muse));
        assert_eq!(AgentRuntime::parse("mu"), Some(AgentRuntime::Muse));
    }

    #[test]
    fn rejects_gemini_and_unknown_names() {
        assert_eq!(AgentRuntime::parse("gemini"), None);
        assert_eq!(AgentRuntime::parse("gm"), None);
        assert_eq!(AgentRuntime::parse(""), None);
        assert_eq!(AgentRuntime::parse("CC"), None);
    }

    #[test]
    fn specs_match_all_and_pass_validation() {
        assert_eq!(AgentRuntime::SPECS.len(), AgentRuntime::ALL.len());
        for (spec, rt) in AgentRuntime::SPECS.iter().zip(AgentRuntime::ALL.iter()) {
            assert_eq!(spec.runtime, *rt);
            assert_eq!(rt.spec(), spec);
            assert_eq!(rt.as_str(), spec.id);
            assert_eq!(rt.binary_name(), spec.binary);
        }
        assert_eq!(
            validate_runtime_table(&AgentRuntime::SPECS, RESERVED_SUBCOMMANDS),
            None
        );
    }

    #[test]
    fn validator_rejects_subcommand_and_alias_collisions() {
        let subcommand_collision = [RuntimeSpec {
            runtime: AgentRuntime::Claude,
            id: "claude",
            aliases: &["run"],
            display_name: "Claude Code",
            binary: "claude",
            injection: "--append-system-prompt + --add-dir",
        }];
        assert_eq!(
            validate_runtime_table(&subcommand_collision, RESERVED_SUBCOMMANDS),
            Some("runtime alias collides with reserved subcommand")
        );

        let dup_alias = [
            RuntimeSpec {
                runtime: AgentRuntime::Claude,
                id: "claude",
                aliases: &["cc"],
                display_name: "Claude Code",
                binary: "claude",
                injection: "--append-system-prompt + --add-dir",
            },
            RuntimeSpec {
                runtime: AgentRuntime::Codex,
                id: "codex",
                aliases: &["cc"],
                display_name: "Codex CLI",
                binary: "codex",
                injection: "-c developer_instructions + --add-dir",
            },
        ];
        assert_eq!(
            validate_runtime_table(&dup_alias, RESERVED_SUBCOMMANDS),
            Some("duplicate runtime alias")
        );

        let alias_matches_id = [
            RuntimeSpec {
                runtime: AgentRuntime::Claude,
                id: "claude",
                aliases: &["codex"],
                display_name: "Claude Code",
                binary: "claude",
                injection: "--append-system-prompt + --add-dir",
            },
            RuntimeSpec {
                runtime: AgentRuntime::Codex,
                id: "codex",
                aliases: &["cx"],
                display_name: "Codex CLI",
                binary: "codex",
                injection: "-c developer_instructions + --add-dir",
            },
        ];
        assert_eq!(
            validate_runtime_table(&alias_matches_id, RESERVED_SUBCOMMANDS),
            Some("runtime alias collides with runtime id")
        );

        let gemini_reintroduced = [RuntimeSpec {
            runtime: AgentRuntime::Agy,
            id: "gemini",
            aliases: &["gm"],
            display_name: "Gemini",
            binary: "gemini",
            injection: "-i",
        }];
        assert_eq!(
            validate_runtime_table(&gemini_reintroduced, RESERVED_SUBCOMMANDS),
            Some("gemini runtime is removed; use agy")
        );
    }
}
