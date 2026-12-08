// owner: CliConfig (local default runtime config in ~/.moru/cli.toml); allowed imports: std, crate::{agent, runtime}; forbidden imports: external crates; callers/tests: main.rs, doctor.rs, setup.rs, config::tests; verification: cargo test.

use crate::agent::AgentRuntime;
use crate::runtime::LaunchPlan;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliConfig {
    pub default_runtime: Option<AgentRuntime>,
}

impl CliConfig {
    pub fn config_path(moru_dir: &Path) -> PathBuf {
        moru_dir.join("cli.toml")
    }

    pub fn load(moru_dir: &Path) -> Self {
        let path = Self::config_path(moru_dir);
        let Ok(content) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut default_runtime = None;
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, val)) = line.split_once('=') {
                if key.trim() == "default_runtime" {
                    let trimmed = val.trim().trim_matches('"').trim_matches('\'');
                    default_runtime = AgentRuntime::parse(trimmed);
                }
            }
        }
        Self { default_runtime }
    }

    pub fn save(&self, moru_dir: &Path) -> Result<PathBuf, String> {
        fs::create_dir_all(moru_dir)
            .map_err(|e| format!("failed to create {}: {e}", moru_dir.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(moru_dir, fs::Permissions::from_mode(0o700));
        }

        let path = Self::config_path(moru_dir);
        let tmp = moru_dir.join(format!(".cli.toml.{}.tmp", std::process::id()));
        let mut content = String::new();
        if let Some(rt) = self.default_runtime {
            content.push_str(&format!("default_runtime = \"{}\"\n", rt.as_str()));
        }
        fs::write(&tmp, content).map_err(|e| format!("failed to write {}: {e}", tmp.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("failed to chmod {}: {e}", tmp.display()))?;
        }
        fs::rename(&tmp, &path)
            .map_err(|e| format!("failed to finalize {}: {e}", path.display()))?;
        Ok(path)
    }

    /// Resolve default runtime: configured `cli.toml` value, or first installed in `AgentRuntime::ALL`.
    pub fn resolve_default_runtime(&self) -> Option<(AgentRuntime, bool)> {
        if let Some(rt) = self.default_runtime {
            return Some((rt, true));
        }
        for rt in AgentRuntime::ALL {
            if LaunchPlan::find_in_path(rt.binary_name()).is_some() {
                return Some((rt, false));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn saves_and_loads_default_runtime_with_0600_mode() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = env::temp_dir().join(format!("moru-cli-cfg-{}-{stamp}", std::process::id()));
        let moru_dir = tmp.join(".moru");

        let cfg = CliConfig {
            default_runtime: Some(AgentRuntime::Codex),
        };
        let path = cfg.save(&moru_dir).unwrap();
        assert!(path.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let loaded = CliConfig::load(&moru_dir);
        assert_eq!(loaded, cfg);

        let _ = fs::remove_dir_all(&tmp);
    }
}
