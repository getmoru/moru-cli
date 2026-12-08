# moru (`moru-cli`)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

**Claude Code**、**Codex CLI**、**Antigravity (AGY)**、**Gemini CLI**、**Grok Build** 向けの **Zero-footprint Rust ランチャー**です。単一のバイナリをインストールして `moru setup` を一度実行すれば、あとは `moru` だけで対象リポジトリの `AGENTS.md` やグローバル設定ファイルを編集することなく、起動時に Moru Core のルールとワークフローを自動注入できます。

## クイックスタート (インストール -> `moru setup` -> `moru`)

### 1. ソースからインストール (現在利用可能)

```bash
./scripts/install.sh --from-source
```

または手動でビルドしてコピーします:

```bash
cargo build --release
mkdir -p ~/.moru/bin
cp target/release/moru ~/.moru/bin/moru
```

`~/.moru/bin` が `PATH` に含まれていない場合は、シェル設定ファイルに手動で追加してください（インストールスクリプトはシェル rc ファイルを変更しません）:

```bash
export PATH="$HOME/.moru/bin:$PATH"
```

> Homebrew (`taehwandev/homebrew-tap`) および GitHub Releases のワンラインインストールは、最初の CalVer リリース（例: `26.50.0`）公開後に提供されます。

### 2. `moru setup` を実行

```bash
# 対話形式: デフォルトランタイムを選択し、必要なら ~/.moru/core に Moru Core をクローン
moru setup

# 非対話形式: ~/.moru/cli.toml (0600) にデフォルトランタイムを保存
moru setup --runtime codex
```

`MORU_CORE_ROOT`、`~/.moru/moru-root`、`~/.moru/core` のいずれも解決できない場合、対話形式の `moru setup` は確認のうえで公開 `moru-core` リポジトリを `~/.moru/core` にクローンするか尋ねます。

### 3. `moru` で起動

```bash
# デフォルトランタイムを起動（未設定時は claude, codex, agy, gemini, grok のうち最初に見つかったものを使用）
moru

# ランタイムを明示して起動
moru claude
moru codex
moru agy
moru gemini
moru grok

# linked git worktree を作成・再利用して起動（--project にも worktree パスを使用）
moru --worktree feat-login
moru claude --worktree feat-login

# Moru Core ハーネスを注入せず素のまま起動
moru codex --no-harness

# 実行せずに解決されたコマンド・ハーネスモード・パスを確認
moru claude --dry-run
moru agy --dry-run -- -p "この変更をレビューして"
```

## 管理コマンド

```bash
# 所有する ~/.moru/core クローンを `git pull --ff-only` で更新（外部チェックアウトには触れません）
moru update

# 実行中のローカルセッション一覧（--all で終了済みも含む）
moru status
moru status --all

# PATH・デフォルトランタイム・moru-core・moru-hook・git・全5ランタイムを診断
moru doctor
```

## 設計原則

- **デフォルト常時注入 (Always-inject zero-footprint)**: `moru` 自体が Moru 指示の単一ソースです。対象リポジトリの `AGENTS.md` やグローバルブリッジファイル（`~/.claude/CLAUDE.md`、`~/.codex/AGENTS.md`、`~/.gemini/GEMINI.md`、`~/.grok/rules/*`）を配置せずに利用できます。
  - `claude`: `--append-system-prompt <harness> --add-dir <moru-core>`
  - `codex`: `-c developer_instructions=... --add-dir <moru-core>`
  - `agy`: `--add-dir <moru-core>` + `-i <harness>`（ユーザー指定の `-p`/`--print`/`-i`/`--prompt-interactive`/`--prompt` がある場合は先頭に結合）
  - `gemini`: `--include-directories <moru-core>` + `-i <harness>`（ユーザー指定の `-p`/`-i`/`--prompt-interactive`/`--prompt` がある場合は先頭に結合）
  - `grok`: `--rules <harness>`（Grok Build が拒否する `--add-dir` は渡さず、Moru Core の絶対パスをプロンプトに記載）
- **レガシーブリッジ検出（情報表示のみ）**: `moru doctor` と `--dry-run` は、グローバル設定に旧来の `"Moru Core Runtime Bridge"` が残っている場合に指示が二重に届く旨を警告します。グローバル設定ファイルは一切変更しません。
- **Zero-overhead `exec`**: Unix の `exec` でそのまま対象 CLI に置き換わるため、TTY・シグナル・引数の遅延や歪みがありません。
- **ローカル専用セッションレジストリ**: セッション情報は `~/.moru/sessions/*.json`（権限 `0600`）にアトミックに保存され、`moru status` と `moru doctor` のローカル参照にのみ使われます。
