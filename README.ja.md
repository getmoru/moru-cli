# moru (`moru-cli`)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

**Claude Code**、**Codex CLI**、**Antigravity (Google)**、**Grok Build** 向けの **Zero-footprint Rust ランチャー**です。単一のバイナリをインストールして `moru setup` を一度実行すれば、あとは `moru` だけで対象リポジトリの `AGENTS.md` やグローバル設定ファイルを編集することなく、起動時に Moru Core のルールとワークフローを自動注入できます。

## 対応ランタイム

正式名と 2 文字エイリアスのどちらも同じように使えます（`moru <名前|エイリアス>`、`moru run <名前|エイリアス>`、`moru setup --runtime <名前|エイリアス>`）:

| 名前 | エイリアス | 表示名 | バイナリ | ハーネス注入方式 |
| --- | --- | --- | --- | --- |
| `claude` | `cc` | Claude Code | `claude` | `--append-system-prompt + --add-dir` |
| `codex` | `cx` | Codex CLI | `codex` | `-c developer_instructions + --add-dir` |
| `agy` | `ag` | Antigravity (Google) | `agy` | `--add-dir + -i (or prepend prompt flag)` |
| `grok` | `gk` | Grok Build | `grok` | `--rules` |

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

> Homebrew (`brew install taehwandev/tap/moru`) および GitHub Releases ワンラインインストール (`scripts/install.sh`) で CalVer リリース (`YY.WW.N`) をすぐインストールできます。

### 2. `moru setup` を実行

```bash
# 対話形式: デフォルトランタイムを選択し、必要なら ~/.moru/core に Moru Core をクローン
moru setup

# 非対話形式: ~/.moru/cli.toml (0600) にデフォルトランタイムを保存
moru setup --runtime codex
moru setup --runtime cx
```

`MORU_CORE_ROOT`、`~/.moru/moru-root`、`~/.moru/core` のいずれも解決できない場合、対話形式の `moru setup` は確認のうえで公開 `moru-core` リポジトリを `~/.moru/core` にクローンするか尋ねます。

### 3. `moru` で起動

```bash
# デフォルトランタイムを起動（未設定時は claude, codex, agy, grok のうち最初に見つかったものを使用）
moru

# ランタイムを明示して起動（正式名または 2 文字エイリアス）
moru claude   # または: moru cc / moru run cc
moru codex    # または: moru cx / moru run cx
moru agy      # または: moru ag / moru run ag
moru grok     # または: moru gk / moru run gk

# linked git worktree を作成・再利用して起動（--project にも worktree パスを使用）
moru --worktree feat-login
moru cc --worktree feat-login

# Moru Core ハーネスを注入せず素のまま起動
moru cx --no-harness

# 実行せずに解決されたコマンド・ハーネスモード・パスを確認
moru claude --dry-run
moru ag --dry-run -- -p "この変更をレビューして"
```

## 管理コマンド

```bash
# 所有する ~/.moru/core クローンを `git pull --ff-only` で更新（外部チェックアウトには触れません）
moru update

# 実行中のローカルセッション一覧（--all で終了済みも含む）
moru status
moru status --all

# PATH・デフォルトランタイム・moru-core・moru-hook・git・全対応ランタイムを診断
moru doctor

# 対応ランタイムの単一ソース一覧を出力（表または JSON）
moru runtimes
moru runtimes --json
```

### `moru runtimes --json` スキーマ (`"schema": 1`)

`moru runtimes --json` は `src/agent.rs` の単一ランタイム定義をそのまま出力するため、Moru アプリ、`moru-control`、`getmoru.com` がランタイム名を重複管理せずに共有できます:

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

- `schema`: 整数スキーマバージョン（`1`）。
- `runtimes[]`: 対応ランタイム配列（`id`、`aliases`、`displayName`、`binary`、`injection`、`PATH` で見つかった絶対パスまたは `null` の `installed`）。

## 設計原則

- **デフォルト常時注入 (Always-inject zero-footprint)**: `moru` 自体が Moru 指示の単一ソースです。対象リポジトリの `AGENTS.md` やグローバルブリッジファイル（`~/.claude/CLAUDE.md`、`~/.codex/AGENTS.md`、`agy` 向けの `~/.gemini/GEMINI.md`、`~/.grok/rules/*`）を配置せずに利用できます。
  - `claude` (`cc`): `--append-system-prompt <harness> --add-dir <moru-core>`
  - `codex` (`cx`): `-c developer_instructions=... --add-dir <moru-core>` (`resume` では `--add-dir` を付けない: Codex はセッション開始時のワークスペースでのみ再開する)
  - `agy` (`ag`): `--add-dir <moru-core>` + `-i <harness>`（ユーザー指定の `-p`/`--print`/`-i`/`--prompt-interactive`/`--prompt` がある場合は先頭に結合）
  - `grok` (`gk`): `--rules <harness>`（Grok Build が拒否する `--add-dir` は渡さず、Moru Core の絶対パスをプロンプトに記載）
- **レガシーブリッジ検出（情報表示のみ）**: `moru doctor` と `--dry-run` は、グローバル設定に旧来の `"Moru Core Runtime Bridge"` が残っている場合に指示が二重に届く旨を警告します。グローバル設定ファイルは一切変更しません。
- **Zero-overhead `exec`**: Unix の `exec` でそのまま対象 CLI に置き換わるため、TTY・シグナル・引数の遅延や歪みがありません。
- **ローカル専用セッションレジストリ**: セッション情報は `~/.moru/sessions/*.json`（権限 `0600`）にアトミックに保存され、`moru status` と `moru doctor` のローカル参照にのみ使われます。
