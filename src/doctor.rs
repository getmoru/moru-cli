// owner: run_doctor (moru doctor diagnostic output); allowed imports: std, crate::{cli, git, harness, runtime, session}; forbidden imports: external crates; callers/tests: main.rs; verification: cargo test.

use crate::agent::AgentRuntime;
use crate::git::ProjectContext;
use crate::harness::MoruEnvironment;
use crate::runtime::LaunchPlan;
use crate::session::SessionRecord;
use std::env;

pub fn run_doctor() -> i32 {
    let env_info = MoruEnvironment::discover();
    let cwd = env::current_dir().unwrap_or_else(|_| env_info.home_dir.clone());
    let project = ProjectContext::detect(&cwd);

    println!("moru doctor (v{})", env!("CARGO_PKG_VERSION"));
    println!("  cwd: {}", project.cwd.display());
    match &project.git_root {
        Some(root) => println!("  git root: {}", root.display()),
        None => println!("  git root: (not a git repository)"),
    }
    match &env_info.moru_core_root {
        Some(core) => println!("  moru-core: OK ({})", core.display()),
        None => println!("  moru-core: MISSING (~/.moru/moru-root or ~/.moru/core)"),
    }
    match &env_info.moru_hook_bin {
        Some(hook) => println!("  moru-hook: OK ({})", hook.display()),
        None => println!("  moru-hook: MISSING (~/.moru/bin/moru-hook)"),
    }
    match LaunchPlan::find_in_path("git") {
        Some(p) => println!("  git: OK ({})", p.display()),
        None => println!("  git: MISSING"),
    }

    println!("runtimes:");
    let mut any_runtime = false;
    for rt in [
        AgentRuntime::Claude,
        AgentRuntime::Codex,
        AgentRuntime::Grok,
        AgentRuntime::Agy,
    ] {
        match LaunchPlan::find_in_path(rt.binary_name()) {
            Some(path) => {
                any_runtime = true;
                println!("  {:<8} OK ({})", rt.as_str(), path.display());
            }
            None => println!("  {:<8} not found in PATH", rt.as_str()),
        }
    }

    let sessions = SessionRecord::list(&env_info.moru_dir);
    let active = sessions.iter().filter(|s| s.is_alive()).count();
    println!(
        "sessions: {} active / {} total ({})",
        active,
        sessions.len(),
        env_info.moru_dir.join("sessions").display()
    );

    if any_runtime {
        0
    } else {
        1
    }
}
