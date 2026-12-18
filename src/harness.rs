// owner: MoruEnvironment (Moru Core discovery, harness mode resolution, zero-footprint prompt assembly); allowed imports: std, crate::{agent, bridge, harness_mode, harness_policy}; forbidden imports: external crates; callers/tests: main.rs, runtime.rs, doctor.rs, harness::tests; verification: cargo test.

use crate::agent::AgentRuntime;
use crate::bridge::BridgeDetection;
use crate::harness_mode::HarnessMode;
use crate::harness_policy::HarnessPolicy;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoruEnvironment {
    pub home_dir: PathBuf,
    pub codex_home: Option<PathBuf>,
    pub moru_dir: PathBuf,
    pub moru_core_root: Option<PathBuf>,
    pub moru_hook_bin: Option<PathBuf>,
}

impl MoruEnvironment {
    pub fn discover() -> Self {
        let home_dir = env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let codex_home = env::var_os("CODEX_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        Self::from_home_with_codex_home(&home_dir, codex_home)
    }

    #[cfg(test)]
    pub(crate) fn from_home(home_dir: &Path) -> Self {
        Self::from_home_with_codex_home(home_dir, None)
    }

    pub(crate) fn from_home_with_codex_home(home_dir: &Path, codex_home: Option<PathBuf>) -> Self {
        let moru_dir = home_dir.join(".moru");
        let moru_core_root = resolve_moru_core_root(&moru_dir);
        let hook_candidate = moru_dir.join("bin").join("moru-hook");
        let moru_hook_bin = if hook_candidate.is_file() {
            Some(hook_candidate)
        } else {
            None
        };
        Self {
            home_dir: home_dir.to_path_buf(),
            codex_home,
            moru_dir,
            moru_core_root,
            moru_hook_bin,
        }
    }

    pub(crate) fn detect_bridge(&self, runtime: AgentRuntime) -> BridgeDetection {
        BridgeDetection::detect(runtime, &self.home_dir, self.codex_home.as_deref())
    }

    pub(crate) fn resolve_harness_mode(
        &self,
        runtime: AgentRuntime,
        policy: HarnessPolicy,
    ) -> (HarnessMode, BridgeDetection) {
        let bridge = self.detect_bridge(runtime);
        let mode = match policy {
            HarnessPolicy::Disable => HarnessMode::Raw,
            HarnessPolicy::Auto | HarnessPolicy::Force => HarnessMode::Injected,
        };
        (mode, bridge)
    }

    /// Build a compact zero-footprint harness instruction injected at runtime without editing repo AGENTS.md.
    pub fn build_harness_prompt(&self, project_dir: &Path) -> String {
        let launcher = self
            .moru_hook_bin
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "~/.moru/bin/moru-hook".to_string());
        let rules_root = self
            .moru_core_root
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "~/.moru/core".to_string());

        format!(
            "[Moru Zero-Footprint Runtime Harness]\n\
             Project root: {}\n\
             Moru Core: {rules_root}\n\
             Launcher: {launcher}\n\
             - Repo-local instructions win for product paths, commands, and policy; do not insert Moru routing blocks into target repo AGENTS.md.\n\
             - Read-only lookup, explanation, status, and diagnosis answer directly with bounded evidence (no start/review/finish).\n\
             - Before authorized edits, run `{launcher} start --project {} --rules {rules_root} --command <route> --request \"<USER_REQUEST>\"` once, keep VibeGuard green, verify changes with focused tests, and run `{launcher} review` + `{launcher} finish` before final report or commit.\n\
             - Default versioning: weekly CalVer — package/app version and Git release tag `YY.WW.N`, no `v` prefix (never default new projects to `0.1.0` unless the repo declares SemVer).\n\
             - Never print secret values or push/deploy/delete data without explicit user authority.",
            project_dir.display(),
            project_dir.display(),
        )
    }
}

fn resolve_moru_core_root(moru_dir: &Path) -> Option<PathBuf> {
    if let Ok(raw) = env::var("MORU_CORE_ROOT") {
        let p = PathBuf::from(raw.trim());
        if p.is_dir() {
            return Some(p);
        }
    }
    let root_file = moru_dir.join("moru-root");
    if let Ok(content) = fs::read_to_string(&root_file) {
        let candidate = PathBuf::from(content.trim());
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    let default_core = moru_dir.join("core");
    if default_core.is_dir() {
        return Some(default_core);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_tmp(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        env::temp_dir().join(format!("moru-cli-{label}-{}-{stamp}", std::process::id()))
    }

    #[test]
    fn resolves_moru_root_and_builds_zero_footprint_prompt() {
        let tmp = unique_tmp("harness");
        let moru_dir = tmp.join(".moru");
        let core_dir = tmp.join("moru-core-checkout");
        let bin_dir = moru_dir.join("bin");
        fs::create_dir_all(&core_dir).unwrap();
        fs::create_dir_all(&bin_dir).unwrap();
        fs::write(
            moru_dir.join("moru-root"),
            format!("{}\n", core_dir.display()),
        )
        .unwrap();
        fs::write(bin_dir.join("moru-hook"), "#!/bin/sh\n").unwrap();

        let info = MoruEnvironment::from_home(&tmp);
        assert_eq!(info.moru_core_root.as_deref(), Some(core_dir.as_path()));
        assert!(info.moru_hook_bin.is_some());

        let prompt = info.build_harness_prompt(Path::new("/tmp/demo-repo"));
        assert!(prompt.contains("[Moru Zero-Footprint Runtime Harness]"));
        assert!(prompt.contains("/tmp/demo-repo"));
        assert!(prompt.contains("do not insert Moru routing blocks"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn detects_global_bridges_and_resolves_harness_modes() {
        let tmp = unique_tmp("bridge");
        fs::create_dir_all(&tmp).unwrap();

        let env_absent = MoruEnvironment::from_home(&tmp);
        for rt in AgentRuntime::ALL {
            let (mode, bridge) = env_absent.resolve_harness_mode(rt, HarnessPolicy::Auto);
            assert!(!bridge.is_present());
            assert_eq!(mode, HarnessMode::Injected);
            assert_eq!(
                env_absent
                    .resolve_harness_mode(rt, HarnessPolicy::Disable)
                    .0,
                HarnessMode::Raw
            );
        }

        let custom_codex = tmp.join("custom-codex");
        for file in [
            tmp.join(".claude").join("CLAUDE.md"),
            custom_codex.join("AGENTS.md"),
            tmp.join(".gemini").join("GEMINI.md"),
            tmp.join(".grok").join("rules").join("moru-core.md"),
            tmp.join(".config").join("muse").join("settings.json"),
        ] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "## Moru Core Runtime Bridge\n").unwrap();
        }

        let env_present = MoruEnvironment::from_home_with_codex_home(&tmp, Some(custom_codex));
        for rt in AgentRuntime::ALL {
            let (mode, bridge) = env_present.resolve_harness_mode(rt, HarnessPolicy::Auto);
            assert!(bridge.is_present());
            // Always inject by default even when a legacy global bridge exists.
            assert_eq!(mode, HarnessMode::Injected);
            assert_eq!(
                env_present.resolve_harness_mode(rt, HarnessPolicy::Force).0,
                HarnessMode::Injected
            );
            assert_eq!(
                env_present
                    .resolve_harness_mode(rt, HarnessPolicy::Disable)
                    .0,
                HarnessMode::Raw
            );
        }

        let _ = fs::remove_dir_all(&tmp);
    }
}
