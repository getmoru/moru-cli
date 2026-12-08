// owner: Command (CLI argument parser); allowed imports: std, crate::{agent, harness_policy}; forbidden imports: external crates; callers/tests: main.rs, cli::tests; verification: cargo test.

use crate::agent::AgentRuntime;
use crate::harness_policy::HarnessPolicy;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Launch {
        runtime: AgentRuntime,
        worktree: Option<Option<String>>,
        harness_policy: HarnessPolicy,
        dry_run: bool,
        passthrough: Vec<String>,
    },
    Status {
        all: bool,
    },
    Doctor,
    Help,
    Version,
}

impl Command {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let Some(first) = args.first().map(String::as_str) else {
            return Ok(Self::Help);
        };

        match first {
            "-h" | "--help" | "help" => Ok(Self::Help),
            "-V" | "--version" | "version" => Ok(Self::Version),
            "doctor" => Ok(Self::Doctor),
            "status" => {
                let all = args[1..].iter().any(|a| a == "--all" || a == "-a");
                Ok(Self::Status { all })
            }
            "run" => {
                let Some(agent) = args.get(1).map(String::as_str) else {
                    return Err(
                        "missing agent after `run` (expected: claude, codex, gemini, agy, grok)"
                            .to_string(),
                    );
                };
                let runtime = AgentRuntime::parse(agent).ok_or_else(|| {
                    format!(
                        "unsupported agent `{agent}` (expected: claude, codex, gemini, agy, grok)"
                    )
                })?;
                parse_launch(runtime, &args[2..])
            }
            other => {
                if let Some(runtime) = AgentRuntime::parse(other) {
                    parse_launch(runtime, &args[1..])
                } else {
                    Err(format!(
                        "unknown command `{other}` (run `moru --help` for usage)"
                    ))
                }
            }
        }
    }

    pub fn help_text() -> &'static str {
        "moru — Zero-footprint Rust launcher for Claude Code, Codex CLI, Gemini CLI, AGY, and Grok\n\n\
USAGE:\n\
  moru <claude|codex|gemini|agy|grok> [MORU_FLAGS] [--] [AGENT_ARGS...]\n\
  moru run <claude|codex|gemini|agy|grok> [MORU_FLAGS] [--] [AGENT_ARGS...]\n\
  moru status [--all]          List active (or all recent) local Moru sessions\n\
  moru doctor                  Check PATH, runtimes, global bridges, moru-core, and git\n\
  moru --version | --help\n\n\
MORU FLAGS:\n\
  -w, --worktree [NAME]        Create or reuse a linked git worktree under .moru/worktrees/\n\
      --harness                Force Moru Core runtime injection even when a global bridge exists\n\
      --no-harness             Launch the agent raw without Moru Core runtime injection\n\
      --dry-run                Print resolved command, harness mode, and paths without executing\n\
  --                           Pass all remaining flags directly to the underlying CLI\n"
    }
}

fn parse_launch(runtime: AgentRuntime, rest: &[String]) -> Result<Command, String> {
    let mut worktree: Option<Option<String>> = None;
    let mut force_harness = false;
    let mut no_harness = false;
    let mut dry_run = false;
    let mut passthrough = Vec::new();

    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        if arg == "--" {
            passthrough.extend_from_slice(&rest[i + 1..]);
            break;
        }
        if arg == "--harness" {
            force_harness = true;
            i += 1;
            continue;
        }
        if arg == "--no-harness" {
            no_harness = true;
            i += 1;
            continue;
        }
        if arg == "--dry-run" {
            dry_run = true;
            i += 1;
            continue;
        }
        if arg == "--worktree" || arg == "-w" {
            if let Some(next) = rest.get(i + 1) {
                if !next.starts_with('-') {
                    worktree = Some(Some(next.clone()));
                    i += 2;
                    continue;
                }
            }
            worktree = Some(None);
            i += 1;
            continue;
        }
        if let Some(name) = arg.strip_prefix("--worktree=") {
            if name.trim().is_empty() {
                return Err("--worktree= requires a non-empty name".to_string());
            }
            worktree = Some(Some(name.to_string()));
            i += 1;
            continue;
        }
        passthrough.push(rest[i].clone());
        i += 1;
    }

    if force_harness && no_harness {
        return Err("--harness and --no-harness cannot be used together".to_string());
    }
    let harness_policy = if force_harness {
        HarnessPolicy::Force
    } else if no_harness {
        HarnessPolicy::Disable
    } else {
        HarnessPolicy::Auto
    };

    Ok(Command::Launch {
        runtime,
        worktree,
        harness_policy,
        dry_run,
        passthrough,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn parses_direct_and_run_subcommands() {
        let cmd =
            Command::parse(&s(&["claude", "--worktree", "feat-x", "--model", "opus"])).unwrap();
        assert_eq!(
            cmd,
            Command::Launch {
                runtime: AgentRuntime::Claude,
                worktree: Some(Some("feat-x".to_string())),
                harness_policy: HarnessPolicy::Auto,
                dry_run: false,
                passthrough: s(&["--model", "opus"]),
            }
        );

        let via_run =
            Command::parse(&s(&["run", "codex", "--no-harness", "--", "--worktree"])).unwrap();
        assert_eq!(
            via_run,
            Command::Launch {
                runtime: AgentRuntime::Codex,
                worktree: None,
                harness_policy: HarnessPolicy::Disable,
                dry_run: false,
                passthrough: s(&["--worktree"]),
            }
        );

        let forced = Command::parse(&s(&["gemini", "--harness", "--dry-run"])).unwrap();
        assert_eq!(
            forced,
            Command::Launch {
                runtime: AgentRuntime::Gemini,
                worktree: None,
                harness_policy: HarnessPolicy::Force,
                dry_run: true,
                passthrough: vec![],
            }
        );
    }

    #[test]
    fn parses_worktree_without_name_and_status_all() {
        let cmd = Command::parse(&s(&["grok", "-w", "--dry-run"])).unwrap();
        assert_eq!(
            cmd,
            Command::Launch {
                runtime: AgentRuntime::Grok,
                worktree: Some(None),
                harness_policy: HarnessPolicy::Auto,
                dry_run: true,
                passthrough: vec![],
            }
        );

        assert_eq!(
            Command::parse(&s(&["status", "--all"])).unwrap(),
            Command::Status { all: true }
        );
        assert_eq!(Command::parse(&s(&["doctor"])).unwrap(), Command::Doctor);
    }

    #[test]
    fn parses_agy_and_rejects_unknown_or_conflicting_flags() {
        assert!(Command::parse(&s(&["unknown"])).is_err());
        assert!(Command::parse(&s(&["run", "unknown"])).is_err());
        assert!(Command::parse(&s(&["claude", "--harness", "--no-harness"])).is_err());
        assert_eq!(
            Command::parse(&s(&["agy", "--dry-run"])).unwrap(),
            Command::Launch {
                runtime: AgentRuntime::Agy,
                worktree: None,
                harness_policy: HarnessPolicy::Auto,
                dry_run: true,
                passthrough: vec![],
            }
        );
    }
}
