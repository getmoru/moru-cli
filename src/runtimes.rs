// owner: run_runtimes (moru runtimes human and JSON output from AgentRuntime table); allowed imports: std, crate::{agent, runtime}; forbidden imports: external crates; callers/tests: main.rs, runtimes::tests; verification: cargo test.

use crate::agent::AgentRuntime;
use crate::runtime::LaunchPlan;
use std::path::PathBuf;

pub fn run_runtimes(as_json: bool) -> i32 {
    let entries: Vec<(AgentRuntime, Option<PathBuf>)> = AgentRuntime::ALL
        .into_iter()
        .map(|rt| (rt, LaunchPlan::find_in_path(rt.binary_name())))
        .collect();

    if as_json {
        print!("{}", format_runtimes_json(&entries));
    } else {
        print!("{}", format_runtimes_table(&entries));
    }
    0
}

fn format_runtimes_table(entries: &[(AgentRuntime, Option<PathBuf>)]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{:<8} {:<6} {:<22} {:<8} {}\n",
        "NAME", "ALIAS", "DISPLAY NAME", "BINARY", "INSTALLED"
    ));
    for (rt, installed) in entries {
        let aliases = rt.aliases().join(",");
        let status = match installed {
            Some(path) => path.display().to_string(),
            None => "not found in PATH".to_string(),
        };
        out.push_str(&format!(
            "{:<8} {:<6} {:<22} {:<8} {}\n",
            rt.as_str(),
            aliases,
            rt.display_name(),
            rt.binary_name(),
            status
        ));
    }
    out
}

fn format_runtimes_json(entries: &[(AgentRuntime, Option<PathBuf>)]) -> String {
    let mut out = String::from("{\n  \"schema\": 1,\n  \"runtimes\": [\n");
    for (idx, (rt, installed)) in entries.iter().enumerate() {
        let aliases_json = rt
            .aliases()
            .iter()
            .map(|a| format!("\"{}\"", json_escape(a)))
            .collect::<Vec<_>>()
            .join(", ");
        let installed_json = match installed {
            Some(path) => format!("\"{}\"", json_escape(&path.display().to_string())),
            None => "null".to_string(),
        };
        let comma = if idx + 1 < entries.len() { "," } else { "" };
        out.push_str(&format!(
            "    {{\n      \"id\": \"{}\",\n      \"aliases\": [{}],\n      \"displayName\": \"{}\",\n      \"binary\": \"{}\",\n      \"injection\": \"{}\",\n      \"installed\": {}\n    }}{}\n",
            json_escape(rt.as_str()),
            aliases_json,
            json_escape(rt.display_name()),
            json_escape(rt.binary_name()),
            json_escape(rt.injection()),
            installed_json,
            comma
        ));
    }
    out.push_str("  ]\n}\n");
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_json_with_schema_1_and_nullable_installed_paths() {
        let entries = vec![
            (AgentRuntime::Claude, Some(PathBuf::from("/usr/bin/claude"))),
            (AgentRuntime::Codex, None),
            (AgentRuntime::Agy, Some(PathBuf::from("/opt/bin/agy"))),
            (AgentRuntime::Grok, None),
        ];
        let json = format_runtimes_json(&entries);
        assert!(json.contains("\"schema\": 1"));
        assert!(json.contains("\"id\": \"claude\""));
        assert!(json.contains("\"aliases\": [\"cc\"]"));
        assert!(json.contains("\"displayName\": \"Antigravity (Google)\""));
        assert!(json.contains("\"installed\": \"/usr/bin/claude\""));
        assert!(json.contains("\"installed\": null"));
        assert!(!json.contains("gemini"));
    }

    #[test]
    fn formats_human_table_with_name_and_alias_columns() {
        let entries: Vec<(AgentRuntime, Option<PathBuf>)> =
            AgentRuntime::ALL.into_iter().map(|rt| (rt, None)).collect();
        let table = format_runtimes_table(&entries);
        assert!(table.contains("NAME"));
        assert!(table.contains("ALIAS"));
        assert!(table.contains("claude"));
        assert!(table.contains("cc"));
        assert!(table.contains("Antigravity (Google)"));
        assert!(!table.contains("gemini"));
    }
}
