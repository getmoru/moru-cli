// owner: run_update (moru update for owned ~/.moru/core clone); allowed imports: std, crate::harness; forbidden imports: external crates; callers/tests: main.rs, update::tests; verification: cargo test.

use crate::harness::MoruEnvironment;
use std::path::Path;
use std::process::Command;

pub fn run_update() -> Result<(), String> {
    let env_info = MoruEnvironment::discover();
    let msg = update_owned_core(&env_info)?;
    println!("{msg}");
    println!(
        "To update the `moru` binary: pull moru-cli and run `./scripts/install.sh --from-source` (or use Homebrew / GitHub Releases after the first release)."
    );
    Ok(())
}

fn update_owned_core(env_info: &MoruEnvironment) -> Result<String, String> {
    let owned_core = env_info.moru_dir.join("core");

    if let Some(active_root) = &env_info.moru_core_root {
        if active_root != &owned_core {
            return Ok(format!(
                "Moru Core is using external checkout {}; skipping `git pull` (only owned {} is updated by `moru update`).",
                active_root.display(),
                owned_core.display()
            ));
        }
    }

    if !owned_core.is_dir() {
        return Ok(format!(
            "No owned Moru Core clone at {}. Run `moru setup` to clone it.",
            owned_core.display()
        ));
    }
    if !owned_core.join(".git").exists() {
        return Err(format!(
            "{} is not a git repository; cannot update automatically",
            owned_core.display()
        ));
    }

    ensure_clean_worktree(&owned_core)?;

    let pull = Command::new("git")
        .args(["pull", "--ff-only"])
        .current_dir(&owned_core)
        .output()
        .map_err(|e| format!("failed to run `git pull --ff-only`: {e}"))?;
    if !pull.status.success() {
        let stderr = String::from_utf8_lossy(&pull.stderr).trim().to_string();
        return Err(format!("git pull --ff-only failed: {stderr}"));
    }
    let stdout = String::from_utf8_lossy(&pull.stdout).trim().to_string();
    Ok(format!(
        "Updated {} ({})",
        owned_core.display(),
        if stdout.is_empty() { "ok" } else { &stdout }
    ))
}

fn ensure_clean_worktree(repo_dir: &Path) -> Result<(), String> {
    let status = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(repo_dir)
        .output()
        .map_err(|e| format!("failed to run `git status`: {e}"))?;
    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr).trim().to_string();
        return Err(format!("git status failed: {stderr}"));
    }
    if !String::from_utf8_lossy(&status.stdout).trim().is_empty() {
        return Err(format!(
            "{} has uncommitted changes; commit or clean it before running `moru update`",
            repo_dir.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_tmp(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        env::temp_dir().join(format!("moru-cli-{label}-{}-{stamp}", std::process::id()))
    }

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn updates_clean_owned_clone_and_refuses_dirty_or_external() {
        let tmp = unique_tmp("update");
        let upstream = tmp.join("upstream");
        let home = tmp.join("home");
        let moru_dir = home.join(".moru");
        let owned_core = moru_dir.join("core");
        fs::create_dir_all(&upstream).unwrap();
        fs::create_dir_all(&moru_dir).unwrap();

        git(&upstream, &["init", "-b", "main"]);
        git(&upstream, &["config", "user.email", "test@example.com"]);
        git(&upstream, &["config", "user.name", "Test"]);
        fs::write(upstream.join("README.md"), "v1\n").unwrap();
        git(&upstream, &["add", "README.md"]);
        git(&upstream, &["commit", "-m", "init"]);

        git(&moru_dir, &["clone", upstream.to_str().unwrap(), "core"]);

        // Advance upstream
        fs::write(upstream.join("README.md"), "v2\n").unwrap();
        git(&upstream, &["add", "README.md"]);
        git(&upstream, &["commit", "-m", "v2"]);

        let env_owned = MoruEnvironment {
            home_dir: home.clone(),
            codex_home: None,
            moru_dir: moru_dir.clone(),
            moru_core_root: Some(owned_core.clone()),
            moru_hook_bin: None,
        };
        let msg = update_owned_core(&env_owned).unwrap();
        assert!(msg.contains("Updated"));
        assert_eq!(
            fs::read_to_string(owned_core.join("README.md")).unwrap(),
            "v2\n"
        );

        // Dirty owned clone is refused
        fs::write(owned_core.join("dirty.txt"), "x").unwrap();
        assert!(update_owned_core(&env_owned).is_err());

        // External checkout pointed by moru-root is never touched
        let env_external = MoruEnvironment {
            moru_core_root: Some(upstream.clone()),
            ..env_owned
        };
        let skipped = update_owned_core(&env_external).unwrap();
        assert!(skipped.contains("external checkout"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
