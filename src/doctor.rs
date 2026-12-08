// owner: run_doctor (moru doctor diagnostic output); allowed imports: std, crate::{agent, config, git, harness, runtime, session}; forbidden imports: external crates; callers/tests: main.rs; verification: cargo test.

use crate::agent::AgentRuntime;
use crate::config::CliConfig;
use crate::git::ProjectContext;
use crate::harness::MoruEnvironment;
use crate::runtime::LaunchPlan;
use crate::session::SessionRecord;
use std::env;

pub fn run_doctor() -> i32 {
    let env_info = MoruEnvironment::discover();
    let cfg = CliConfig::load(&env_info.moru_dir);
    let cwd = env::current_dir().unwrap_or_else(|_| env_info.home_dir.clone());
    let project = ProjectContext::detect(&cwd);

    println!("moru doctor (v{})", env!("CARGO_PKG_VERSION"));
    match LaunchPlan::find_in_path("moru") {
        Some(p) => println!("  moru: OK ({})", p.display()),
        None => println!(
            "  moru: WARN (not found in PATH; add {} to PATH)",
            env_info.moru_dir.join("bin").display()
        ),
    }
    match cfg.resolve_default_runtime() {
        Some((rt, true)) => println!(
            "  default runtime: {} ({})",
            rt.as_str(),
            CliConfig::config_path(&env_info.moru_dir).display()
        ),
        Some((rt, false)) => println!(
            "  default runtime: {} (auto-detected; run `moru setup` to configure)",
            rt.as_str()
        ),
        None => println!("  default runtime: NONE (install a runtime and run `moru setup`)"),
    }
    println!("  cwd: {}", project.cwd.display());
    match &project.git_root {
        Some(root) => println!("  git root: {}", root.display()),
        None => println!("  git root: (not a git repository)"),
    }
    match &env_info.moru_core_root {
        Some(core) => println!("  moru-core: OK ({})", core.display()),
        None => println!(
            "  moru-core: MISSING (run `moru setup` to clone into {}, or set MORU_CORE_ROOT / ~/.moru/moru-root)",
            env_info.moru_dir.join("core").display()
        ),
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
    println!("  {:<8} {:<6} STATUS", "NAME", "ALIAS");
    let mut any_runtime = false;
    for rt in AgentRuntime::ALL {
        let bin_status = match LaunchPlan::find_in_path(rt.binary_name()) {
            Some(path) => {
                any_runtime = true;
                format!("OK ({})", path.display())
            }
            None => "not found in PATH".to_string(),
        };
        let bridge = env_info.detect_bridge(rt);
        let bridge_status = match &bridge.detected_path {
            Some(path) => format!(
                "global bridge also present ({}) -> instructions arrive twice; remove the bridge section to rely on moru",
                path.display()
            ),
            None => "no global bridge (moru injects harness directly)".to_string(),
        };
        let aliases = rt.aliases().join(",");
        println!(
            "  {:<8} {:<6} {} | {}",
            rt.as_str(),
            aliases,
            bin_status,
            bridge_status
        );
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
