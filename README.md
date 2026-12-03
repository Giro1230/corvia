# Corvia

이미 쓰고 있는 AI CLI(**Claude Code · Codex · Antigravity**)를 하나의 팀으로 묶어,
역할 · 페르소나 · 스킬을 주고 일을 나눠 맡기는 셀프호스팅 웹 서비스.

```
[브라우저] ⇄ [corvia server + Postgres]  ⇄ WebSocket ⇄  [내 PC: corvia runner → claude / codex / agy]
```

- **API 키가 필요 없습니다.** 러너가 내 PC에서 내 로그인 그대로 CLI를 실행합니다.
- **에이전트마다 다른 CLI · 모델**을 섞을 수 있습니다. 예: 팀장은 claude, 리서처는 agy, 리뷰어는 codex.
- 누가 어떤 설정으로 무엇을 했는지 **단계별로 기록**됩니다.

> 개발 중(MVP)입니다. 진행 상황과 설계는 [PLAN.md](PLAN.md)에 있습니다.

## 빠른 시작

### 준비물
- [Docker](https://docs.docker.com/get-docker/) — 서버와 DB 실행
- [Rust](https://rustup.rs) — 러너(`corvia`) 설치
- AI CLI 하나 이상, 로그인된 상태: `claude`, `codex`, `agy`

### 1. 서버 실행

```bash
docker compose up -d
```

첫 실행 때 서버 로그에 일회용 설정 주소가 찍힙니다.

```bash
docker compose logs server | grep setup
```

```
first-run setup: open /?setup=5af8… on this server
```

`http://localhost:3000/?setup=…` 를 열어 관리자 계정과 워크스페이스를 만듭니다.
이 토큰이 없으면 아무도 관리자를 만들 수 없습니다.

### 2. 러너 설치 · 연결 (AI CLI가 있는 PC에서)

```bash
cargo install --path crates/corvia
```

웹의 **설정 → + 러너 연결**을 누르면 나오는 명령을 그대로 실행합니다.

```bash
corvia runner login http://localhost:3000 ABCD-EFGH
corvia runner
```

`corvia runner`를 켜 두는 동안 이 PC가 작업을 받습니다. 설정 화면에서 "연결됨"과 CLI 목록이 보이면 성공입니다.

### 3. 첫 작업

**작업** 화면에 할 일을 쓰고 **맡기기**(⌘↵).
팀장(orchestrator)이 계획을 세워 팀원에게 나누고, 단계별 결과가 실시간으로 표시됩니다.

## 인터넷 서버에 올리기 (팀이 같이 쓸 때)

서버는 `127.0.0.1:3000`(그 서버 안)에만 열립니다. 바깥에서는 HTTPS 프록시를 거쳐서만 들어오게 합니다.
아래는 도메인 `corvia.example.com`을 서버 IP에 연결해 둔 리눅스 서버 기준입니다.

**1. 처음 켜기 전에** 저장소 폴더에 `.env`를 만듭니다. DB 비밀번호는 DB를 처음 만들 때만 정해지니 꼭 먼저 바꿉니다.

```bash
cat > .env <<'EOF'
POSTGRES_PASSWORD=길고-아무도-모르는-값
CORVIA_COOKIE_SECURE=true
EOF
docker compose up -d
docker compose logs server | grep setup
```

**2. HTTPS 프록시**로 [Caddy](https://caddyserver.com/docs/install)를 씁니다. 인증서를 자동으로 받고, 러너가 쓰는 WebSocket도 그대로 넘겨 줍니다. `/etc/caddy/Caddyfile`:

```
corvia.example.com {
    reverse_proxy 127.0.0.1:3000
}
```

```bash
sudo systemctl reload caddy
```

`https://corvia.example.com/?setup=…`로 관리자를 만들고, 설정 화면에서 팀원을 초대합니다.

**3. 러너**는 각자 PC에서 `https://` 주소로 짝짓습니다. 연결은 자동으로 암호화됩니다(`wss://`).

```bash
corvia runner login https://corvia.example.com ABCD-EFGH
```

**지켜야 할 것**
- 방화벽은 80 · 443만 엽니다. 3000(서버)과 5433(DB)은 이 서버 안에서만 열려 있어야 합니다.
- `CORVIA_COOKIE_SECURE=true`가 없으면 로그인 쿠키가 HTTP로도 오갑니다. HTTPS 뒤에서는 반드시 켭니다.
- 백업: `docker compose exec db pg_dump -U corvia corvia > corvia-$(date +%F).sql`
- 업데이트: `git pull && docker compose up -d --build`. DB 변경은 서버가 시작할 때 자동으로 적용됩니다.

## 코드 고치게 하기 (프로젝트)

에이전트가 실제 파일을 수정하게 하려면, 러너 PC에서 git 저장소를 등록하고 러너를 다시 켭니다.

```bash
corvia runner project add ~/code/my-app
corvia runner
```

작업을 맡길 때 프로젝트를 고르면 다음 순서로 진행됩니다.

1. 러너가 `corvia/<id>` 브랜치로 별도 worktree를 만들어, 에이전트가 **그 안에서만** 파일을 고칩니다. 내 작업 폴더는 그대로입니다.
2. 끝나면 변경이 커밋되고, 웹에 diff가 **확인 대기**로 뜹니다.
3. **반영**하면 원래 브랜치에 merge, **버리기**하면 브랜치를 삭제합니다.
   반영은 저장소가 원래 브랜치에 있고 커밋하지 않은 변경이 없을 때만 됩니다.

등록하지 않은 폴더는 서버가 요청해도 러너가 건드리지 않습니다.

## 오피스 (여러 팀)

**팀** 화면 위에서 오피스를 고르거나 새로 만듭니다.

- 프리셋: **개발**(코드 수정 · 리뷰), **문서**(회의록 · 보고서), **리서치**(자료 비교 · 근거 정리)
- 지금 오피스를 복제하거나, orchestrator만 있는 빈 오피스에서 시작할 수도 있습니다.
- **내보내기**로 팀 구성과 팀이 쓰는 스킬을 `.corvia.json` 파일 하나로 받고, 다른 워크스페이스에서 **가져오기**로 그대로 쓸 수 있습니다.

작업 화면에서 어느 오피스에 맡길지 고릅니다. **오피스** 화면에서는 누가 지금 일하고 있는지 볼 수 있습니다. 일하는 팀원의 책상 스탠드가 켜지고, 옆에 지금 하는 일이 표시됩니다.

## 팀 바꾸기

**팀** 화면에서 에이전트마다 바꿀 수 있습니다.

| 항목 | 설명 |
|---|---|
| CLI | `claude` · `codex` · `agy` |
| 모델 | 비우면 CLI 기본값. 예: `opus`, `gpt-6` |
| 페르소나 | 역할 · 말투 · 규칙 |
| 스킬 | 스킬 문서를 프롬프트에 붙임 — **스킬** 화면에서 작성하거나 GitHub에서 가져온 워크스페이스 스킬(모든 러너에서 사용), 또는 러너에 설치된 `SKILL.md` |
| 설명 | 팀장이 일을 나눌 때 보는 한 줄 |

바꾼 설정은 **다음 작업부터** 적용되고, 지난 작업에는 실행 당시 설정이 그대로 남습니다.
러너에 없는 CLI를 쓰는 에이전트는 그 작업에서 빠집니다(작업 화면에 표시).

## 서버 없이 한 번만 돌려 보기

```bash
cargo run -- runner --local "Rust로 섭씨를 화씨로 바꾸는 함수를 짜고 리뷰해줘"
```

`agents/*.md` · `skills/*.md` 파일로 팀을 정의합니다. 설치된 CLI와 스킬 확인:

```bash
cargo run -- runner --scan
```

## 설정 (환경 변수)

| 변수 | 기본값 | 설명 |
|---|---|---|
| `DATABASE_URL` | (필수) | Postgres 연결 문자열 |
| `CORVIA_ADDR` | `127.0.0.1:3000` | 서버 주소 (Docker에서는 `0.0.0.0:3000`) |
| `CORVIA_WEB_DIR` | `web/dist` | 웹 빌드 폴더 |
| `CORVIA_COOKIE_SECURE` | `false` | HTTPS 뒤에서는 `true` ([서버에 올리기](#인터넷-서버에-올리기-팀이-같이-쓸-때)) |
| `CORVIA_SETUP_TOKEN` | 무작위 | 첫 설정 토큰을 직접 지정 |
| `CORVIA_GITHUB_TOKEN` | (없음) | 스킬 화면의 GitHub 검색에 쓰는 토큰(공개 저장소만 읽는 fine-grained 토큰 권장. 비공개 저장소는 결과에서 빼지만 권한을 줄 필요가 없음). 있으면 SKILL.md 파일을 바로 찾고, 없으면 저장소로 찾음(요청 한도가 낮음) |
| `POSTGRES_PASSWORD` | `corvia` | docker compose의 DB 비밀번호 |
| `CORVIA_DB_PORT` | `5433` | docker compose DB의 로컬 포트 |
| `CORVIA_RUNNER_CONFIG` | `~/.config/corvia/runner.json` | 러너 토큰 파일 (러너를 여러 개 돌릴 때) |

## 개발

```bash
docker compose up -d db
DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia cargo run -- server
cd web && npm install && npm run dev   # http://localhost:5173, /api는 :3000으로 프록시
```

웹은 React + Vite + TypeScript에 Tailwind CSS v4, shadcn/ui(Radix), React Router, TanStack Query를 씁니다.

- 화면은 `web/src/features/<화면>/`에 있고, 각 폴더의 `api.ts`가 그 화면의 데이터 훅입니다.
- 서버 데이터는 `useApi(경로)`로 읽고 `useSend`로 바꿉니다. 쿼리 키는 API 경로라서, 경로를 무효화하면 그 아래 데이터가 모두 새로 고쳐집니다.
- 공용 부품은 `components/`, shadcn 컴포넌트는 `components/ui/`(`npx shadcn add <이름>`으로 추가), 색 · 글꼴 토큰은 `src/styles.css`에 있습니다.

구조는 [PLAN.md 4.8](PLAN.md#48-웹-아키텍처-2026-12-02-재구성), 디자인 기준은 [DESIGN.md](DESIGN.md)에 정리되어 있습니다.

테스트 (Postgres 필요):

```bash
DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia cargo test
```

| 폴더 | 내용 | 라이선스 |
|---|---|---|
| `crates/core` | 에이전트 파일 · 프롬프트 · 서버↔러너 프로토콜 | MIT |
| `crates/runner` | CLI 실행 · 스캔 · 서버 연결 | MIT |
| `crates/server` | API · 인증 · 러너 허브 · 작업 큐 | AGPL-3.0 |
| `crates/corvia` | `corvia server` / `corvia runner` 실행 파일 | AGPL-3.0 |
| `web` | React 웹 (`app/` 라우터 · 레이아웃, `features/` 화면, `components/` 공용 UI, `lib/` API · 쿼리) | AGPL-3.0 |
| `web/public/office` | 오피스 픽셀아트 방 배경 · 아틀라스 (직접 생성, 원본 `art/source`, 도구 `tools/art`, [DESIGN.md](DESIGN.md)) | AGPL-3.0 |
| `web/public/fonts/Galmuri11-Bold.woff2` | 오피스 장면 글꼴 Galmuri11 (Lee Minseo, [quiple/galmuri](https://github.com/quiple/galmuri), 라이선스 `web/public/fonts/Galmuri-OFL.txt`) | OFL-1.1 |

각 AI CLI는 **본인 계정으로, 본인 PC에서** 실행됩니다. 사용 전에 각 서비스의 이용약관을 확인하세요.
