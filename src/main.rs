// owner: moru CLI entrypoint; allowed imports: std, crate::{cli, doctor, git, harness, runtime, session}; forbidden imports: external crates; callers/tests: moru binary; verification: cargo test && cargo build --release.

mod agent;
mod cli;
mod doctor;
mod git;
mod harness;
mod runtime;
mod session;

use crate::agent::AgentRuntime;
use crate::cli::Command;
use crate::git::ProjectContext;
use crate::harness::MoruEnvironment;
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
        Ok(Command::Status { all }) => run_status(all),
        Ok(Command::Launch {
            runtime,
            worktree,
            no_harness,
            dry_run,
            passthrough,
        }) => match run_launch(runtime, worktree, no_harness, dry_run, passthrough) {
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
        let harness = if rec.harness_injected { "harness" } else { "raw" };
        println!(
            "{:<8} {:<7} {:<7} pid={:<6} {}  ({})",
            state, rec.runtime, harness, rec.pid, rec.session_id, rec.cwd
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
    runtime: AgentRuntime,
    worktree: Option<Option<String>>,
    no_harness: bool,
    dry_run: bool,
    passthrough: Vec<String>,
) -> Result<(), String> {
    let env_info = MoruEnvironment::discover();
    let cwd = env::current_dir().map_err(|e| format!("failed to read cwd: {e}"))?;
    let project = ProjectContext::detect(&cwd);
    let project_root = project.git_root.clone().unwrap_or_else(|| cwd.clone());

    let pid = process::id();
    let session_id = SessionRecord::generate_id(runtime.as_str(), pid);
    let mut worktree_path = None;
    let working_dir = if let Some(maybe_name) = worktree {
        let git_root = project
            .git_root
            .as_deref()
            .ok_or_else(|| "--worktree requires running inside a git repository".to_string())?;
        let slug = maybe_name.unwrap_or_else(|| session_id.clone());
        if dry_run {
            let simulated = git_root.join(".moru").join("worktrees").join(&slug);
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

    let inject_harness = !no_harness;
    let plan = LaunchPlan::build(
        runtime,
        &env_info,
        &project_root,
        &working_dir,
        &session_id,
        inject_harness,
        &passthrough,
    )?;

    if dry_run {
        println!("session: {}", session_id);
        println!("runtime: {}", runtime.as_str());
        println!("project: {}", project_root.display());
        println!("cwd: {}", plan.cwd.display());
        println!(
            "harness: {}",
            if inject_harness { "injected" } else { "disabled" }
        );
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
        project_root: project_root.display().to_string(),
        cwd: plan.cwd.display().to_string(),
        worktree: worktree_path,
        pid,
        started_at_unix: now_unix,
        harness_injected: inject_harness,
    };
    let _ = record.write(&env_info.moru_dir);

    plan.exec()
}
