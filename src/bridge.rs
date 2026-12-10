// owner: BridgeDetection (per-runtime global Moru Core Runtime Bridge detector); allowed imports: std, crate::agent; forbidden imports: external crates; callers/tests: harness.rs, doctor.rs, bridge::tests; verification: cargo test.

use crate::agent::AgentRuntime;
use std::fs;
use std::path::{Path, PathBuf};

const BRIDGE_MARKER: &str = "Moru Core Runtime Bridge";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeDetection {
    pub expected_path: PathBuf,
    pub detected_path: Option<PathBuf>,
}

impl BridgeDetection {
    #[cfg(test)]
    pub fn is_present(&self) -> bool {
        self.detected_path.is_some()
    }

    pub(crate) fn detect(
        runtime: AgentRuntime,
        home_dir: &Path,
        codex_home: Option<&Path>,
    ) -> Self {
        match runtime {
            AgentRuntime::Claude => {
                let expected = home_dir.join(".claude").join("CLAUDE.md");
                let detected = file_contains_bridge(&expected).then(|| expected.clone());
                Self {
                    expected_path: expected,
                    detected_path: detected,
                }
            }
            AgentRuntime::Codex => {
                let base = codex_home
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| home_dir.join(".codex"));
                let expected = base.join("AGENTS.md");
                let detected = file_contains_bridge(&expected).then(|| expected.clone());
                Self {
                    expected_path: expected,
                    detected_path: detected,
                }
            }
            AgentRuntime::Agy => {
                let expected = home_dir.join(".gemini").join("GEMINI.md");
                let detected = file_contains_bridge(&expected).then(|| expected.clone());
                Self {
                    expected_path: expected,
                    detected_path: detected,
                }
            }
            AgentRuntime::Grok => {
                let rules_dir = home_dir.join(".grok").join("rules");
                let expected = rules_dir.join("moru-core.md");
                let detected = detect_grok_bridge(home_dir, &rules_dir, &expected);
                Self {
                    expected_path: expected,
                    detected_path: detected,
                }
            }
            AgentRuntime::Muse => {
                // Legacy-bridge detector only: Muse's global settings file is
                // the only known global location (a global AGENTS.md location
                // is not confirmed for Muse Code). If one is defined later,
                // point this at it instead.
                let expected = home_dir
                    .join(".config")
                    .join("muse")
                    .join("settings.json");
                let detected = file_contains_bridge(&expected).then(|| expected.clone());
                Self {
                    expected_path: expected,
                    detected_path: detected,
                }
            }
        }
    }
}

fn file_contains_bridge(path: &Path) -> bool {
    fs::read_to_string(path)
        .map(|content| content.contains(BRIDGE_MARKER))
        .unwrap_or(false)
}

fn detect_grok_bridge(home_dir: &Path, rules_dir: &Path, expected: &Path) -> Option<PathBuf> {
    if file_contains_bridge(expected) {
        return Some(expected.to_path_buf());
    }
    if let Ok(entries) = fs::read_dir(rules_dir) {
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        candidates.sort();
        for path in candidates {
            if file_contains_bridge(&path) {
                return Some(path);
            }
        }
    }
    let fallback = home_dir.join(".grok").join("GROK.md");
    if file_contains_bridge(&fallback) {
        return Some(fallback);
    }
    None
}
