// owner: ProjectContext (git root + linked worktree helper); allowed imports: std; forbidden imports: external crates; callers/tests: main.rs, doctor.rs, git::tests; verification: cargo test.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectContext {
    pub cwd: PathBuf,
    pub git_root: Option<PathBuf>,
}

impl ProjectContext {
    pub fn detect(cwd: &Path) -> Self {
        Self {
            cwd: cwd.to_path_buf(),
            git_root: git_toplevel(cwd),
        }
    }

    /// Resolve the sanitized `<git_root>/.moru/worktrees/<safe_slug>` path without creating it.
    pub fn resolve_worktree_path(&self, slug: &str) -> Result<(String, PathBuf), String> {
        let git_root = self
            .git_root
            .as_deref()
            .ok_or_else(|| "--worktree requires running inside a git repository".to_string())?;
        let safe_slug = sanitize_slug(slug)?;
        let target = git_root.join(".moru").join("worktrees").join(&safe_slug);
        Ok((safe_slug, target))
    }

    /// Create or reuse `<git_root>/.moru/worktrees/<slug>` on branch `moru/<slug>`.
    pub fn prepare_worktree(&self, slug: &str) -> Result<PathBuf, String> {
        let git_root = self
            .git_root
            .as_deref()
            .ok_or_else(|| "--worktree requires running inside a git repository".to_string())?;
        let (safe_slug, target) = self.resolve_worktree_path(slug)?;
        let worktrees_dir = git_root.join(".moru").join("worktrees");
        fs::create_dir_all(&worktrees_dir)
            .map_err(|e| format!("failed to create {}: {e}", worktrees_dir.display()))?;
        if target.exists() {
            if target.join(".git").exists() {
                return Ok(target);
            }
            return Err(format!(
                "worktree path {} already exists and is not a git worktree",
                target.display()
            ));
        }

        let branch = format!("moru/{safe_slug}");
        let branch_exists = Command::new("git")
            .args([
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/{branch}"),
            ])
            .current_dir(git_root)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        let mut cmd = Command::new("git");
        cmd.current_dir(git_root).arg("worktree").arg("add");
        if branch_exists {
            cmd.arg(&target).arg(&branch);
        } else {
            cmd.arg("-b").arg(&branch).arg(&target).arg("HEAD");
        }

        let output = cmd
            .output()
            .map_err(|e| format!("failed to run `git worktree add`: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("git worktree add failed: {stderr}"));
        }
        Ok(target)
    }
}

fn git_toplevel(cwd: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(cwd)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(PathBuf::from(text))
    }
}

fn sanitize_slug(raw: &str) -> Result<String, String> {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch == '-' || ch == '_' || ch == '/' || ch == ' ')
            && !prev_dash
            && !slug.is_empty()
        {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() || slug.len() > 64 {
        return Err(format!("invalid worktree name `{raw}`"));
    }
    Ok(slug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_worktree_slugs() {
        assert_eq!(sanitize_slug("Feat/Login Fix").unwrap(), "feat-login-fix");
        assert_eq!(sanitize_slug("  fix_123  ").unwrap(), "fix-123");
        assert_eq!(sanitize_slug("../../etc").unwrap(), "etc");
        assert!(sanitize_slug("   ").is_err());
        assert!(sanitize_slug("../..").is_err());

        let ctx = ProjectContext {
            cwd: PathBuf::from("/tmp/repo"),
            git_root: Some(PathBuf::from("/tmp/repo")),
        };
        let (slug, path) = ctx.resolve_worktree_path("../../etc").unwrap();
        assert_eq!(slug, "etc");
        assert_eq!(path, PathBuf::from("/tmp/repo/.moru/worktrees/etc"));
        assert!(!path.display().to_string().contains(".."));
    }
}
