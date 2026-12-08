// owner: SessionRecord (local session registry under ~/.moru/sessions); allowed imports: std; forbidden imports: external crates; callers/tests: main.rs, doctor.rs, session::tests; verification: cargo test.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    pub session_id: String,
    pub runtime: String,
    pub project_root: String,
    pub cwd: String,
    pub worktree: Option<String>,
    pub pid: u32,
    pub started_at_unix: u64,
    pub harness_injected: bool,
    pub harness_mode: String,
}

impl SessionRecord {
    pub fn generate_id(runtime: &str, pid: u32) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        format!("moru-{runtime}-{}-{pid}", now.as_secs())
    }

    pub fn write(&self, moru_dir: &Path) -> Result<PathBuf, String> {
        let dir = moru_dir.join("sessions");
        fs::create_dir_all(&dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
        }

        let final_path = dir.join(format!("{}.json", self.session_id));
        let tmp_path = dir.join(format!(".{}.{}.tmp", self.session_id, self.pid));
        let json = serialize_session_json(self);
        fs::write(&tmp_path, json)
            .map_err(|e| format!("failed to write {}: {e}", tmp_path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&tmp_path, &final_path)
            .map_err(|e| format!("failed to finalize {}: {e}", final_path.display()))?;
        Ok(final_path)
    }

    pub fn list(moru_dir: &Path) -> Vec<Self> {
        let dir = moru_dir.join("sessions");
        let Ok(entries) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut records = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&path) {
                if let Some(rec) = parse_session_json(&content) {
                    records.push(rec);
                }
            }
        }
        records.sort_by(|a, b| b.started_at_unix.cmp(&a.started_at_unix));
        records
    }

    pub fn is_alive(&self) -> bool {
        if self.pid == 0 {
            return false;
        }
        #[cfg(unix)]
        {
            Command::new("/bin/kill")
                .args(["-0", &self.pid.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
        #[cfg(not(unix))]
        {
            false
        }
    }
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 4);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn serialize_session_json(r: &SessionRecord) -> String {
    let worktree = match &r.worktree {
        Some(w) => format!("\"{}\"", json_escape(w)),
        None => "null".to_string(),
    };
    format!(
        "{{\n  \"schema\": 1,\n  \"sessionId\": \"{}\",\n  \"runtime\": \"{}\",\n  \"projectRoot\": \"{}\",\n  \"cwd\": \"{}\",\n  \"worktree\": {},\n  \"pid\": {},\n  \"startedAtUnix\": {},\n  \"harnessInjected\": {},\n  \"harnessMode\": \"{}\"\n}}\n",
        json_escape(&r.session_id),
        json_escape(&r.runtime),
        json_escape(&r.project_root),
        json_escape(&r.cwd),
        worktree,
        r.pid,
        r.started_at_unix,
        r.harness_injected,
        json_escape(&r.harness_mode)
    )
}

fn extract_json_string(content: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\": \"");
    let start = content.find(&needle)? + needle.len();
    let mut out = String::new();
    let mut escaped = false;
    for ch in content[start..].chars() {
        if escaped {
            match ch {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            }
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            return Some(out);
        }
        out.push(ch);
    }
    None
}

fn extract_json_u64(content: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\": ");
    let start = content.find(&needle)? + needle.len();
    let digits: String = content[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn extract_json_bool(content: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\": ");
    let start = content.find(&needle)? + needle.len();
    let tail = content[start..].trim_start();
    if tail.starts_with("true") {
        Some(true)
    } else if tail.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn parse_session_json(content: &str) -> Option<SessionRecord> {
    let harness_injected = extract_json_bool(content, "harnessInjected").unwrap_or(false);
    let harness_mode = extract_json_string(content, "harnessMode").unwrap_or_else(|| {
        if harness_injected {
            "injected".to_string()
        } else {
            "raw".to_string()
        }
    });
    Some(SessionRecord {
        session_id: extract_json_string(content, "sessionId")?,
        runtime: extract_json_string(content, "runtime")?,
        project_root: extract_json_string(content, "projectRoot")?,
        cwd: extract_json_string(content, "cwd")?,
        worktree: extract_json_string(content, "worktree"),
        pid: extract_json_u64(content, "pid")? as u32,
        started_at_unix: extract_json_u64(content, "startedAtUnix")?,
        harness_injected,
        harness_mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn roundtrips_session_record_atomically() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = env::temp_dir().join(format!("moru-cli-session-test-{stamp}"));
        let rec = SessionRecord {
            session_id: "moru-claude-123-45".to_string(),
            runtime: "claude".to_string(),
            project_root: "/tmp/demo/.moru/worktrees/feat".to_string(),
            cwd: "/tmp/demo/.moru/worktrees/feat".to_string(),
            worktree: Some("/tmp/demo/.moru/worktrees/feat".to_string()),
            pid: std::process::id(),
            started_at_unix: 1_700_000_000,
            harness_injected: false,
            harness_mode: "bridge".to_string(),
        };
        let written = rec.write(&tmp).unwrap();
        assert!(written.is_file());
        let listed = SessionRecord::list(&tmp);
        assert_eq!(listed, vec![rec.clone()]);
        assert!(rec.is_alive());

        let dead = SessionRecord {
            pid: 999_999,
            ..rec
        };
        assert!(!dead.is_alive());

        let _ = fs::remove_dir_all(&tmp);
    }
}
