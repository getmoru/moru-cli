// owner: CLI end-to-end dry-run/doctor/status/setup/runtimes integration tests; allowed imports: std; forbidden imports: external crates; callers/tests: cargo test; verification: cargo test.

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

fn setup_fake_bin_dir(root: &Path, names: &[&str]) -> PathBuf {
    let bin_dir = root.join("fake-bin");
    fs::create_dir_all(&bin_dir).unwrap();
    for name in names {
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
fn dry_run_always_injects_with_and_without_bridge_and_warns_on_duplicate() {
    let tmp = unique_tmp("always-inject");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp, &["claude", "codex", "agy", "grok"]);
    let _core = setup_moru_home(&home);
    let path_env = format!("{}:/usr/bin:/bin", bin_dir.display());

    // 1. Without global bridge -> injected with harness text, no bridge warning
    for rt in ["claude", "codex", "agy", "grok"] {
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
        assert!(stdout.contains("harness: injected"), "{rt}:\n{stdout}");
        if rt == "agy" {
            assert!(
                !stdout.contains("\"-i\""),
                "interactive agy must not inject -i:\n{stdout}"
            );
        } else {
            assert!(
                stdout.contains("[Moru Zero-Footprint Runtime Harness]"),
                "{rt} missing harness text:\n{stdout}"
            );
        }
        assert!(!stdout.contains("bridge_warning:"));
        if rt == "grok" {
            assert!(
                !stdout.contains("--add-dir"),
                "grok must not pass --add-dir"
            );
        }
    }

    // 2. With global bridges -> STILL injected by default AND prints duplicate warning
    // Note: ~/.gemini/GEMINI.md is agy's global bridge file.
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

    for rt in ["claude", "codex", "agy", "grok"] {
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
        assert!(stdout.contains("harness: injected"), "{rt}:\n{stdout}");
        if rt == "agy" {
            assert!(
                !stdout.contains("\"-i\""),
                "interactive agy must not inject -i when bridge exists:\n{stdout}"
            );
        } else {
            assert!(
                stdout.contains("[Moru Zero-Footprint Runtime Harness]"),
                "{rt} must still inject when bridge exists:\n{stdout}"
            );
        }
        assert!(
            stdout.contains("instructions arrive twice"),
            "{rt} expected duplicate bridge warning:\n{stdout}"
        );
    }

    // 3. --no-harness launches raw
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

    // 4. agy with user `-p` prepends harness rather than dropping user prompt
    let out = Command::new(moru_bin())
        .args(["agy", "--dry-run", "--", "-p", "explain this"])
        .env("HOME", &home)
        .env_remove("MORU_CORE_ROOT")
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("harness: injected"));
    assert!(stdout.contains("[Moru Zero-Footprint Runtime Harness]"));
    assert!(stdout.contains("explain this"));
    assert!(!stdout.contains("\"-i\""));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn aliases_launch_canonical_runtimes_and_gemini_is_rejected() {
    let tmp = unique_tmp("aliases");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp, &["claude", "codex", "agy", "grok", "gemini"]);
    let _core = setup_moru_home(&home);
    let path_env = format!("{}:/usr/bin:/bin", bin_dir.display());

    for (alias, canonical) in [
        ("cc", "claude"),
        ("cx", "codex"),
        ("ag", "agy"),
        ("gk", "grok"),
    ] {
        let direct = Command::new(moru_bin())
            .args([alias, "--dry-run"])
            .env("HOME", &home)
            .env_remove("MORU_CORE_ROOT")
            .env("PATH", &path_env)
            .output()
            .unwrap();
        assert!(direct.status.success(), "{alias} direct failed");
        assert!(
            String::from_utf8_lossy(&direct.stdout).contains(&format!("runtime: {canonical}")),
            "{alias} did not resolve to {canonical}"
        );

        let via_run = Command::new(moru_bin())
            .args(["run", alias, "--dry-run"])
            .env("HOME", &home)
            .env_remove("MORU_CORE_ROOT")
            .env("PATH", &path_env)
            .output()
            .unwrap();
        assert!(via_run.status.success(), "run {alias} failed");
        assert!(
            String::from_utf8_lossy(&via_run.stdout).contains(&format!("runtime: {canonical}")),
            "run {alias} did not resolve to {canonical}"
        );
    }

    for args in [
        vec!["gemini", "--dry-run"],
        vec!["run", "gemini", "--dry-run"],
        vec!["setup", "--runtime", "gemini"],
    ] {
        let rejected = Command::new(moru_bin())
            .args(&args)
            .env("HOME", &home)
            .env_remove("MORU_CORE_ROOT")
            .env("PATH", &path_env)
            .output()
            .unwrap();
        assert_eq!(
            rejected.status.code(),
            Some(2),
            "expected exit 2 for {args:?}"
        );
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn runtimes_json_matches_schema_1_and_reports_installed_or_null() {
    let tmp = unique_tmp("runtimes-json");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp, &["claude", "agy"]);
    let _core = setup_moru_home(&home);
    // Restrict PATH to fake-bin only so codex and grok are deterministically absent
    let path_env = bin_dir.display().to_string();

    let out = Command::new(moru_bin())
        .args(["runtimes", "--json"])
        .env("HOME", &home)
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(out.stderr.is_empty());

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"schema\": 1"), "{stdout}");
    assert!(stdout.contains("\"runtimes\": ["), "{stdout}");
    assert!(stdout.contains("\"id\": \"claude\""), "{stdout}");
    assert!(stdout.contains("\"aliases\": [\"cc\"]"), "{stdout}");
    assert!(
        stdout.contains("\"displayName\": \"Claude Code\""),
        "{stdout}"
    );
    assert!(stdout.contains("\"id\": \"codex\""), "{stdout}");
    assert!(stdout.contains("\"aliases\": [\"cx\"]"), "{stdout}");
    assert!(stdout.contains("\"id\": \"agy\""), "{stdout}");
    assert!(stdout.contains("\"aliases\": [\"ag\"]"), "{stdout}");
    assert!(
        stdout.contains("\"displayName\": \"Antigravity (Google)\""),
        "{stdout}"
    );
    assert!(stdout.contains("\"id\": \"grok\""), "{stdout}");
    assert!(stdout.contains("\"aliases\": [\"gk\"]"), "{stdout}");
    assert!(stdout.contains("\"binary\": \"claude\""), "{stdout}");
    assert!(stdout.contains("\"injection\": \"--rules\""), "{stdout}");
    assert!(
        stdout.contains(&format!(
            "\"installed\": \"{}\"",
            bin_dir.join("claude").display()
        )),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!(
            "\"installed\": \"{}\"",
            bin_dir.join("agy").display()
        )),
        "{stdout}"
    );
    assert!(stdout.contains("\"installed\": null"), "{stdout}");
    assert!(!stdout.to_ascii_lowercase().contains("gemini"), "{stdout}");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn setup_and_default_runtime_launch_work_without_runtime_arg() {
    let tmp = unique_tmp("setup-default");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp, &["codex", "agy"]);
    let _core = setup_moru_home(&home);
    let path_env = format!("{}:/usr/bin:/bin", bin_dir.display());

    // Without cli.toml -> auto-picks first installed (codex before agy) and announces it on stderr
    let auto = Command::new(moru_bin())
        .args(["--dry-run"])
        .env("HOME", &home)
        .env_remove("MORU_CORE_ROOT")
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(auto.status.success());
    assert!(String::from_utf8_lossy(&auto.stdout).contains("runtime: codex"));
    assert!(String::from_utf8_lossy(&auto.stderr).contains("using codex"));

    // Non-interactive `moru setup --runtime ag` (via alias) saves canonical `agy` in cli.toml
    let setup = Command::new(moru_bin())
        .args(["setup", "--runtime", "ag"])
        .env("HOME", &home)
        .env_remove("MORU_CORE_ROOT")
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(setup.status.success());
    assert!(home.join(".moru").join("cli.toml").is_file());

    // Now `moru --dry-run` launches configured default `agy`
    let configured = Command::new(moru_bin())
        .args(["--dry-run"])
        .env("HOME", &home)
        .env_remove("MORU_CORE_ROOT")
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(configured.status.success());
    assert!(String::from_utf8_lossy(&configured.stdout).contains("runtime: agy"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn dry_run_worktree_sanitizes_slug_and_sets_project_to_worktree() {
    let tmp = unique_tmp("wt-dry-run");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp, &["claude"]);
    let _core = setup_moru_home(&home);
    let path_env = format!("{}:/usr/bin:/bin", bin_dir.display());

    let out = Command::new(moru_bin())
        .args(["claude", "--worktree", "../../etc", "--dry-run"])
        .env("HOME", &home)
        .env_remove("MORU_CORE_ROOT")
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains(".."), "must not contain '..':\n{stdout}");
    assert!(stdout.contains(".moru/worktrees/etc"));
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
    );
    assert!(stdout.contains(".moru/worktrees/etc --rules"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn status_and_doctor_silence_dead_pid_and_report_duplicate_bridge_and_path_warning() {
    let tmp = unique_tmp("status-doctor");
    let home = tmp.join("home");
    let bin_dir = setup_fake_bin_dir(&tmp, &["claude", "codex", "agy", "grok"]);
    let _core = setup_moru_home(&home);
    let claude_bridge = home.join(".claude").join("CLAUDE.md");
    fs::create_dir_all(claude_bridge.parent().unwrap()).unwrap();
    fs::write(&claude_bridge, "## Moru Core Runtime Bridge\n").unwrap();

    let sessions_dir = home.join(".moru").join("sessions");
    fs::create_dir_all(&sessions_dir).unwrap();
    fs::write(
        sessions_dir.join("moru-claude-1-999999.json"),
        "{\n  \"schema\": 1,\n  \"sessionId\": \"moru-claude-1-999999\",\n  \"runtime\": \"claude\",\n  \"projectRoot\": \"/tmp/p\",\n  \"cwd\": \"/tmp/p\",\n  \"worktree\": null,\n  \"pid\": 999999,\n  \"startedAtUnix\": 1700000000,\n  \"harnessInjected\": true,\n  \"harnessMode\": \"injected\"\n}\n",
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
    assert!(status_out.stderr.is_empty());
    let status_stdout = String::from_utf8_lossy(&status_out.stdout);
    assert!(status_stdout.contains("exited"));
    assert!(status_stdout.contains("injected"));

    let doctor_out = Command::new(moru_bin())
        .args(["doctor"])
        .env("HOME", &home)
        .env("PATH", &path_env)
        .output()
        .unwrap();
    assert!(doctor_out.status.success());
    assert!(doctor_out.stderr.is_empty());
    let doctor_stdout = String::from_utf8_lossy(&doctor_out.stdout);
    assert!(doctor_stdout.contains("moru: WARN (not found in PATH"));
    assert!(doctor_stdout.contains("instructions arrive twice"));
    assert!(doctor_stdout.contains("NAME     ALIAS  STATUS"));
    for (rt, alias) in [
        ("claude", "cc"),
        ("codex", "cx"),
        ("agy", "ag"),
        ("grok", "gk"),
    ] {
        assert!(doctor_stdout.contains(&format!("  {rt:<8} {alias}")));
    }
    assert!(!doctor_stdout.contains("  gemini"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn exec_preserves_host_session_env_and_sets_cli_session_id() {
    let tmp = unique_tmp("keep-host-env");
    let home = tmp.join("home");
    let _core = setup_moru_home(&home);
    let bin_dir = tmp.join("fake-bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let claude = bin_dir.join("claude");
    fs::write(
        &claude,
        "#!/bin/sh\nprintf 'MORU_SESSION_ID=%s\\nMORU_CLI_SESSION_ID=%s\\nMORU_PROJECT_ROOT=%s\\nMORU_PROJECT_ID=%s\\nMORU_TASK_ID=%s\\n' \"$MORU_SESSION_ID\" \"$MORU_CLI_SESSION_ID\" \"$MORU_PROJECT_ROOT\" \"$MORU_PROJECT_ID\" \"$MORU_TASK_ID\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path_env = format!("{}:/usr/bin:/bin", bin_dir.display());

    // 1. When host env already sets MORU_SESSION_ID / MORU_PROJECT_ROOT, moru preserves them
    //    and records its own session id in MORU_CLI_SESSION_ID.
    let preserved = Command::new(moru_bin())
        .args(["claude", "--", "--version"])
        .current_dir(&tmp)
        .env("HOME", &home)
        .env("PATH", &path_env)
        .env("MORU_SESSION_ID", "host-session-42")
        .env("MORU_PROJECT_ROOT", "/host/app/project")
        .env("MORU_PROJECT_ID", "proj-7")
        .env("MORU_TASK_ID", "task-9")
        .output()
        .unwrap();
    assert!(preserved.status.success());
    let preserved_out = String::from_utf8_lossy(&preserved.stdout);
    assert!(
        preserved_out.contains("MORU_SESSION_ID=host-session-42\n"),
        "expected host MORU_SESSION_ID to be preserved:\n{preserved_out}"
    );
    assert!(
        preserved_out.contains("MORU_PROJECT_ROOT=/host/app/project\n"),
        "expected host MORU_PROJECT_ROOT to be preserved:\n{preserved_out}"
    );
    assert!(preserved_out.contains("MORU_PROJECT_ID=proj-7\n"));
    assert!(preserved_out.contains("MORU_TASK_ID=task-9\n"));
    let cli_id = preserved_out
        .lines()
        .find_map(|line| line.strip_prefix("MORU_CLI_SESSION_ID="))
        .unwrap_or("");
    assert!(
        cli_id.starts_with("moru-claude-"),
        "expected MORU_CLI_SESSION_ID to hold moru's own session id, got: {cli_id}"
    );
    assert_ne!(cli_id, "host-session-42");

    // 2. When host env does NOT set them, moru populates MORU_SESSION_ID and MORU_PROJECT_ROOT.
    let fresh = Command::new(moru_bin())
        .args(["claude", "--", "--version"])
        .current_dir(&tmp)
        .env("HOME", &home)
        .env("PATH", &path_env)
        .env_remove("MORU_SESSION_ID")
        .env_remove("MORU_PROJECT_ROOT")
        .output()
        .unwrap();
    assert!(fresh.status.success());
    let fresh_out = String::from_utf8_lossy(&fresh.stdout);
    let fresh_session = fresh_out
        .lines()
        .find_map(|line| line.strip_prefix("MORU_SESSION_ID="))
        .unwrap_or("");
    let fresh_cli_session = fresh_out
        .lines()
        .find_map(|line| line.strip_prefix("MORU_CLI_SESSION_ID="))
        .unwrap_or("");
    let fresh_project = fresh_out
        .lines()
        .find_map(|line| line.strip_prefix("MORU_PROJECT_ROOT="))
        .unwrap_or("");
    assert!(fresh_session.starts_with("moru-claude-"));
    assert_eq!(fresh_session, fresh_cli_session);
    assert!(!fresh_project.is_empty());

    let _ = fs::remove_dir_all(&tmp);
}
