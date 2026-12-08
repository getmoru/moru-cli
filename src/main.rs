// owner: moru CLI entrypoint; allowed imports: std, crate::{agent, bridge, cli, config, doctor, git, harness, harness_mode, harness_policy, runtime, runtimes, session, setup, update}; forbidden imports: external crates; callers/tests: moru binary; verification: cargo test && cargo build --release.

mod agent;
mod bridge;
mod cli;
mod config;
mod doctor;
mod git;
mod harness;
mod harness_mode;
mod harness_policy;
mod runtime;
mod runtimes;
mod session;
mod setup;
mod update;

use crate::agent::AgentRuntime;
use crate::cli::Command;
use crate::config::CliConfig;
use crate::git::ProjectContext;
use crate::harness::MoruEnvironment;
use crate::harness_mode::HarnessMode;
use crate::harness_policy::HarnessPolicy;
use crate::runtime::LaunchPlan;
use crate::session::SessionRecord;
use std::env;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = match Command::parse(&args) {
        Ok(Command::Help) => {
            print!("{}", Command::help_text());
            0
        }
        Ok(Command::Version) => {
            println!("moru {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Ok(Command::Doctor) => doctor::run_doctor(),
        Ok(Command::Runtimes { json }) => runtimes::run_runtimes(json),
        Ok(Command::Status { all }) => run_status(all),
        Ok(Command::Setup { runtime }) => match setup::run_setup(runtime) {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("moru: {err}");
                1
            }
        },
        Ok(Command::Update) => match update::run_update() {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("moru: {err}");
                1
            }
        },
        Ok(Command::Launch {
            runtime,
            worktree,
            harness_policy,
            dry_run,
            passthrough,
        }) => match run_launch(runtime, worktree, harness_policy, dry_run, passthrough) {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("moru: {err}");
                1
            }
        },
        Err(err) => {
            eprintln!("moru: {err}");
            2
        }
    };
    process::exit(code);
}

fn run_status(show_all: bool) -> i32 {
    let env_info = MoruEnvironment::discover();
    let records = SessionRecord::list(&env_info.moru_dir);
    let mut shown = 0usize;
    for rec in records {
        let alive = rec.is_alive();
        if !show_all && !alive {
            continue;
        }
        let state = if alive { "running" } else { "exited" };
        println!(
            "{:<8} {:<7} {:<8} pid={:<6} {}  ({})",
            state, rec.runtime, rec.harness_mode, rec.pid, rec.session_id, rec.cwd
        );
        shown += 1;
    }
    if shown == 0 {
        if show_all {
            println!("No recorded local Moru sessions.");
        } else {
            println!("No active Moru sessions. Pass `--all` to view exited sessions.");
        }
    }
    0
}

fn run_launch(
    requested_runtime: Option<AgentRuntime>,
    worktree: Option<Option<String>>,
    harness_policy: HarnessPolicy,
    dry_run: bool,
    passthrough: Vec<String>,
) -> Result<(), String> {
    let env_info = MoruEnvironment::discover();
    let runtime = match requested_runtime {
        Some(rt) => rt,
        None => {
            let cfg = CliConfig::load(&env_info.moru_dir);
            match cfg.resolve_default_runtime() {
                Some((rt, true)) => rt,
                Some((rt, false)) => {
                    eprintln!(
                        "moru: no default runtime configured; using {} (run `moru setup` to change)",
                        rt.as_str()
                    );
                    rt
                }
                None => {
                    return Err(format!(
                        "no supported runtime found in PATH (expected one of: {}). Install one and run `moru setup`.",
                        AgentRuntime::expected_names()
                    ));
                }
            }
        }
    };

    let cwd = env::current_dir().map_err(|e| format!("failed to read cwd: {e}"))?;
    let project = ProjectContext::detect(&cwd);

    let pid = process::id();
    let session_id = SessionRecord::generate_id(runtime.as_str(), pid);
    let mut worktree_path = None;
    let working_dir = if let Some(maybe_name) = worktree {
        let slug = maybe_name.unwrap_or_else(|| session_id.clone());
        if dry_run {
            let (_, simulated) = project.resolve_worktree_path(&slug)?;
            worktree_path = Some(simulated.display().to_string());
            simulated
        } else {
            let created = project.prepare_worktree(&slug)?;
            worktree_path = Some(created.display().to_string());
            created
        }
    } else {
        cwd
    };

    // When launching in a linked worktree, --project and MORU_PROJECT_ROOT must point to the
    // linked worktree itself (not the main checkout, where moru-hook start is blocked).
    let effective_project = if worktree_path.is_some() {
        working_dir.clone()
    } else {
        project
            .git_root
            .clone()
            .unwrap_or_else(|| working_dir.clone())
    };

    let (requested_mode, bridge) = env_info.resolve_harness_mode(runtime, harness_policy);
    let plan = LaunchPlan::build(
        runtime,
        &env_info,
        &effective_project,
        &working_dir,
        &session_id,
        requested_mode,
        &passthrough,
    )?;

    if dry_run {
        println!("session: {}", session_id);
        println!("runtime: {}", runtime.as_str());
        println!("project: {}", effective_project.display());
        println!("cwd: {}", plan.cwd.display());
        println!("harness: {}", plan.harness_mode.as_str());
        if plan.harness_mode == HarnessMode::Injected {
            if let Some(bridge_path) = &bridge.detected_path {
                println!(
                    "bridge_warning: global bridge also present ({}) -> instructions arrive twice; remove the bridge section to rely on moru",
                    bridge_path.display()
                );
            }
        }
        println!("program: {}", plan.program.display());
        println!("args: {:?}", plan.args);
        return Ok(());
    }

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let record = SessionRecord {
        session_id: session_id.clone(),
        runtime: runtime.as_str().to_string(),
        project_root: effective_project.display().to_string(),
        cwd: plan.cwd.display().to_string(),
        worktree: worktree_path,
        pid,
        started_at_unix: now_unix,
        harness_injected: plan.harness_mode == HarnessMode::Injected,
        harness_mode: plan.harness_mode.as_str().to_string(),
    };
    let _ = record.write(&env_info.moru_dir);

    plan.exec()
}
