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
                    if let Some(core_root) = &env_info.moru_core_root {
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
                    let merged = merge_initial_prompt(
                        passthrough,
                        &prompt,
                        &["-i", "--prompt-interactive", "-p", "--print", "--prompt"],
                    );
                    args.extend(merged);
                    text_injected = true;
                }
                AgentRuntime::Gemini => {
                    if let Some(core_root) = &env_info.moru_core_root {
                        args.push("--include-directories".to_string());
                        args.push(core_root.display().to_string());
                    }
                    let merged = merge_initial_prompt(
                        passthrough,
                        &prompt,
                        &["-i", "--prompt-interactive", "-p", "--prompt"],
                    );
                    args.extend(merged);
                    text_injected = true;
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

        let mut env_pairs = vec![
            ("MORU_CLI_LAUNCHED".to_string(), "1".to_string()),
            ("MORU_SESSION_ID".to_string(), session_id.to_string()),
            (
                "MORU_PROJECT_ROOT".to_string(),
                project_dir.display().to_string(),
            ),
            (
                "MORU_HARNESS_MODE".to_string(),
                effective_mode.as_str().to_string(),
            ),
        ];
        if let Some(core_root) = &env_info.moru_core_root {
            env_pairs.push((
                "MORU_CORE_ROOT".to_string(),
                core_root.display().to_string(),
            ));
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

/// Prepend `harness` to an existing user prompt flag if present; otherwise inject via `-i <harness>`.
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
    fn prepends_harness_to_existing_agy_and_gemini_prompt_flags() {
        let env_info = test_env();
        let wt = Path::new("/tmp/proj");
        for rt in [AgentRuntime::Agy, AgentRuntime::Gemini] {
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
    }
}
