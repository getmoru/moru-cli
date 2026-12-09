# moru (`moru-cli`)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

面向 **Claude Code**、**Codex CLI**、**Antigravity (Google)** 与 **Grok Build** 的 **零侵入（Zero-footprint）Rust 启动器**。只需安装一个二进制文件并运行一次 `moru setup`，之后直接执行 `moru` 即可在启动时自动注入 Moru Core 规则与工作流，无需修改目标仓库的 `AGENTS.md` 或全局代理配置文件。

## 支持的运行时

完整名称和 2 字母别名在所有命令中通用（`moru <名称|别名>`、`moru run <名称|别名>`、`moru setup --runtime <名称|别名>`）：

| 名称 | 别名 | 显示名称 | 二进制文件 | Harness 注入方式 |
| --- | --- | --- | --- | --- |
| `claude` | `cc` | Claude Code | `claude` | `--append-system-prompt + --add-dir` |
| `codex` | `cx` | Codex CLI | `codex` | `-c developer_instructions + --add-dir` |
| `agy` | `ag` | Antigravity (Google) | `agy` | `--add-dir + -i (or prepend prompt flag)` |
| `grok` | `gk` | Grok Build | `grok` | `--rules` |

## 快速开始（安装 -> `moru setup` -> `moru`）

### 1. 从源码安装（当前方式）

```bash
./scripts/install.sh --from-source
```

或者手动构建并复制：

```bash
cargo build --release
mkdir -p ~/.moru/bin
cp target/release/moru ~/.moru/bin/moru
```

如果 `~/.moru/bin` 不在 `PATH` 中，请手动添加到你的 Shell 配置文件（安装脚本不会修改任何 Shell rc 文件）：

```bash
export PATH="$HOME/.moru/bin:$PATH"
```

> 已支持通过 Homebrew (`brew install taehwandev/tap/moru`) 与 GitHub Releases 一键脚本 (`scripts/install.sh`) 直接安装 CalVer 正式版本 (`vYY.WW.N`)。

### 2. 运行 `moru setup`

```bash
# 交互式：选择默认运行时，并在需要时将 Moru Core 克隆到 ~/.moru/core
moru setup

# 非交互式：将默认运行时写入 ~/.moru/cli.toml (0600)
moru setup --runtime codex
moru setup --runtime cx
```

当 `MORU_CORE_ROOT`、`~/.moru/moru-root` 和 `~/.moru/core` 均不存在时，交互式 `moru setup` 会在获得你的确认后将公开的 `moru-core` 仓库克隆到 `~/.moru/core`。

### 3. 使用 `moru` 启动

```bash
# 启动默认运行时（未配置时按 claude, codex, agy, grok 顺序选择首个已安装的运行时）
moru

# 指定运行时启动（完整名称或 2 字母别名）
moru claude   # 或: moru cc / moru run cc
moru codex    # 或: moru cx / moru run cx
moru agy      # 或: moru ag / moru run ag
moru grok     # 或: moru gk / moru run gk

# 创建或复用独立 linked git worktree（同时将 worktree 作为 --project）
moru --worktree feat-login
moru cc --worktree feat-login

# 不注入 Moru Core harness，以原生方式启动
moru cx --no-harness

# 仅预览解析后的命令、harness 模式与路径，不实际执行
moru claude --dry-run
moru ag --dry-run -- -p "审查这次改动"
```

## 管理命令

```bash
# 使用 `git pull --ff-only` 更新自有 ~/.moru/core 克隆（绝不修改外部用户检出目录）
moru update

# 查看当前活跃的本地会话（--all 包含已退出会话）
moru status
moru status --all

# 检查 PATH、默认运行时、moru-core、moru-hook、git 及全部支持的运行时状态
moru doctor

# 输出单一来源的支持运行时表（文本表或 JSON）
moru runtimes
moru runtimes --json
```

### `moru runtimes --json` Schema (`"schema": 1`)

`moru runtimes --json` 直接输出 `src/agent.rs` 中的唯一运行时定义表，供 Moru 应用、`moru-control` 与 `getmoru.com` 统一读取，避免重复维护名称：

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

- `schema`：整数 schema 版本（`1`）。
- `runtimes[]`：支持的运行时列表（包含 `id`、`aliases`、`displayName`、`binary`、`injection`，以及在 `PATH` 中解析到的绝对路径或 `null` 的 `installed`）。

## 设计原则

- **默认始终注入（Always-inject zero-footprint）**：`moru` 本身即 Moru 指令的唯一来源。默认每次启动都会注入 harness，无需在目标仓库写入 `AGENTS.md` 或在全局配置中安装桥接文件（`~/.claude/CLAUDE.md`、`~/.codex/AGENTS.md`、`agy` 对应的 `~/.gemini/GEMINI.md`、`~/.grok/rules/*`）。
  - `claude` (`cc`)：`--append-system-prompt <harness> --add-dir <moru-core>`
  - `codex` (`cx`)：`-c developer_instructions=... --add-dir <moru-core>`
  - `agy` (`ag`)：`--add-dir <moru-core>` + `-i <harness>`（若用户传入 `-p`/`--print`/`-i`/`--prompt-interactive`/`--prompt`，会将 `<harness>` 拼接在用户提示之前）
  - `grok` (`gk`)：`--rules <harness>`（不传递 Grok Build 拒绝的 `--add-dir`，在提示中以绝对路径指向 Moru Core）
- **旧版全局桥接检测（仅提示）**：`moru doctor` 与 `--dry-run` 会在检测到旧版 `"Moru Core Runtime Bridge"` 时警告指令将重复生效，方便你移除旧桥接；`moru` 绝不修改这些全局文件。
- **零开销 `exec`**：通过 Unix `exec` 直接替换为目标 CLI 进程，保持 TTY、信号与透传参数零延迟、无失真。
- **仅限本地的会话注册表**：会话元数据以 `0600` 权限原子写入 `~/.moru/sessions/*.json`，仅供 `moru status` 与 `moru doctor` 本地查询。
