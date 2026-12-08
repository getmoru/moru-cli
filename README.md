# moru (`moru-cli`)

**Zero-footprint Rust launcher** for **Claude Code**, **Codex CLI**, **Grok Build**, and **Antigravity (AGY)** with runtime Moru Core harness injection, optional git worktree isolation, and local session tracking.

대상 저장소의 `AGENTS.md`를 한 줄도 수정하지 않고, 평소 쓰던 터미널에서 `moru claude` / `moru codex` / `moru grok` / `moru agy` 한 줄로 실행합니다. Moru 앱이 꺼져 있어도 100% 독립 동작하며, 켜져 있으면 `~/.moru/sessions/` 로컬 세션 레지스트리를 통해 자동으로 연결됩니다.

## 설치

### Homebrew (macOS / Linux)
```bash
brew install taehwandev/tap/moru
```

### 원라인 설치 스크립트 (GitHub Releases)
```bash
curl -fsSL https://raw.githubusercontent.com/taehwandev/moru-cli/main/scripts/install.sh | sh
```

### 소스에서 로컬 빌드
```bash
cargo build --release
cp target/release/moru ~/.local/bin/moru
```

## 사용법

```bash
# Claude Code 실행 (Zero-footprint 하네스 자동 주입 + 세션 등록)
moru claude

# Codex CLI 실행
moru codex

# Grok Build 실행
moru grok

# Antigravity (AGY) 대화형 실행
moru agy

# 별도 git worktree 자동 생성 후 실행
moru claude --worktree feat-login

# 하네스 주입 없이 순정 실행
moru codex --no-harness

# 실행될 명령어·인자만 미리 확인
moru claude --dry-run

# 현재 실행 중인 로컬 세션 확인 (--all 로 종료된 세션 포함)
moru status
moru status --all

# 환경 점검 (moru-core, moru-hook, git, 설치된 CLI)
moru doctor
```

## 설계 원칙

- **Zero-footprint**: 실행 시점에 각 CLI의 공식 지침 주입 플래그(`claude --append-system-prompt`, `codex -c developer_instructions=...`, `grok --rules`)로 하네스 방침을 전달합니다. 대상 repo에 Moru 블록을 커밋할 필요가 없습니다.
- **Zero-overhead `exec`**: Unix `exec`로 원래 CLI 프로세스를 그대로 대체하므로 TTY·시그널·인자 전달에 지연이나 왜곡이 없습니다.
- **Local-first**: 외부 서버나 Moru 앱 없이도 단독 동작하며, 세션 정보는 `~/.moru/sessions/*.json`(권한 `0600`)에 원자적으로 기록됩니다.
