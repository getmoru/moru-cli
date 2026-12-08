// owner: MoruEnvironment (Moru Core discovery + zero-footprint prompt assembly); allowed imports: std; forbidden imports: external crates; callers/tests: main.rs, runtime.rs, doctor.rs, harness::tests; verification: cargo test.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoruEnvironment {
    pub home_dir: PathBuf,
    pub moru_dir: PathBuf,
    pub moru_core_root: Option<PathBuf>,
    pub moru_hook_bin: Option<PathBuf>,
}

impl MoruEnvironment {
    pub fn discover() -> Self {
        let home_dir = env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::from_home(&home_dir)
    }

    pub fn from_home(home_dir: &Path) -> Self {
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
            moru_dir,
            moru_core_root,
            moru_hook_bin,
        }
    }

    /// Build a compact zero-footprint harness instruction injected at runtime without editing repo AGENTS.md.
    pub fn build_harness_prompt(&self, project_root: &Path) -> String {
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
             - Never print secret values or push/deploy/delete data without explicit user authority.",
            project_root.display(),
            project_root.display(),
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

    #[test]
    fn resolves_moru_root_and_builds_zero_footprint_prompt() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = env::temp_dir().join(format!("moru-cli-harness-test-{stamp}"));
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
}
