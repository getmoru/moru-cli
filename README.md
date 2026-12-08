# moru (`moru-cli`)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

> **Language policy**: `README.md` (English) is the source of truth. Localized READMEs (`README.ko.md`, `README.ja.md`, `README.zh-CN.md`) are provided for human readers; English wins on any conflict.

**Zero-footprint Rust launcher** for **Claude Code**, **Codex CLI**, **Antigravity (AGY)**, **Gemini CLI**, and **Grok Build**. Install one binary, run `moru setup` once, and launch your agent with `moru` — Moru Core rules and workflows arrive automatically at launch with nothing installed into target repositories or global agent config files.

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

> Homebrew (`taehwandev/homebrew-tap`) and one-line GitHub Releases installation will be available after the first CalVer release (e.g. `26.50.0`).

### 2. Run `moru setup`

```bash
# Interactive: pick default runtime and optionally clone Moru Core into ~/.moru/core
moru setup

# Non-interactive: set default runtime in ~/.moru/cli.toml (0600)
moru setup --runtime codex
```

If neither `MORU_CORE_ROOT`, `~/.moru/moru-root`, nor `~/.moru/core` resolves, interactive `moru setup` offers to clone the public `moru-core` repository into `~/.moru/core` after your confirmation.

### 3. Launch with `moru`

```bash
# Launch your default runtime (or first installed of: claude, codex, agy, gemini, grok)
moru

# Launch a specific runtime
moru claude
moru codex
moru agy
moru gemini
moru grok

# Create or reuse a linked git worktree (uses the worktree as --project)
moru --worktree feat-login
moru claude --worktree feat-login

# Launch raw without Moru Core harness injection
moru codex --no-harness

# Preview resolved command, harness mode, and paths without executing
moru claude --dry-run
moru agy --dry-run -- -p "Review this change"
```

## Management Commands

```bash
# Update owned ~/.moru/core clone via `git pull --ff-only` (never touches external checkouts)
moru update

# List active local sessions (--all includes exited sessions)
moru status
moru status --all

# Check PATH, default runtime, moru-core, moru-hook, git, and all 5 runtimes
moru doctor
```

## Design Principles

- **Always-inject zero-footprint launcher**: `moru` is the single source of Moru instructions. Every launch injects the Moru harness by default without editing target repo `AGENTS.md` or requiring global bridge files (`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, `~/.gemini/GEMINI.md`, `~/.grok/rules/*`).
  - `claude`: `--append-system-prompt <harness> --add-dir <moru-core>`
  - `codex`: `-c developer_instructions=... --add-dir <moru-core>`
  - `agy`: `--add-dir <moru-core>` + `-i <harness>` (or prepends `<harness>` to user `-p`/`--print`/`-i`/`--prompt-interactive`/`--prompt`)
  - `gemini`: `--include-directories <moru-core>` + `-i <harness>` (or prepends `<harness>` to user `-p`/`-i`/`--prompt-interactive`/`--prompt`)
  - `grok`: `--rules <harness>` (omits `--add-dir`, which Grok Build rejects; Moru Core is referenced by absolute path)
- **Legacy global bridge detection (advisory only)**: `moru doctor` and `--dry-run` warn if a legacy `"Moru Core Runtime Bridge"` section is still present in global agent config so you can remove it and avoid duplicate instructions. `moru` never modifies global agent config files.
- **Zero-overhead `exec`**: Replaces itself via Unix `exec`, preserving TTY, signals, and passthrough arguments.
- **Local-only session registry**: Session metadata is stored atomically in `~/.moru/sessions/*.json` (`0600`) for local inspection by `moru status` and `moru doctor`.
