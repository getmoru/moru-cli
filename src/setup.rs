// owner: run_setup (interactive and non-interactive moru setup command); allowed imports: std, crate::{agent, config, harness, runtime}; forbidden imports: external crates; callers/tests: main.rs; verification: cargo test.

use crate::agent::AgentRuntime;
use crate::config::CliConfig;
use crate::harness::MoruEnvironment;
use crate::runtime::LaunchPlan;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

const MORU_CORE_REPO_URL: &str = "https://github.com/taehwandev/moru-core.git";

pub fn run_setup(runtime_arg: Option<AgentRuntime>) -> Result<(), String> {
    let env_info = MoruEnvironment::discover();
    let existing = CliConfig::load(&env_info.moru_dir);

    let chosen = match runtime_arg {
        Some(rt) => rt,
        None => prompt_default_runtime(&existing)?,
    };

    let cfg = CliConfig {
        default_runtime: Some(chosen),
    };
    let saved_path = cfg.save(&env_info.moru_dir)?;
    println!(
        "Default runtime set to `{}` ({})",
        chosen.as_str(),
        saved_path.display()
    );

    if let Some(core_root) = &env_info.moru_core_root {
        println!("Moru Core: OK ({})", core_root.display());
        return Ok(());
    }

    let target_core = env_info.moru_dir.join("core");
    if runtime_arg.is_some() {
        println!(
            "Moru Core: MISSING. Run interactive `moru setup` to clone {} into {}, or point ~/.moru/moru-root to an existing checkout.",
            MORU_CORE_REPO_URL,
            target_core.display()
        );
        return Ok(());
    }

    if prompt_confirm(&format!(
        "Moru Core not found. Clone {} into {}? [y/N]: ",
        MORU_CORE_REPO_URL,
        target_core.display()
    ))? {
        clone_moru_core(&target_core)?;
        println!("Cloned Moru Core into {}", target_core.display());
    } else {
        println!(
            "Skipped cloning Moru Core. You can run `moru setup` later or set MORU_CORE_ROOT / ~/.moru/moru-root."
        );
    }
    Ok(())
}

fn prompt_default_runtime(existing: &CliConfig) -> Result<AgentRuntime, String> {
    let installed: Vec<AgentRuntime> = AgentRuntime::ALL
        .into_iter()
        .filter(|rt| LaunchPlan::find_in_path(rt.binary_name()).is_some())
        .collect();
    let fallback = existing
        .default_runtime
        .or_else(|| installed.first().copied())
        .unwrap_or(AgentRuntime::Claude);

    println!("Available runtimes:");
    for rt in AgentRuntime::ALL {
        let status = if installed.contains(&rt) {
            "installed"
        } else {
            "not in PATH"
        };
        println!(
            "  - {:<8} [{}] ({})",
            rt.as_str(),
            rt.aliases().join(","),
            status
        );
    }

    print!("Default runtime [{}]: ", fallback.as_str());
    io::stdout()
        .flush()
        .map_err(|e| format!("failed to flush stdout: {e}"))?;
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|e| format!("failed to read stdin: {e}"))?;
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(fallback);
    }
    AgentRuntime::parse(trimmed).ok_or_else(|| {
        format!(
            "unsupported runtime `{trimmed}` (expected: {})",
            AgentRuntime::expected_names()
        )
    })
}

fn prompt_confirm(prompt: &str) -> Result<bool, String> {
    print!("{prompt}");
    io::stdout()
        .flush()
        .map_err(|e| format!("failed to flush stdout: {e}"))?;
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|e| format!("failed to read stdin: {e}"))?;
    let answer = input.trim().to_ascii_lowercase();
    Ok(answer == "y" || answer == "yes")
}

fn clone_moru_core(target_core: &Path) -> Result<(), String> {
    if let Some(parent) = target_core.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let output = Command::new("git")
        .args(["clone", MORU_CORE_REPO_URL])
        .arg(target_core)
        .output()
        .map_err(|e| format!("failed to run `git clone`: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("git clone failed: {stderr}"));
    }
    Ok(())
}
