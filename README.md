# moru (`moru-cli`)

Source available under [FSL-1.1-Apache-2.0](LICENSE): competing commercial products and services are excluded; each version becomes available under Apache-2.0 after two years. This licensing change applies from this version onward; previous releases retain Apache-2.0.

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

> **Language policy**: `README.md` (English) is the source of truth. Localized READMEs (`README.ko.md`, `README.ja.md`, `README.zh-CN.md`) are provided for human readers; English wins on any conflict.

**Zero-footprint Rust launcher** for **Claude Code**, **Codex CLI**, **Antigravity (Google)**, and **Grok Build**. Install one binary, run `moru setup` once, and launch your agent with `moru` — Moru Core rules and workflows arrive automatically at launch with nothing installed into target repositories or global agent config files.

## Supported Runtimes

Both full names and 2-letter aliases work everywhere (`moru <name|alias>`, `moru run <name|alias>`, `moru setup --runtime <name|alias>`):

| Name | Alias | Display Name | Binary | Harness Injection |
| --- | --- | --- | --- | --- |
| `claude` | `cc` | Claude Code | `claude` | `--append-system-prompt + --add-dir` |
| `codex` | `cx` | Codex CLI | `codex` | `-c developer_instructions + --add-dir` |
| `agy` | `ag` | Antigravity (Google) | `agy` | `--add-dir + -i (or prepend prompt flag)` |
| `grok` | `gk` | Grok Build | `grok` | `--rules` |

## Quick Start (Install -> `moru setup` -> `moru`)

### 1. Install from source (current)

```bash
./scripts/install.sh --from-source
```

Or build and copy manually:

```bash
cargo build --release
mkdir -p ~/.moru/bin
cp target/release/moru ~/.moru/bin/moru
```

If `~/.moru/bin` is not on your `PATH`, add it to your shell profile manually (the install script never edits shell rc files):

```bash
export PATH="$HOME/.moru/bin:$PATH"
```

> Homebrew (`brew install taehwandev/tap/moru`) and the GitHub Releases one-line installer (`scripts/install.sh`) are available for CalVer releases (`YY.WW.N`).

### 2. Run `moru setup`

```bash
# Interactive: pick default runtime and optionally clone Moru Core into ~/.moru/core
moru setup

# Non-interactive: set default runtime in ~/.moru/cli.toml (0600)
moru setup --runtime codex
moru setup --runtime cx
```

If neither `MORU_CORE_ROOT`, `~/.moru/moru-root`, nor `~/.moru/core` resolves, interactive `moru setup` offers to clone the public `moru-core` repository into `~/.moru/core` after your confirmation.

### 3. Launch with `moru`

```bash
# Launch your default runtime (or first installed of: claude, codex, agy, grok)
moru

# Launch a specific runtime (full name or 2-letter alias)
moru claude   # or: moru cc / moru run cc
moru codex    # or: moru cx / moru run cx
moru agy      # or: moru ag / moru run ag
moru grok     # or: moru gk / moru run gk

# Create or reuse a linked git worktree (uses the worktree as --project)
moru --worktree feat-login
moru cc --worktree feat-login

# Launch raw without Moru Core harness injection
moru cx --no-harness

# Preview resolved command, harness mode, and paths without executing
moru claude --dry-run
moru ag --dry-run -- -p "Review this change"
```

## Management Commands

```bash
# Update owned ~/.moru/core clone via `git pull --ff-only` (never touches external checkouts)
moru update

# List active local sessions (--all includes exited sessions)
moru status
moru status --all

# Check PATH, default runtime, moru-core, moru-hook, git, and all supported runtimes
moru doctor

# Print the canonical supported runtimes table (human-readable or JSON)
moru runtimes
moru runtimes --json
```

### `moru runtimes --json` Schema (`"schema": 1`)

`moru runtimes --json` exposes the single source of truth from `src/agent.rs` so the Moru desktop app, `moru-control`, and `getmoru.com` can consume the exact runtime table without duplicating names:

```json
{
  "schema": 1,
  "runtimes": [
    {
      "id": "claude",
      "aliases": ["cc"],
      "displayName": "Claude Code",
      "binary": "claude",
      "injection": "--append-system-prompt + --add-dir",
      "installed": "/opt/homebrew/bin/claude"
    },
    {
      "id": "codex",
      "aliases": ["cx"],
      "displayName": "Codex CLI",
      "binary": "codex",
      "injection": "-c developer_instructions + --add-dir",
      "installed": null
    }
  ]
}
```

- `schema`: integer schema version (`1`).
- `runtimes[]`: ordered list of supported runtimes.
  - `id`: canonical runtime ID (`claude`, `codex`, `agy`, `grok`).
  - `aliases`: list of short CLI aliases (`["cc"]`, `["cx"]`, `["ag"]`, `["gk"]`).
  - `displayName`: human-readable runtime name.
  - `binary`: executable name resolved in `PATH`.
  - `injection`: summary of how Moru injects its harness.
  - `installed`: resolved absolute path string if found in `PATH`, otherwise `null`.

## Design Principles

- **Always-inject zero-footprint launcher**: `moru` is the single source of Moru instructions. Every launch injects the Moru harness by default without editing target repo `AGENTS.md` or requiring global bridge files (`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, `~/.gemini/GEMINI.md` for `agy`, `~/.grok/rules/*`).
  - `claude` (`cc`): `--append-system-prompt <harness> --add-dir <moru-core>`
  - `codex` (`cx`): `-c developer_instructions=... --add-dir <moru-core>` (`resume` omits `--add-dir`: Codex only resumes with the workspace roots the session started with)
  - `agy` (`ag`): `--add-dir <moru-core>` + `-i <harness>` (or prepends `<harness>` to user `-p`/`--print`/`-i`/`--prompt-interactive`/`--prompt`)
  - `grok` (`gk`): `--rules <harness>` (omits `--add-dir`, which Grok Build rejects; Moru Core is referenced by absolute path)
- **Legacy global bridge detection (advisory only)**: `moru doctor` and `--dry-run` warn if a legacy `"Moru Core Runtime Bridge"` section is still present in global agent config so you can remove it and avoid duplicate instructions. `moru` never modifies global agent config files.
- **Zero-overhead `exec`**: Replaces itself via Unix `exec`, preserving TTY, signals, and passthrough arguments.
- **Local-only session registry**: Session metadata is stored atomically in `~/.moru/sessions/*.json` (`0600`) for local inspection by `moru status` and `moru doctor`.
