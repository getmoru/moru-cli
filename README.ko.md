# moru (`moru-cli`)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

**Claude Code**, **Codex CLI**, **Antigravity (Google)**, **Grok Build**를 위한 **Zero-footprint Rust 런처**입니다. 바이너리 하나를 설치하고 `moru setup`을 한 번 실행한 뒤 `moru`만 입력하면, 대상 저장소의 `AGENTS.md`나 전역 에이전트 설정 파일을 건드리지 않고 Moru Core 규칙과 워크플로가 실행 시점에 자동으로 주입됩니다.

## 지원 런타임

전체 이름과 2글자 별칭 모두 동일하게 사용할 수 있습니다 (`moru <이름|별칭>`, `moru run <이름|별칭>`, `moru setup --runtime <이름|별칭>`):

| 이름 | 별칭 | 표시 이름 | 바이너리 | 하네스 주입 방식 |
| --- | --- | --- | --- | --- |
| `claude` | `cc` | Claude Code | `claude` | `--append-system-prompt + --add-dir` |
| `codex` | `cx` | Codex CLI | `codex` | `-c developer_instructions + --add-dir` |
| `agy` | `ag` | Antigravity (Google) | `agy` | `--add-dir + -i (or prepend prompt flag)` |
| `grok` | `gk` | Grok Build | `grok` | `--rules` |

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

> Homebrew (`brew install taehwandev/tap/moru`) 및 GitHub Releases 원라인 설치 스크립트(`scripts/install.sh`)로 CalVer 릴리스(`YY.WW.N`)를 바로 설치할 수 있습니다.

### 2. `moru setup` 실행

```bash
# 대화형: 기본 런타임 선택 및 필요 시 ~/.moru/core에 Moru Core 클론
moru setup

# 비대화형: 기본 런타임을 ~/.moru/cli.toml (0600)에 저장
moru setup --runtime codex
moru setup --runtime cx
```

`MORU_CORE_ROOT`, `~/.moru/moru-root`, `~/.moru/core` 중 어느 것도 없으면 대화형 `moru setup`이 사용자 확인 후 공개 `moru-core` 저장소를 `~/.moru/core`에 클론할지 안내합니다.

### 3. `moru`로 실행

```bash
# 기본 런타임 실행 (미설정 시 claude, codex, agy, grok 중 첫 번째 설치 런타임 사용)
moru

# 특정 런타임 지정 실행 (전체 이름 또는 2글자 별칭)
moru claude   # 또는: moru cc / moru run cc
moru codex    # 또는: moru cx / moru run cx
moru agy      # 또는: moru ag / moru run ag
moru grok     # 또는: moru gk / moru run gk

# 별도 linked git worktree 생성/재사용 (--project도 worktree 경로 사용)
moru --worktree feat-login
moru cc --worktree feat-login

# Moru Core 하네스 주입 없이 순정 실행
moru cx --no-harness

# 실제 실행 없이 명령어·하네스 모드·경로 미리 확인
moru claude --dry-run
moru ag --dry-run -- -p "이 변경사항 리뷰해줘"
```

## 관리 명령어

```bash
# moru가 소유한 ~/.moru/core 클론을 `git pull --ff-only`로 업데이트 (외부 체크아웃은 건드리지 않음)
moru update

# 현재 실행 중인 로컬 세션 확인 (--all로 종료된 세션 포함)
moru status
moru status --all

# PATH, 기본 런타임, moru-core, moru-hook, git, 모든 지원 런타임 점검
moru doctor

# 지원 런타임 단일 기준 목록 출력 (표 또는 JSON)
moru runtimes
moru runtimes --json
```

### `moru runtimes --json` 스키마 (`"schema": 1`)

`moru runtimes --json`은 `src/agent.rs`의 단일 런타임 테이블을 그대로 출력하여 Moru 앱, `moru-control`, `getmoru.com`이 이름을 중복 복사하지 않고 같은 기준을 읽을 수 있게 합니다:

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

- `schema`: 정수 스키마 버전 (`1`).
- `runtimes[]`: 지원 런타임 목록 (`id`, `aliases`, `displayName`, `binary`, `injection`, `PATH`에서 찾은 절대 경로 또는 `null`인 `installed`).

## 설계 원칙

- **기본 항상 주입(Always-inject zero-footprint)**: `moru`가 Moru 지침의 단일 출처입니다. 대상 저장소의 `AGENTS.md`를 수정하거나 전역 브리지 파일(`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, `agy`용 `~/.gemini/GEMINI.md`, `~/.grok/rules/*`)을 설치하지 않아도 기본 실행 시 하네스가 주입됩니다.
  - `claude` (`cc`): `--append-system-prompt <harness> --add-dir <moru-core>`
  - `codex` (`cx`): `-c developer_instructions=... --add-dir <moru-core>` (`resume`에는 `--add-dir`를 붙이지 않음: Codex는 세션을 시작할 때의 작업 폴더로만 이어서 엶)
  - `agy` (`ag`): `--add-dir <moru-core>` + `-i <harness>` (사용자 `-p`/`--print`/`-i`/`--prompt-interactive`/`--prompt`가 있으면 앞에 결합)
  - `grok` (`gk`): `--rules <harness>` (Grok Build가 거부하는 `--add-dir`은 전달하지 않으며, Moru Core 절대 경로를 프롬프트에 포함)
- **전역 브리지 감지(안내 전용)**: `moru doctor`와 `--dry-run`은 기존 전역 브리지(`Moru Core Runtime Bridge`)가 남아 있을 경우 지침이 두 번 전달된다는 경고만 표시하며, 해당 파일을 절대 수정하지 않습니다.
- **Zero-overhead `exec`**: Unix `exec`로 원래 CLI 프로세스를 그대로 대체하므로 TTY·시그널·인자 전달에 지연이나 왜곡이 없습니다.
- **로컬 전용 세션 레지스트리**: 세션 메타데이터는 `~/.moru/sessions/*.json`(권한 `0600`)에 원자적으로 저장되며 `moru status`와 `moru doctor`가 로컬에서 조회합니다.
