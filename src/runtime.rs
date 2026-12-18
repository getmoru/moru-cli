// owner: LaunchPlan (runtime argv adapter and Unix exec launcher); allowed imports: std, crate::{agent, harness, harness_mode}; forbidden imports: external crates; callers/tests: main.rs, doctor.rs, runtime::tests; verification: cargo test.

use crate::agent::AgentRuntime;
use crate::harness::MoruEnvironment;
use crate::harness_mode::HarnessMode;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env_pairs: Vec<(String, String)>,
    pub harness_mode: HarnessMode,
}

impl LaunchPlan {
    pub fn find_in_path(binary: &str) -> Option<PathBuf> {
        let path_var = env::var_os("PATH")?;
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(binary);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    pub(crate) fn build(
        runtime: AgentRuntime,
        env_info: &MoruEnvironment,
        project_dir: &Path,
        working_dir: &Path,
        session_id: &str,
        harness_mode: HarnessMode,
        passthrough: &[String],
    ) -> Result<Self, String> {
        let program = Self::find_in_path(runtime.binary_name()).ok_or_else(|| {
            format!(
                "`{}` was not found in PATH. Install it first and retry.",
                runtime.binary_name()
            )
        })?;

        Ok(Self::build_with_program(
            runtime,
            program,
            env_info,
            project_dir,
            working_dir,
            session_id,
            harness_mode,
            passthrough,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_with_program(
        runtime: AgentRuntime,
        program: PathBuf,
        env_info: &MoruEnvironment,
        project_dir: &Path,
        working_dir: &Path,
        session_id: &str,
        harness_mode: HarnessMode,
        passthrough: &[String],
    ) -> Self {
        let mut args = Vec::new();
        let mut text_injected = false;

        if harness_mode == HarnessMode::Injected {
            let prompt = env_info.build_harness_prompt(project_dir);
            match runtime {
                AgentRuntime::Claude => {
                    args.push("--append-system-prompt".to_string());
                    args.push(prompt);
                    text_injected = true;
                    if let Some(core_root) = &env_info.moru_core_root {
                        args.push("--add-dir".to_string());
                        args.push(core_root.display().to_string());
                    }
                    args.extend_from_slice(passthrough);
                }
                AgentRuntime::Codex => {
                    args.push("-c".to_string());
                    args.push(format!(
                        "developer_instructions={}",
                        toml_basic_string(&prompt)
                    ));
                    text_injected = true;
                    // Codex refuses to resume with an --add-dir the saved session did not start
                    // with ("Cannot confirm --add-dir in the current workspace before resuming.");
                    // a resumed session keeps the workspace roots it was started with.
                    if let Some(core_root) = env_info
                        .moru_core_root
                        .as_ref()
                        .filter(|_| !resumes_codex_session(passthrough))
                    {
                        args.push("--add-dir".to_string());
                        args.push(core_root.display().to_string());
                    }
                    args.extend_from_slice(passthrough);
                }
                AgentRuntime::Grok => {
                    // Grok Build rejects --add-dir at session creation; keep --rules only.
                    // The prompt already references moru-core by absolute path.
                    args.push("--rules".to_string());
                    args.push(prompt);
                    text_injected = true;
                    args.extend_from_slice(passthrough);
                }
                AgentRuntime::Agy => {
                    if let Some(core_root) = &env_info.moru_core_root {
                        args.push("--add-dir".to_string());
                        args.push(core_root.display().to_string());
                    }
                    if resumes_agy_conversation(passthrough) {
                        // The resumed conversation already carries the harness from its first
                        // turn; agy takes it only as a user prompt, so sending it again would
                        // post it into the conversation and re-read the whole history.
                        args.extend_from_slice(passthrough);
                    } else {
                        let merged = merge_initial_prompt(
                            passthrough,
                            &prompt,
                            &["-i", "--prompt-interactive", "-p", "--print", "--prompt"],
                        );
                        args.extend(merged);
                    }
                    text_injected = true;
                }
                AgentRuntime::Muse => {
                    // Muse Code has no --append-system-prompt equivalent, so the
                    // harness is prepended to the initial positional prompt
                    // (AGY style). The real rule injection is the AGENTS.md
                    // routing block plus Muse hooks; this keeps the harness in
                    // context for the first turn.
                    if resumes_muse_conversation(passthrough) {
                        // The resumed session already carries the harness from
                        // its first turn; re-prepending would post it into the
                        // conversation and re-read the whole history.
                        args.extend_from_slice(passthrough);
                    } else if muse_uses_prompt_file(passthrough) {
                        // `muse exec --prompt-file <file>` cannot be injected
                        // via argv. Building a temp file with the harness
                        // prepended is out of scope for v1; fall back to Raw
                        // mode and rely on AGENTS.md + hooks.
                        args.extend_from_slice(passthrough);
                    } else {
                        let merged = merge_muse_prompt(passthrough, &prompt);
                        args.extend(merged);
                        text_injected = true;
                    }
                }
            }
        } else {
            args.extend_from_slice(passthrough);
        }

        let effective_mode = if text_injected {
            HarnessMode::Injected
        } else {
            HarnessMode::Raw
        };

        let mut env_pairs =
            build_env_pairs(env_info, project_dir, session_id, effective_mode, |k| {
                env::var(k).ok()
            });
        // Declare the runtime for moru-core's session identification: Muse
        // exposes no session-id env var of its own, so the launcher declares
        // it and moru-core pairs MORU_AI_TOOL with MORU_CLI_SESSION_ID.
        if runtime == AgentRuntime::Muse {
            env_pairs.push(("MORU_AI_TOOL".to_string(), "muse".to_string()));
        }

        Self {
            program,
            args,
            cwd: working_dir.to_path_buf(),
            env_pairs,
            harness_mode: effective_mode,
        }
    }

    pub fn exec(&self) -> Result<(), String> {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args).current_dir(&self.cwd);
        for (k, v) in &self.env_pairs {
            cmd.env(k, v);
        }

        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let err = cmd.exec();
            Err(format!("failed to exec {}: {err}", self.program.display()))
        }
        #[cfg(not(unix))]
        {
            let status = cmd
                .status()
                .map_err(|e| format!("failed to run {}: {e}", self.program.display()))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!(
                    "{} exited with status {status}",
                    self.program.display()
                ))
            }
        }
    }
}

fn build_env_pairs(
    env_info: &MoruEnvironment,
    project_dir: &Path,
    session_id: &str,
    effective_mode: HarnessMode,
    env_lookup: impl Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let mut env_pairs = vec![
        ("MORU_CLI_LAUNCHED".to_string(), "1".to_string()),
        ("MORU_CLI_SESSION_ID".to_string(), session_id.to_string()),
        (
            "MORU_HARNESS_MODE".to_string(),
            effective_mode.as_str().to_string(),
        ),
    ];
    if env_lookup("MORU_SESSION_ID")
        .filter(|v| !v.is_empty())
        .is_none()
    {
        env_pairs.push(("MORU_SESSION_ID".to_string(), session_id.to_string()));
    }
    if env_lookup("MORU_PROJECT_ROOT")
        .filter(|v| !v.is_empty())
        .is_none()
    {
        env_pairs.push((
            "MORU_PROJECT_ROOT".to_string(),
            project_dir.display().to_string(),
        ));
    }
    if let Some(core_root) = &env_info.moru_core_root {
        env_pairs.push((
            "MORU_CORE_ROOT".to_string(),
            core_root.display().to_string(),
        ));
    }
    env_pairs
}

/// Prepend `harness` to an existing user prompt flag if present; otherwise inject via `-i <harness>`.
/// Whether agy is asked to continue an existing conversation (`--conversation`/`-r` by id,
/// `--continue`/`-c` for the latest), with or without `=value`.
/// True when the first Codex subcommand (after global options and their values) is `resume`.
fn resumes_codex_session(passthrough: &[String]) -> bool {
    const TAKES_VALUE: &[&str] = &[
        "-c",
        "--config",
        "-m",
        "--model",
        "-p",
        "--profile",
        "-s",
        "--sandbox",
        "-a",
        "--ask-for-approval",
        "-C",
        "--cd",
        "-i",
        "--image",
        "--add-dir",
        "--enable",
        "--disable",
        "--remote",
        "--local-provider",
    ];
    let mut args = passthrough.iter();
    while let Some(arg) = args.next() {
        if arg == "--" {
            return false;
        }
        if !arg.starts_with('-') {
            return arg == "resume";
        }
        if TAKES_VALUE.contains(&arg.as_str()) {
            args.next();
        }
    }
    false
}

fn resumes_agy_conversation(passthrough: &[String]) -> bool {
    passthrough.iter().any(|arg| {
        let flag = arg.split_once('=').map_or(arg.as_str(), |(flag, _)| flag);
        matches!(flag, "--conversation" | "-r" | "--continue" | "-c")
    })
}

fn merge_initial_prompt(passthrough: &[String], harness: &str, flags: &[&str]) -> Vec<String> {
    let mut out = Vec::with_capacity(passthrough.len() + 2);
    let mut merged = false;
    let mut i = 0;

    while i < passthrough.len() {
        let arg = passthrough[i].as_str();
        if !merged && flags.contains(&arg) {
            if let Some(user_prompt) = passthrough.get(i + 1) {
                out.push(arg.to_string());
                out.push(format!("{harness}\n\n{user_prompt}"));
                merged = true;
                i += 2;
                continue;
            }
        }
        if !merged {
            if let Some((flag, val)) = arg.split_once('=') {
                if flags.contains(&flag) {
                    out.push(format!("{flag}={harness}\n\n{val}"));
                    merged = true;
                    i += 1;
                    continue;
                }
            }
        }
        out.push(passthrough[i].clone());
        i += 1;
    }

    if !merged {
        out.push("-i".to_string());
        out.push(harness.to_string());
    }
    out
}

/// Whether Muse is asked to resume an existing session (`muse exec
/// --session-id <uuid>`), with or without `=value`. Interactive `/resume`
/// is a slash command and never appears in argv, so it is not handled here.
fn resumes_muse_conversation(passthrough: &[String]) -> bool {
    passthrough.iter().any(|arg| {
        let flag = arg.split_once('=').map_or(arg.as_str(), |(flag, _)| flag);
        matches!(flag, "--session-id")
    })
}

fn muse_uses_prompt_file(passthrough: &[String]) -> bool {
    passthrough.iter().any(|arg| {
        let flag = arg.split_once('=').map_or(arg.as_str(), |(flag, _)| flag);
        matches!(flag, "--prompt-file")
    })
}

/// Prepend `harness` to Muse's first positional prompt. Muse takes its
/// initial prompt as a positional argument, not a flag, so value-taking
/// flags (and the value after them) are skipped while scanning. If no
/// positional prompt is present, the harness itself becomes the prompt.
/// A leading `exec` subcommand is skipped, not treated as the prompt.
///
/// NOTE: `VALUE_FLAGS` must be verified against `muse --help` and
/// `muse exec --help` on the target Muse version; a missing value-taking
/// flag makes the harness attach to the wrong argument.
fn merge_muse_prompt(passthrough: &[String], harness: &str) -> Vec<String> {
    const VALUE_FLAGS: &[&str] = &[
        "--model",
        "--reasoning-effort",
        "--sandbox-network",
        "--approval-mode",
        "--approval-judge",
        "--session-id",
        "--max-model-steps",
        "--prompt-file",
    ];

    let mut out: Vec<String> = passthrough.to_vec();
    let start = if out.first().map(|s| s.as_str()) == Some("exec") {
        1
    } else {
        0
    };

    let mut i = start;
    while i < out.len() {
        let arg = out[i].as_str();
        if arg.starts_with('-') {
            // `--flag=value` carries its value in the same argument.
            if arg.contains('=') {
                i += 1;
                continue;
            }
            // A value-taking flag consumes the next argument too.
            if VALUE_FLAGS.contains(&arg) {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        // The first positional argument is the prompt; prepend the harness.
        out[i] = format!("{harness}\n\n{}", out[i]);
        return out;
    }

    // No prompt was given: the harness itself is the first prompt.
    out.push(harness.to_string());
    out
}

fn toml_basic_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_env() -> MoruEnvironment {
        MoruEnvironment {
            home_dir: PathBuf::from("/tmp/home"),
            codex_home: None,
            moru_dir: PathBuf::from("/tmp/home/.moru"),
            moru_core_root: Some(PathBuf::from("/tmp/moru-core")),
            moru_hook_bin: Some(PathBuf::from("/tmp/home/.moru/bin/moru-hook")),
        }
    }

    #[test]
    fn encodes_toml_and_injects_text_without_grok_add_dir() {
        assert_eq!(
            toml_basic_string("line1\n\"quoted\"\\path"),
            "\"line1\\n\\\"quoted\\\"\\\\path\""
        );
        let env_info = test_env();
        let wt = Path::new("/tmp/proj/.moru/worktrees/feat-x");
        let pass = vec!["--model".to_string(), "fast".to_string()];

        for rt in AgentRuntime::ALL {
            let bin = PathBuf::from(format!("/usr/bin/{}", rt.binary_name()));
            let plan = LaunchPlan::build_with_program(
                rt,
                bin.clone(),
                &env_info,
                wt,
                wt,
                "moru-1",
                HarnessMode::Injected,
                &pass,
            );
            assert_eq!(plan.harness_mode, HarnessMode::Injected);
            assert!(plan
                .args
                .iter()
                .any(|a| a.contains("[Moru Zero-Footprint Runtime Harness]")));
            assert!(plan
                .args
                .iter()
                .any(|a| a.contains(&format!("--project {}", wt.display()))));
            if rt == AgentRuntime::Grok {
                assert!(!plan.args.iter().any(|a| a == "--add-dir"));
            }
            let raw = LaunchPlan::build_with_program(
                rt,
                bin,
                &env_info,
                wt,
                wt,
                "moru-2",
                HarnessMode::Raw,
                &pass,
            );
            assert_eq!(raw.harness_mode, HarnessMode::Raw);
            assert_eq!(raw.args, pass);
        }
    }

    #[test]
    fn codex_resume_keeps_the_saved_workspace_roots() {
        let env_info = test_env();
        let wt = Path::new("/tmp/proj");
        let plan = |pass: &[&str]| {
            let pass: Vec<String> = pass.iter().map(|a| a.to_string()).collect();
            LaunchPlan::build_with_program(
                AgentRuntime::Codex,
                PathBuf::from("/usr/bin/codex"),
                &env_info,
                wt,
                wt,
                "moru-r",
                HarnessMode::Injected,
                &pass,
            )
            .args
        };
        let has_add_dir = |args: Vec<String>| args.iter().any(|a| a == "--add-dir");
        for resume in [
            &["resume"][..],
            &[
                "--no-daemon",
                "--no-alt-screen",
                "resume",
                "01a24ef7-7e2e-70e0-851b-2a54cd57350f",
            ],
            &["-c", "model=\"x\"", "--model", "fast", "resume", "--last"],
        ] {
            let args = plan(resume);
            assert!(!has_add_dir(args.clone()), "{resume:?}");
            assert!(args
                .iter()
                .any(|a| a.starts_with("developer_instructions=")));
        }
        for fresh in [
            &[][..],
            &["--no-daemon", "--no-alt-screen"],
            &["exec", "resume"],
            &["--model", "resume"],
        ] {
            assert!(has_add_dir(plan(fresh)), "{fresh:?}");
        }
    }

    #[test]
    fn prepends_harness_to_existing_agy_prompt_flags() {
        let env_info = test_env();
        let wt = Path::new("/tmp/proj");
        let rt = AgentRuntime::Agy;
        let bin = PathBuf::from(format!("/usr/bin/{}", rt.binary_name()));
        let pass = vec!["-p".to_string(), "hello world".to_string()];
        let plan = LaunchPlan::build_with_program(
            rt,
            bin,
            &env_info,
            wt,
            wt,
            "moru-3",
            HarnessMode::Injected,
            &pass,
        );
        assert!(!plan.args.iter().any(|a| a == "-i"));
        let idx = plan.args.iter().position(|a| a == "-p").unwrap();
        assert!(plan.args[idx + 1].contains("[Moru Zero-Footprint Runtime Harness]"));
        assert!(plan.args[idx + 1].ends_with("\n\nhello world"));
    }

    #[test]
    fn agy_resume_keeps_the_harness_out_of_the_conversation() {
        let env_info = test_env();
        let wt = Path::new("/tmp/proj");
        let bin = PathBuf::from("/usr/bin/agy");
        let resumes: [&[&str]; 5] = [
            &["--conversation=8a91231c"],
            &["--conversation", "8a91231c"],
            &["-r", "8a91231c"],
            &["--continue"],
            &["-c", "-i", "next step"],
        ];
        for pass in resumes {
            let pass: Vec<String> = pass.iter().map(|s| s.to_string()).collect();
            let plan = LaunchPlan::build_with_program(
                AgentRuntime::Agy,
                bin.clone(),
                &env_info,
                wt,
                wt,
                "moru-r",
                HarnessMode::Injected,
                &pass,
            );
            assert!(
                !plan
                    .args
                    .iter()
                    .any(|a| a.contains("[Moru Zero-Footprint Runtime Harness]")),
                "{pass:?}"
            );
            assert!(plan.args.ends_with(&pass), "{pass:?}");
        }

        let fresh = LaunchPlan::build_with_program(
            AgentRuntime::Agy,
            bin,
            &env_info,
            wt,
            wt,
            "moru-f",
            HarnessMode::Injected,
            &["--dangerously-skip-permissions".to_string()],
        );
        let idx = fresh.args.iter().position(|a| a == "-i").unwrap();
        assert!(fresh.args[idx + 1].contains("[Moru Zero-Footprint Runtime Harness]"));
    }

    #[test]
    fn prepends_harness_to_muse_positional_prompt() {
        let env_info = test_env();
        let wt = Path::new("/tmp/proj");
        let bin = PathBuf::from("/usr/bin/muse");
        let pass = vec![
            "--model".to_string(),
            "fast".to_string(),
            "hello world".to_string(),
        ];
        let plan = LaunchPlan::build_with_program(
            AgentRuntime::Muse,
            bin,
            &env_info,
            wt,
            wt,
            "moru-muse-1",
            HarnessMode::Injected,
            &pass,
        );
        assert_eq!(plan.harness_mode, HarnessMode::Injected);
        let prompt = plan
            .args
            .iter()
            .find(|a| a.ends_with("hello world"))
            .unwrap();
        assert!(prompt.contains("[Moru Zero-Footprint Runtime Harness]"));
        assert!(prompt.starts_with("[Moru Zero-Footprint Runtime Harness]"));
        // The runtime declaration is available to hooks in the session.
        assert!(plan
            .env_pairs
            .iter()
            .any(|(k, v)| k == "MORU_AI_TOOL" && v == "muse"));
    }

    #[test]
    fn muse_resume_with_session_id_skips_harness() {
        let env_info = test_env();
        let wt = Path::new("/tmp/proj");
        let bin = PathBuf::from("/usr/bin/muse");
        let pass = vec![
            "exec".to_string(),
            "--session-id".to_string(),
            "00000000-0000-0000-0000-000000000000".to_string(),
            "continue".to_string(),
        ];
        let plan = LaunchPlan::build_with_program(
            AgentRuntime::Muse,
            bin,
            &env_info,
            wt,
            wt,
            "moru-muse-2",
            HarnessMode::Injected,
            &pass,
        );
        assert_eq!(plan.harness_mode, HarnessMode::Raw);
        assert!(!plan
            .args
            .iter()
            .any(|a| a.contains("[Moru Zero-Footprint Runtime Harness]")));
        assert_eq!(plan.args, pass);
    }

    #[test]
    fn muse_prompt_file_skips_argv_injection() {
        let env_info = test_env();
        let wt = Path::new("/tmp/proj");
        let bin = PathBuf::from("/usr/bin/muse");
        let pass = vec![
            "exec".to_string(),
            "--prompt-file".to_string(),
            "task.md".to_string(),
        ];
        let plan = LaunchPlan::build_with_program(
            AgentRuntime::Muse,
            bin,
            &env_info,
            wt,
            wt,
            "moru-muse-3",
            HarnessMode::Injected,
            &pass,
        );
        // v1 falls back to Raw mode; AGENTS.md + hooks carry the harness.
        assert_eq!(plan.harness_mode, HarnessMode::Raw);
        assert_eq!(plan.args, pass);
    }

    #[test]
    fn sets_session_and_project_root_when_absent_and_always_sets_cli_session_id() {
        let env_info = test_env();
        let project = Path::new("/tmp/proj");
        let pairs = build_env_pairs(
            &env_info,
            project,
            "moru-cli-123",
            HarnessMode::Injected,
            |_| None,
        );
        let find = |key: &str| {
            pairs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(find("MORU_CLI_LAUNCHED"), Some("1"));
        assert_eq!(find("MORU_CLI_SESSION_ID"), Some("moru-cli-123"));
        assert_eq!(find("MORU_SESSION_ID"), Some("moru-cli-123"));
        assert_eq!(find("MORU_PROJECT_ROOT"), Some("/tmp/proj"));
        assert_eq!(find("MORU_HARNESS_MODE"), Some("injected"));
        assert_eq!(find("MORU_CORE_ROOT"), Some("/tmp/moru-core"));
    }

    #[test]
    fn preserves_existing_host_session_id_and_project_root() {
        let env_info = test_env();
        let project = Path::new("/tmp/proj");
        let pairs = build_env_pairs(
            &env_info,
            project,
            "moru-cli-456",
            HarnessMode::Injected,
            |key| match key {
                "MORU_SESSION_ID" => Some("app-session-99".to_string()),
                "MORU_PROJECT_ROOT" => Some("/host/project/root".to_string()),
                _ => None,
            },
        );
        let find = |key: &str| {
            pairs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(find("MORU_CLI_SESSION_ID"), Some("moru-cli-456"));
        assert_eq!(find("MORU_SESSION_ID"), None);
        assert_eq!(find("MORU_PROJECT_ROOT"), None);
    }

    #[test]
    fn fills_empty_host_env_values_while_keeping_non_empty_ones() {
        let env_info = test_env();
        let project = Path::new("/tmp/proj");
        let pairs = build_env_pairs(
            &env_info,
            project,
            "moru-cli-789",
            HarnessMode::Raw,
            |key| match key {
                "MORU_SESSION_ID" => Some("".to_string()),
                "MORU_PROJECT_ROOT" => Some("/host/root".to_string()),
                _ => None,
            },
        );
        let find = |key: &str| {
            pairs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(find("MORU_CLI_SESSION_ID"), Some("moru-cli-789"));
        assert_eq!(find("MORU_SESSION_ID"), Some("moru-cli-789"));
        assert_eq!(find("MORU_PROJECT_ROOT"), None);
    }
}
