# moru (`moru-cli`)

**Zero-footprint Rust launcher** for **Claude Code**, **Codex CLI**, **Gemini CLI**, **Antigravity (AGY)**, and **Grok Build** with bridge-first Moru Core detection, optional git worktree isolation, and local session tracking.

대상 저장소의 `AGENTS.md`를 한 줄도 수정하지 않고, 평소 쓰던 터미널에서 `moru claude` / `moru codex` / `moru gemini` / `moru agy` / `moru grok` 한 줄로 실행합니다. 세션 정보는 `~/.moru/sessions/` 로컬 레지스트리에만 기록되며(`moru status` / `moru doctor`가 조회), 외부 앱이나 서버에 의존하지 않고 단독 동작합니다.

## 설치

### 현재 지원: 소스에서 설치

```bash
./scripts/install.sh --from-source
```

또는 직접 빌드 후 복사할 수 있습니다:

```bash
cargo build --release
mkdir -p ~/.moru/bin
cp target/release/moru ~/.moru/bin/moru
```

`~/.moru/bin`이 `PATH`에 없으면 셸 설정에 직접 추가하세요(설치 스크립트는 셸 rc 파일을 수정하지 않습니다):

```bash
export PATH="$HOME/.moru/bin:$PATH"
```

### 첫 릴리스 이후 예정

Homebrew (`taehwandev/homebrew-tap`) 및 GitHub Releases 원라인 설치는 첫 정식 CalVer 릴리스(예: `26.50.0`) 배포 이후 제공됩니다.

## 사용법

```bash
# 런타임 실행 (글로벌 브리지 감지 -> 있으면 중복 주입 없이 실행, 없으면 하네스 주입)
moru claude
moru codex
moru gemini
moru agy
moru grok

# 별도 git worktree 자동 생성 후 실행 (--project도 worktree 경로를 사용)
moru claude --worktree feat-login

# 글로벌 브리지가 있어도 런타임 하네스 주입을 강제
moru claude --harness

# 하네스 주입 없이 순정 실행
moru codex --no-harness

# 실행될 명령어·인자·하네스 모드(bridge/injected/raw)만 미리 확인
moru claude --dry-run

# 현재 실행 중인 로컬 세션 확인 (--all 로 종료된 세션 포함)
moru status
moru status --all

# 환경 점검 (moru PATH, 5개 런타임 및 글로벌 브리지 상태, moru-core, moru-hook, git)
moru doctor
```

## 설계 원칙

- **Bridge-first (중복 주입 방지)**: 각 런타임의 글로벌 지침 파일(`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md` 또는 `$CODEX_HOME/AGENTS.md`, `~/.gemini/GEMINI.md`, `~/.grok/rules/*.md`)에 `Moru Core Runtime Bridge` 섹션이 이미 있으면 하네스 플래그 없이 실행합니다(`bridge`). 브리지가 없을 때만 런타임별 플래그를 주입합니다(`injected`). `--harness`로 강제 주입하거나 `--no-harness`로 순정 실행(`raw`)할 수 있습니다.
- **Zero-footprint**: 대상 저장소에 Moru 블록을 커밋하지 않습니다. 브리지가 없는 경우에만 `claude --append-system-prompt`, `codex -c developer_instructions=...`, `grok --rules`로 지침을 전달하며, 지침 플래그가 없는 `agy` / `gemini`는 `~/.gemini/GEMINI.md` 브리지에 의존하고 폴백 시 각각 `--add-dir` / `--include-directories`로 Moru Core 경로만 연결합니다.
- **Zero-overhead `exec`**: Unix `exec`로 원래 CLI 프로세스를 그대로 대체하므로 TTY·시그널·인자 전달에 지연이나 왜곡이 없습니다.
- **Local-only session registry**: 세션 메타데이터는 `~/.moru/sessions/*.json`(권한 `0600`)에 원자적으로 저장되는 로컬 전용 레지스트리입니다.
