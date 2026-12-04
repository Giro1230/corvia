<p align="center">
  <img src="web/public/favicon.svg" width="88" height="88" alt="">
</p>

<h1 align="center">Corvia</h1>

<p align="center">
  이미 쓰고 있는 AI CLI — <b>Claude Code · Codex · Antigravity</b> — 를 한 팀으로.<br>
  역할 · 페르소나 · 스킬을 주고, 일을 나눠 맡기고, 내 PC에서 돌립니다.
</p>

<p align="center">
  <a href="LICENSE-AGPL"><img src="https://img.shields.io/badge/server-AGPL--3.0-7dd3b0" alt="server AGPL-3.0"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/runner-MIT-7dd3b0" alt="runner MIT"></a>
  <img src="https://img.shields.io/badge/self--hosted-Docker-2c3a45" alt="self-hosted">
  <img src="https://img.shields.io/badge/UI-EN%20·%20KO%20·%20JA-f2c66d" alt="EN · KO · JA">
</p>

<p align="center">
  <a href="README.md">English</a> · <b>한국어</b> · <a href="README.ja.md">日本語</a>
</p>

<p align="center">
  <img src="docs/office.gif" width="760" alt="작업 하나를 처리하는 Corvia 오피스: 오케스트레이터가 원탁에서 계획을 세우고, 리서처·코더·리뷰어가 차례로 책상에 가서 일하며 옆 패널에 하는 일이 나옵니다">
</p>

## 왜 Corvia인가

- **API 키가 필요 없습니다.** 러너가 내 PC에서, 내가 이미 로그인한 CLI를 그대로 실행합니다.
- **팀원마다 다른 CLI · 모델.** 팀장은 claude, 리서처는 agy, 리뷰어는 codex처럼 섞을 수 있습니다.
- **팀장이 일을 나눕니다.** 작업을 하나 맡기면 orchestrator가 계획을 세우고, 팀원이 차례로 처리하고, 리뷰어가 통과시킬 때까지 고칩니다.
- **코드는 따로 고칩니다.** 저장소는 별도 worktree · 브랜치에서만 고쳐지고, 내가 diff를 보고 반영 · 버리기 · PR을 고릅니다.
- **모두 기록됩니다.** 누가 어떤 CLI · 모델 · 페르소나 · 스킬로 무엇을 했는지 단계별로 남습니다.
- **팀으로 씁니다.** 초대 링크, 소유자 · 멤버 역할, 변경 기록, 한국어 · 영어 · 일본어 화면.

## 어떻게 돌아가나

```mermaid
flowchart LR
  B[브라우저] <--> S[corvia server<br>+ Postgres]
  S <-- WebSocket --> R1[내 PC<br>corvia runner]
  S <-- WebSocket --> R2[팀원 PC<br>corvia runner]
  R1 --> C1[claude · codex · agy]
  R2 --> C2[claude · codex · agy]
```

서버는 계획 · 상태 · 기록만 맡습니다. CLI는 언제나 **각자의 PC에서, 각자의 계정으로** 실행됩니다.

## 빠른 시작

**준비물**: [Docker](https://docs.docker.com/get-docker/), 로그인된 AI CLI 하나 이상(`claude` · `codex` · `agy`)

**1. 서버**

```bash
git clone https://github.com/Giro1230/corvia.git && cd corvia
cp .env.example .env          # DB 비밀번호부터 바꾸세요
docker compose up -d
docker compose logs server | grep setup
```

로그의 `first-run setup: open /?setup=…`을 `http://localhost:3000/?setup=…`로 열어 관리자와 워크스페이스를 만듭니다. 이 일회용 토큰이 없으면 누구도 관리자를 만들 수 없습니다.

**2. 러너** (AI CLI가 있는 PC에서)

```bash
curl -fsSL https://raw.githubusercontent.com/Giro1230/corvia/main/install.sh | sh   # macOS · Linux, 소스에서: cargo install --path crates/corvia
corvia runner login http://localhost:3000 ABCD-EFGH   # 설정 → + 러너 연결에 나오는 명령
corvia runner install    # 백그라운드에서 실행, 재부팅 후에도 자동으로
```

설정 화면에 "연결됨"과 CLI 목록이 보이면 준비 끝입니다. `corvia runner status`로 실행 중인지와 최근 로그를 보고, `corvia runner uninstall`로 멈춥니다. 터미널에서 직접 돌리려면 `corvia runner`.

**3. 첫 작업**

**작업** 화면에 할 일을 쓰고 **맡기기**(⌘↵). 단계별 결과가 실시간으로 올라오고, **오피스**에서는 누가 일하는지 보입니다.

## 쓰는 법

<details>
<summary><b>코드 고치게 하기 (프로젝트)</b></summary>

러너 PC에서 git 저장소를 등록합니다. 백그라운드로 설치한 러너는 알아서 다시 시작해 서버에 알립니다.

```bash
corvia runner project add ~/code/my-app
```

작업을 맡길 때 프로젝트를 고르면:

1. 러너가 `corvia/<id>` 브랜치로 별도 worktree를 만들고, 에이전트는 **그 안에서만** 고칩니다. 내 작업 폴더는 그대로입니다.
2. 끝나면 변경이 커밋되고 웹에 diff가 **확인 대기**로 뜹니다.
3. **반영**(원래 브랜치에 merge) · **버리기**(브랜치 삭제) · **PR 만들기** 중에서 고릅니다.

등록하지 않은 폴더는 서버가 요청해도 러너가 건드리지 않습니다.
</details>

<details>
<summary><b>오피스 (여러 팀)</b></summary>

**팀** 화면 위에서 오피스를 고르거나 만듭니다.

- 프리셋: **개발**(코드 수정 · 리뷰), **문서**(회의록 · 보고서), **리서치**(자료 비교 · 근거 정리)
- 지금 오피스 복제, 또는 orchestrator만 있는 빈 오피스
- **내보내기**로 팀과 팀이 쓰는 스킬을 `.corvia.json` 하나로 받고, 다른 워크스페이스에서 **가져오기**
</details>

<details>
<summary><b>팀원 바꾸기</b></summary>

| 항목 | 설명 |
|---|---|
| CLI | `claude` · `codex` · `agy` |
| 모델 | 비우면 CLI 기본값. 예: `opus`, `gpt-6` |
| 페르소나 | 역할 · 말투 · 규칙 |
| 스킬 | **스킬** 화면에서 쓰거나 GitHub에서 가져온 워크스페이스 스킬, 또는 러너에 설치된 `SKILL.md` |
| 캐릭터 | 오피스에서 돌아다니는 모습 |

바꾼 설정은 **다음 작업부터** 적용되고, 지난 작업에는 그때 설정이 그대로 남습니다.
</details>

<details>
<summary><b>서버 없이 한 번만 돌려 보기</b></summary>

```bash
corvia runner --local "Rust로 섭씨를 화씨로 바꾸는 함수를 짜고 리뷰해줘"
corvia runner --scan     # 설치된 CLI와 스킬 확인
```

클론한 `corvia` 폴더에서 실행하세요. 팀은 그 폴더의 `agents/*.md` · `skills/*.md` 파일에서 읽습니다.
</details>

## 인터넷 서버에 올리기

서버는 `127.0.0.1:3000`에만 열리고, 바깥에서는 HTTPS 프록시를 거쳐 들어옵니다. 도메인 `corvia.example.com`을 서버에 연결해 둔 리눅스 기준입니다.

**1.** `.env`에서 `POSTGRES_PASSWORD`를 정하고(처음 켜기 전에!) `CORVIA_COOKIE_SECURE=true`로 바꾼 뒤 `docker compose up -d`.

**2.** [Caddy](https://caddyserver.com/docs/install)로 HTTPS를 붙입니다. 인증서와 WebSocket을 알아서 처리합니다. `/etc/caddy/Caddyfile`:

```
corvia.example.com {
    reverse_proxy 127.0.0.1:3000
}
```

**3.** 러너는 `https://` 주소로 짝짓습니다(연결은 자동으로 `wss://`).

```bash
corvia runner login https://corvia.example.com ABCD-EFGH
```

- 방화벽은 80 · 443만 엽니다. 3000(서버) · 5433(DB)은 서버 안에서만.
- 백업: `docker compose exec db pg_dump -U corvia corvia > corvia-$(date +%F).sql`
- 업데이트: `git pull && docker compose up -d --build` (DB 변경은 시작할 때 자동 적용)

## 설정

모든 값은 [`.env.example`](.env.example)에 설명과 함께 있습니다.

| 변수 | 기본값 | 설명 |
|---|---|---|
| `POSTGRES_PASSWORD` | `corvia` | DB 비밀번호. 처음 켜기 전에 바꿉니다 |
| `CORVIA_COOKIE_SECURE` | `false` | HTTPS 뒤에서는 `true` |
| `CORVIA_GITHUB_TOKEN` | (없음) | 스킬 화면 검색(skills.sh, 안 되면 GitHub)의 GitHub 요청 한도를 늘림. 공개 저장소만 읽는 fine-grained 토큰 권장 |
| `CORVIA_SETUP_TOKEN` | 무작위 | 첫 설정 토큰을 직접 지정 |
| `CORVIA_DB_PORT` | `5433` | DB의 로컬 포트 |
| `CORVIA_ADDR` | `127.0.0.1:3000` | 서버 주소 (Docker에서는 `0.0.0.0:3000`) |
| `CORVIA_WEB_DIR` | `web/dist` | 웹 빌드 폴더 |
| `CORVIA_RUNNER_CONFIG` | `~/.config/corvia/runner.json` | 러너 토큰 파일 (한 PC에서 러너 여럿) |

## 개발

```bash
docker compose up -d db
DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia cargo run -- server
cd web && npm install && npm run dev      # http://localhost:5173, /api는 :3000으로
DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia cargo test
```

- 웹: React + Vite + TypeScript, Tailwind CSS v4, shadcn/ui, React Router, TanStack Query. 화면은 `web/src/features/<화면>/`.
- 언어팩: 화면마다 `texts.ts`에 한국어 · 영어 · 일본어를 함께 둡니다(`web/src/lib/i18n.ts`). 서버 메시지는 `tr!`(`crates/server/src/i18n.rs`).
- 설계는 [PLAN.md](PLAN.md), 디자인 기준과 픽셀아트 만드는 법은 [DESIGN.md](DESIGN.md).

| 폴더 | 내용 | 라이선스 |
|---|---|---|
| `crates/core` | 에이전트 파일 · 프롬프트 · 서버↔러너 프로토콜 | MIT |
| `crates/runner` | CLI 실행 · 스캔 · 서버 연결 | MIT |
| `crates/server` | API · 인증 · 러너 허브 · 작업 큐 | AGPL-3.0 |
| `crates/corvia` | `corvia server` / `corvia runner` 실행 파일 | AGPL-3.0 |
| `web` | React 웹 | AGPL-3.0 |
| `web/public/office`, `art/` | 오피스 픽셀아트 (직접 생성, 도구 `tools/art`) | AGPL-3.0 |
| `web/public/fonts/Galmuri11-Bold.woff2` | Galmuri11 (Lee Minseo, [quiple/galmuri](https://github.com/quiple/galmuri)) | OFL-1.1 |

## 보안 · 약관

- 취약점은 공개 이슈 대신 [SECURITY.md](SECURITY.md)의 경로로 알려 주세요.
- 각 AI CLI는 **본인 계정으로, 본인 PC에서** 실행됩니다. 사용 전에 각 서비스의 이용약관을 확인하세요.
