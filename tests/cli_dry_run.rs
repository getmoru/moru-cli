// owner: CLI end-to-end dry-run/doctor/status integration tests; allowed imports: std; forbidden imports: external crates; callers/tests: cargo test; verification: cargo test.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn moru_bin() -> &'static str {
    env!("CARGO_BIN_EXE_moru")
}

fn unique_tmp(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    env::temp_dir().join(format!(
        "moru-cli-it-{label}-{}-{stamp}",
        std::process::id()
    ))
}

fn setup_fake_bin_dir(root: &Path) -> PathBuf {
    let bin_dir = root.join("fake-bin");
    fs::create_dir_all(&bin_dir).unwrap();
    for name in ["claude", "codex", "gemini", "agy", "grok"] {
        let p = bin_dir.join(name);
        fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    bin_dir
}

fn setup_moru_home(home: &Path) -> PathBuf {
    let core_dir = home.join("fake-moru-core");
    let hook_bin = home.join(".moru").join("bin").join("moru-hook");
    fs::create_dir_all(&core_dir).unwrap();
    fs::create_dir_all(hook_bin.parent().unwrap()).unwrap();
    fs::write(
        home.join(".moru").join("moru-root"),
        format!("{}\n", core_dir.display()),
    )
    .unwrap();
    fs::write(&hook_bin, "#!/bin/sh\nexit 0\n").unwrap();
    core_dir
}

#[test]
fn dry_run_respects_bridge_presence_and_flags() {
    let tmp = unique_tmp("bridge-dry-run");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp);
    let _core = setup_moru_home(&home);
    let path_env = format!("{}:/usr/bin:/bin", bin_dir.display());

    // 1. Bridge absent -> injected
    for (rt, expected_arg) in [
        ("claude", "--append-system-prompt"),
        ("codex", "developer_instructions="),
        ("agy", "--add-dir"),
        ("gemini", "--include-directories"),
        ("grok", "--rules"),
    ] {
        let out = Command::new(moru_bin())
            .args([rt, "--dry-run"])
            .env("HOME", &home)
            .env_remove("CODEX_HOME")
            .env_remove("MORU_CORE_ROOT")
            .env("PATH", &path_env)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{rt} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains("harness: injected"),
            "{rt} expected injected, got:\n{stdout}"
        );
        assert!(
            stdout.contains(expected_arg),
            "{rt} expected {expected_arg}, got:\n{stdout}"
        );
    }

    // 2. Write global bridges -> bridge mode with empty args
    for rel in [
        ".claude/CLAUDE.md",
        ".codex/AGENTS.md",
        ".gemini/GEMINI.md",
        ".grok/rules/moru-core.md",
    ] {
        let p = home.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "## Moru Core Runtime Bridge\n").unwrap();
    }

    for rt in ["claude", "codex", "agy", "gemini", "grok"] {
        let out = Command::new(moru_bin())
            .args([rt, "--dry-run"])
            .env("HOME", &home)
            .env_remove("CODEX_HOME")
            .env_remove("MORU_CORE_ROOT")
            .env("PATH", &path_env)
            .output()
            .unwrap();
        assert!(out.status.success());
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains("harness: bridge"),
            "{rt} expected bridge, got:\n{stdout}"
        );
        assert!(
            stdout.contains("args: []"),
            "{rt} expected empty args, got:\n{stdout}"
        );
    }

    // 3. --harness forces injection even when bridge is present
    let forced = Command::new(moru_bin())
        .args(["claude", "--harness", "--dry-run"])
        .env("HOME", &home)
        .env_remove("MORU_CORE_ROOT")
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(forced.status.success());
    let forced_out = String::from_utf8_lossy(&forced.stdout);
    assert!(forced_out.contains("harness: injected"));
    assert!(forced_out.contains("--append-system-prompt"));

    // 4. --no-harness disables injection
    let raw = Command::new(moru_bin())
        .args(["claude", "--no-harness", "--dry-run"])
        .env("HOME", &home)
        .env_remove("MORU_CORE_ROOT")
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(raw.status.success());
    let raw_out = String::from_utf8_lossy(&raw.stdout);
    assert!(raw_out.contains("harness: raw"));
    assert!(raw_out.contains("args: []"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn dry_run_worktree_sanitizes_slug_and_sets_project_to_worktree() {
    let tmp = unique_tmp("wt-dry-run");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp);
    let _core = setup_moru_home(&home);
    let path_env = format!("{}:/usr/bin:/bin", bin_dir.display());

    let out = Command::new(moru_bin())
        .args(["claude", "--worktree", "../../etc", "--dry-run"])
        .env("HOME", &home)
        .env_remove("MORU_CORE_ROOT")
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains(".."), "must not contain '..':\n{stdout}");
    assert!(
        stdout.contains(".moru/worktrees/etc"),
        "expected sanitized worktree path:\n{stdout}"
    );
    let project_line = stdout
        .lines()
        .find(|l| l.starts_with("project: "))
        .expect("project line");
    let cwd_line = stdout
        .lines()
        .find(|l| l.starts_with("cwd: "))
        .expect("cwd line");
    assert_eq!(
        project_line.trim_start_matches("project: "),
        cwd_line.trim_start_matches("cwd: "),
        "project must equal linked worktree cwd"
    );
    assert!(stdout.contains("--project "));
    assert!(stdout.contains(".moru/worktrees/etc --rules"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn status_and_doctor_silence_dead_pid_and_report_bridges_and_path_warning() {
    let tmp = unique_tmp("status-doctor");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp);
    let _core = setup_moru_home(&home);
    let sessions_dir = home.join(".moru").join("sessions");
    fs::create_dir_all(&sessions_dir).unwrap();
    fs::write(
        sessions_dir.join("moru-claude-1-999999.json"),
        "{\n  \"schema\": 1,\n  \"sessionId\": \"moru-claude-1-999999\",\n  \"runtime\": \"claude\",\n  \"projectRoot\": \"/tmp/p\",\n  \"cwd\": \"/tmp/p\",\n  \"worktree\": null,\n  \"pid\": 999999,\n  \"startedAtUnix\": 1700000000,\n  \"harnessInjected\": false,\n  \"harnessMode\": \"bridge\"\n}\n",
    )
    .unwrap();
    let path_env = format!("{}:/usr/bin:/bin", bin_dir.display());

    let status_out = Command::new(moru_bin())
        .args(["status", "--all"])
        .env("HOME", &home)
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(status_out.status.success());
    assert!(
        status_out.stderr.is_empty(),
        "status stderr must be empty, got: {}",
        String::from_utf8_lossy(&status_out.stderr)
    );
    let status_stdout = String::from_utf8_lossy(&status_out.stdout);
    assert!(status_stdout.contains("exited"));
    assert!(status_stdout.contains("bridge"));

    let doctor_out = Command::new(moru_bin())
        .args(["doctor"])
        .env("HOME", &home)
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(doctor_out.status.success());
    assert!(
        doctor_out.stderr.is_empty(),
        "doctor stderr must be empty, got: {}",
        String::from_utf8_lossy(&doctor_out.stderr)
    );
    let doctor_stdout = String::from_utf8_lossy(&doctor_out.stdout);
    assert!(doctor_stdout.contains("moru: WARN (not found in PATH"));
    for rt in ["claude", "codex", "gemini", "agy", "grok"] {
        assert!(
            doctor_stdout.contains(&format!("  {rt}")),
            "doctor missing {rt}:\n{doctor_stdout}"
        );
    }

    let _ = fs::remove_dir_all(&tmp);
}
