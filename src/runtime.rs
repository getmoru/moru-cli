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
        if harness_mode == HarnessMode::Injected {
            let prompt = env_info.build_harness_prompt(project_dir);
            match runtime {
                AgentRuntime::Claude => {
                    args.push("--append-system-prompt".to_string());
                    args.push(prompt);
                    if let Some(core_root) = &env_info.moru_core_root {
                        args.push("--add-dir".to_string());
                        args.push(core_root.display().to_string());
                    }
                }
                AgentRuntime::Codex => {
                    args.push("-c".to_string());
                    args.push(format!(
                        "developer_instructions={}",
                        toml_basic_string(&prompt)
                    ));
                    if let Some(core_root) = &env_info.moru_core_root {
                        args.push("--add-dir".to_string());
                        args.push(core_root.display().to_string());
                    }
                }
                AgentRuntime::Grok => {
                    args.push("--rules".to_string());
                    args.push(prompt);
                    if let Some(core_root) = &env_info.moru_core_root {
                        args.push("--add-dir".to_string());
                        args.push(core_root.display().to_string());
                    }
                }
                AgentRuntime::Agy => {
                    // AGY has no instruction-injection flag (relies on ~/.gemini/GEMINI.md);
                    // when injecting is needed, attach Moru Core workspace access via --add-dir.
                    if let Some(core_root) = &env_info.moru_core_root {
                        args.push("--add-dir".to_string());
                        args.push(core_root.display().to_string());
                    }
                }
                AgentRuntime::Gemini => {
                    // Gemini CLI has no instruction-injection flag (relies on ~/.gemini/GEMINI.md);
                    // when injecting is needed, include Moru Core workspace access via --include-directories.
                    if let Some(core_root) = &env_info.moru_core_root {
                        args.push("--include-directories".to_string());
                        args.push(core_root.display().to_string());
                    }
                }
            }
        }
        args.extend_from_slice(passthrough);

        let mut env_pairs = vec![
            ("MORU_CLI_LAUNCHED".to_string(), "1".to_string()),
            ("MORU_SESSION_ID".to_string(), session_id.to_string()),
            (
                "MORU_PROJECT_ROOT".to_string(),
                project_dir.display().to_string(),
            ),
            (
                "MORU_HARNESS_MODE".to_string(),
                harness_mode.as_str().to_string(),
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

    #[test]
    fn encodes_toml_string_safely_for_codex_developer_instructions() {
        let encoded = toml_basic_string("line1\n\"quoted\"\\path");
        assert_eq!(encoded, "\"line1\\n\\\"quoted\\\"\\\\path\"");
    }

    #[test]
    fn builds_runtime_flags_only_when_injected_and_propagates_worktree_project() {
        let env_info = MoruEnvironment {
            home_dir: PathBuf::from("/tmp/home"),
            codex_home: None,
            moru_dir: PathBuf::from("/tmp/home/.moru"),
            moru_core_root: Some(PathBuf::from("/tmp/moru-core")),
            moru_hook_bin: Some(PathBuf::from("/tmp/home/.moru/bin/moru-hook")),
        };
        let worktree = Path::new("/tmp/proj/.moru/worktrees/feat-x");
        let passthrough = vec!["--model".to_string(), "fast".to_string()];

        for (rt, expected_flag) in [
            (AgentRuntime::Claude, "--append-system-prompt"),
            (AgentRuntime::Codex, "-c"),
            (AgentRuntime::Grok, "--rules"),
            (AgentRuntime::Agy, "--add-dir"),
            (AgentRuntime::Gemini, "--include-directories"),
        ] {
            let bin = PathBuf::from(format!("/usr/bin/{}", rt.binary_name()));
            let injected = LaunchPlan::build_with_program(
                rt,
                bin.clone(),
                &env_info,
                worktree,
                worktree,
                "moru-test-1",
                HarnessMode::Injected,
                &passthrough,
            );
            assert_eq!(injected.args[0], expected_flag);
            assert_eq!(
                injected.args[injected.args.len() - 2..],
                ["--model", "fast"]
            );
            assert!(injected.env_pairs.contains(&(
                "MORU_PROJECT_ROOT".to_string(),
                worktree.display().to_string()
            )));
            if matches!(
                rt,
                AgentRuntime::Claude | AgentRuntime::Codex | AgentRuntime::Grok
            ) {
                assert!(injected.args[1].contains(&format!("--project {}", worktree.display())));
            }

            for mode in [HarnessMode::Bridge, HarnessMode::Raw] {
                let clean = LaunchPlan::build_with_program(
                    rt,
                    bin.clone(),
                    &env_info,
                    worktree,
                    worktree,
                    "moru-test-2",
                    mode,
                    &passthrough,
                );
                assert_eq!(clean.args, passthrough);
            }
        }
    }
}
