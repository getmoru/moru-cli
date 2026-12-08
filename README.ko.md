# moru (`moru-cli`)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

**Claude Code**, **Codex CLI**, **Antigravity (AGY)**, **Gemini CLI**, **Grok Build**를 위한 **Zero-footprint Rust 런처**입니다. 바이너리 하나를 설치하고 `moru setup`을 한 번 실행한 뒤 `moru`만 입력하면, 대상 저장소의 `AGENTS.md`나 전역 에이전트 설정 파일을 건드리지 않고 Moru Core 규칙과 워크플로가 실행 시점에 자동으로 주입됩니다.

## 빠른 시작 (설치 -> `moru setup` -> `moru`)

### 1. 소스에서 설치 (현재 지원)

```bash
./scripts/install.sh --from-source
```

또는 직접 빌드 후 복사할 수 있습니다:

```bash
cargo build --release
mkdir -p ~/.moru/bin
cp target/release/moru ~/.moru/bin/moru
```

`~/.moru/bin`이 `PATH`에 없다면 셸 설정에 직접 추가하세요(설치 스크립트는 셸 rc 파일을 수정하지 않습니다):

```bash
export PATH="$HOME/.moru/bin:$PATH"
```

> Homebrew (`taehwandev/homebrew-tap`) 및 GitHub Releases 원라인 설치는 첫 정식 CalVer 릴리스(예: `26.50.0`) 배포 이후 제공됩니다.

### 2. `moru setup` 실행

```bash
# 대화형: 기본 런타임 선택 및 필요 시 ~/.moru/core에 Moru Core 클론
moru setup

# 비대화형: 기본 런타임을 ~/.moru/cli.toml (0600)에 저장
moru setup --runtime codex
```

`MORU_CORE_ROOT`, `~/.moru/moru-root`, `~/.moru/core` 중 어느 것도 없으면 대화형 `moru setup`이 사용자 확인 후 공개 `moru-core` 저장소를 `~/.moru/core`에 클론할지 안내합니다.

### 3. `moru`로 실행

```bash
# 기본 런타임 실행 (미설정 시 claude, codex, agy, gemini, grok 중 첫 번째 설치 런타임 사용)
moru

# 특정 런타임 지정 실행
moru claude
moru codex
moru agy
moru gemini
moru grok

# 별도 linked git worktree 생성/재사용 (--project도 worktree 경로 사용)
moru --worktree feat-login
moru claude --worktree feat-login

# Moru Core 하네스 주입 없이 순정 실행
moru codex --no-harness

# 실제 실행 없이 명령어·하네스 모드·경로 미리 확인
moru claude --dry-run
moru agy --dry-run -- -p "이 변경사항 리뷰해줘"
```

## 관리 명령어

```bash
# moru가 소유한 ~/.moru/core 클론을 `git pull --ff-only`로 업데이트 (외부 체크아웃은 건드리지 않음)
moru update

# 현재 실행 중인 로컬 세션 확인 (--all로 종료된 세션 포함)
moru status
moru status --all

# PATH, 기본 런타임, moru-core, moru-hook, git, 5개 런타임 점검
moru doctor
```

## 설계 원칙

- **기본 항상 주입(Always-inject zero-footprint)**: `moru`가 Moru 지침의 단일 출처입니다. 대상 저장소의 `AGENTS.md`를 수정하거나 전역 브리지 파일(`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, `~/.gemini/GEMINI.md`, `~/.grok/rules/*`)을 설치하지 않아도 기본 실행 시 하네스가 주입됩니다.
  - `claude`: `--append-system-prompt <harness> --add-dir <moru-core>`
  - `codex`: `-c developer_instructions=... --add-dir <moru-core>`
  - `agy`: `--add-dir <moru-core>` + `-i <harness>` (사용자 `-p`/`--print`/`-i`/`--prompt-interactive`/`--prompt`가 있으면 앞에 결합)
  - `gemini`: `--include-directories <moru-core>` + `-i <harness>` (사용자 `-p`/`-i`/`--prompt-interactive`/`--prompt`가 있으면 앞에 결합)
  - `grok`: `--rules <harness>` (Grok Build가 거부하는 `--add-dir`은 전달하지 않으며, Moru Core 절대 경로를 프롬프트에 포함)
- **전역 브리지 감지(안내 전용)**: `moru doctor`와 `--dry-run`은 기존 전역 브리지(`Moru Core Runtime Bridge`)가 남아 있을 경우 지침이 두 번 전달된다는 경고만 표시하며, 해당 파일을 절대 수정하지 않습니다.
- **Zero-overhead `exec`**: Unix `exec`로 원래 CLI 프로세스를 그대로 대체하므로 TTY·시그널·인자 전달에 지연이나 왜곡이 없습니다.
- **로컬 전용 세션 레지스트리**: 세션 메타데이터는 `~/.moru/sessions/*.json`(권한 `0600`)에 원자적으로 저장되며 `moru status`와 `moru doctor`가 로컬에서 조회합니다.
