# Crew — 오픈 소스 AI 에이전트 팀 기획서

> 가칭 "Crew". 이름·캐릭터·비주얼은 자체 제작한다 (참고 제품의 시각 요소를 복제하지 않는다).
> 참고 제품 화면 분석: [reference/README.md](reference/README.md) (내부용, 공개 저장소 제외)
> **방향: 오픈 소스로 공개하고, 셀프호스팅으로 먼저 완성한다. 사업화(호스팅 유료화)는 반응을 보고 나중에 판단한다.**

## 1. 한 줄 정의

**내가 이미 쓰는 AI CLI(Claude Code · Codex · Antigravity)를 하나의 팀으로 묶어, 역할 · 페르소나 · 스킬을 주고 일을 나눠 맡기는 오픈 소스 웹 서비스.**

### 누구를 위한가
- 여러 AI 구독을 이미 쓰는 개인 개발자 / 소규모 팀
- "설계는 A, 구현은 B, 리뷰는 C"처럼 모델별 강점을 섞고 싶은 사람

### 차별점
| | 일반 에이전트 도구 | Crew |
|---|---|---|
| 모델 | 한 회사 모델 | **에이전트마다 다른 CLI/모델 혼합** |
| 비용 | API 사용량 과금 | **사용자의 기존 구독 그대로** (API 키 불필요) |
| 스킬 | 도구 전용 형식 | **이미 설치된 CLI 스킬을 스캔해 재사용** |
| 가시성 | 로그 텍스트 | 누가 · 어떤 스킬로 · 무엇을 했는지 실시간 타임라인 |
| 소스 | 비공개 | **전부 공개** — 내 PC에서 코드를 실행하는 러너를 직접 확인 가능 |

### 오픈 소스 원칙
- 저장소 하나 (모노레포), 서버 · 러너 · 웹 모두 공개
- `docker compose up` 한 줄로 셀프호스팅
- 셀프호스팅 버전에 기능 제한 없음 (결제 · 한도 코드는 기본 꺼짐)
- 공개 시점: **MVP(Step 5) 직후**. 그 전까지는 비공개 저장소에서 개발

### 라이선스
| 대상 | 라이선스 | 이유 |
|---|---|---|
| 서버 (`src/server`, `web/`) | **AGPL-3.0** | 누군가 수정해서 호스팅하면 수정본도 공개해야 함 → 비공개 무임승차 방지 |
| 러너 · 공용 (`src/runner`, `src/core`) | **MIT** | 사용자 PC에 설치되는 부분은 제약 없이 쓰고 확인할 수 있게 |
| 스킬 라이브러리 | 재배포 안 함 | 원 저장소에서 설치하는 링크 방식. 각 스킬의 라이선스를 목록에 표시 |

> 러너를 MIT로 따로 쓰려면 서버와 러너를 별도 crate로 나눈다 (Cargo workspace: `crates/core`, `crates/runner`, `crates/server`).

---

## 2. 핵심 설계 결정: 클라우드 + 로컬 러너

SaaS지만 **AI CLI는 사용자 PC에서 실행**한다.

- CLI 구독 로그인은 사용자 개인 계정이다 → 우리 서버에서 대신 돌리면 안 된다 (약관 · 보안).
- 코드도 사용자 PC에 있다 → 소스를 서버로 올릴 필요가 없다.
- 그래서 사용자 PC에 **러너(runner)** 를 설치하고, 러너가 서버에 **바깥 방향으로** 연결해 작업을 받아 실행한다.

```
[브라우저] ⇄ [Crew 클라우드: 계획 · 상태 · 기록 · 결제]
                        ⇅ WebSocket (러너가 먼저 연결)
              [사용자 PC: crew runner → claude / codex / agy]
```

| 서버에 저장 | 서버에 저장하지 않음 |
|---|---|
| 계정, 워크스페이스, 에이전트 · 페르소나 설정 | CLI 로그인 토큰 |
| 작업, 단계별 결과 텍스트, diff 요약 | 소스 코드 전체 |
| 결제 · 사용량 | 로컬 파일 경로 밖의 데이터 |

### 배포 형태
| 형태 | 서버 위치 | 대상 | 시기 |
|---|---|---|---|
| **로컬 1인** | 내 PC (`crew server` + `crew runner` 동시 실행) | 개인 | MVP |
| **셀프호스팅** | 팀 서버 (`docker compose`) | 팀 | MVP 이후 |
| **호스팅 클라우드** | 우리가 운영 | 설치가 귀찮은 사람 | 반응 보고 결정 |

> 추가 옵션: 러너 없이 쓰고 싶은 사용자를 위한 **클라우드 러너 + BYOK(사용자 API 키)**.

---

## 3. 핵심 개념

| 개념 | 정의 |
|---|---|
| **Workspace** | 결제 · 멤버 단위 (개인 또는 팀) |
| **Runner** | 사용자 PC에서 도는 실행기. 워크스페이스에 페어링됨 |
| **Project** | 러너가 접근하는 로컬 저장소 폴더 |
| **Office** | 팀 템플릿 (개발 / 문서 / 리서치). 에이전트 묶음 + 기본 흐름 |
| **Agent** | CLI + 모델 + 페르소나 + 배정된 스킬 |
| **Skill** | 러너가 스캔한 로컬 CLI 스킬 또는 사용자가 작성한 지침 문서 |
| **Task** | 사용자가 맡긴 일 1건 (작업 보드의 카드) |
| **Run / Step** | Task 실행 1회와 그 안의 에이전트별 단계 |
| **Inbox item** | 사람의 판단이 필요한 것 (변경 승인, 질문, 실패) |

### 기본 개발 오피스 구성 (예시)

| 역할 | 기본 CLI | 하는 일 |
|---|---|---|
| 팀장 | claude | 작업 분해 · 분배 |
| 리서처 | agy | 웹 검색 · 자료 조사 |
| 설계 | claude | 구현 계획 |
| 개발 | codex | 코드 수정 |
| 리뷰 | claude | 버그 · 엣지 케이스 |
| 테스트 | codex | 테스트 작성 · 실행 |

---

## 4. 아키텍처

### 4.1 전체 구조 (모놀리식)

서버는 **Rust 바이너리 하나** (`crew server`)가 API · WebSocket 허브 · 작업 큐 · React 정적 파일을 모두 맡는다.
러너도 **같은 코드베이스의 같은 바이너리** (`crew runner`)로 배포한다.

```mermaid
flowchart LR
    B[브라우저<br/>React SPA]

    subgraph Cloud[Crew 클라우드 · 단일 바이너리 crew server]
        WEB[정적 파일<br/>rust-embed]
        API[REST API]
        AUTH[인증 · 세션<br/>GitHub/Google OAuth]
        HUB[실시간 허브<br/>브라우저 SSE · 러너 WS]
        ORC[오케스트레이터<br/>계획 · 상태 머신]
        Q[작업 큐<br/>Postgres SKIP LOCKED]
        BILL[결제 · 한도<br/>Stripe 웹훅]
        API --> ORC --> Q
        Q --> HUB
        API --> AUTH
        API --> BILL
    end

    DB[(Postgres)]

    subgraph PC[사용자 PC · crew runner]
        CONN[WS 클라이언트<br/>러너 토큰]
        EXEC[실행기<br/>프로세스 · 타임아웃]
        WT[git worktree<br/>작업별 격리]
        SCAN[스캐너<br/>CLI 버전 · 스킬]
        CONN --> EXEC --> WT
        CONN --> SCAN
    end

    B -- HTTPS / SSE --> Cloud
    Cloud --- DB
    CONN -- WSS 바깥 방향 연결 --> HUB
    EXEC --> C1[claude]
    EXEC --> C2[codex]
    EXEC --> C3[agy]
```

### 4.2 작업 1건의 흐름

```mermaid
sequenceDiagram
    participant W as 브라우저
    participant S as 서버
    participant R as 러너 (사용자 PC)
    participant X as CLI들

    W->>S: POST /tasks {project, office, 내용}
    S->>S: Task 생성 · 큐에 등록
    S->>R: dispatch(run) via WS
    R->>R: git worktree 생성 (crew/task-123)
    R->>X: 팀장 CLI → 계획
    R-->>S: event: plan
    S-->>W: SSE: plan
    loop 각 단계
        R->>X: 페르소나 + 스킬 + 이전 결과 + 지시
        R-->>S: event: step_start / step_done
        S-->>W: SSE 중계 + DB 저장
    end
    R-->>S: event: done {diff 요약}
    S->>S: Inbox 항목 생성 (변경 승인 요청)
    W->>S: 승인
    S->>R: apply (브랜치 merge 또는 PR 생성)
    R-->>S: 반영 완료
```

### 4.3 Task 상태 머신

```
접수 → 계획 중 → 실행 중 → 확인 대기 → 반영 완료
                    ↓           ↓
                  실패        반려 → (재실행 | 종료)
```

### 4.4 데이터 모델 (Postgres)

```
users(id, email, name, created_at)
workspaces(id, name, plan, stripe_customer_id)
memberships(user_id, workspace_id, role)            -- owner | member
runners(id, workspace_id, name, token_hash, last_seen, cli_versions jsonb)
projects(id, workspace_id, runner_id, name, local_path)
offices(id, workspace_id, name, template)
agents(id, office_id, name, role, cli, model, effort, persona, avatar, version, updated_at)
agent_versions(agent_id, version, config jsonb, changed_by, changed_at)   -- 수정 이력 · 되돌리기
skills(id, workspace_id, runner_id, name, source, body, assignable)
agent_skills(agent_id, skill_id)
tasks(id, workspace_id, project_id, office_id, title, body, status, overrides jsonb, created_by)
runs(id, task_id, plan jsonb, status, started_at, finished_at)
steps(id, run_id, idx, agent_id, agent_version, agent_snapshot jsonb,     -- 실행 당시 설정 전체
      instruction, output, duration_ms, status)
inbox_items(id, workspace_id, task_id, kind, payload jsonb, resolved_at)
usage(workspace_id, month, runs, steps)
audit_log(id, workspace_id, actor, action, target, at)
```

### 4.4.1 에이전트 설정 저장 (모델 · 역할 · 페르소나 · 스킬)

**원칙 3가지**

1. **원본은 DB** — 웹에서 수정하면 `agents`에 저장. 여러 러너 · 멤버가 같은 설정을 공유
2. **실행 시점 스냅샷** — 작업을 실행할 때 그 순간의 설정을 `steps.agent_snapshot`에 통째로 복사.
   나중에 설정을 바꿔도 과거 기록은 "그때 어떤 CLI · 모델 · 페르소나 · 스킬로 돌았는지" 그대로 남음 → 비교 · 재현 가능.
   이미 큐에 들어간 작업은 **등록 당시 설정으로 계속 실행**
3. **원하는 설정 ≠ 실행 가능 여부** — DB에는 "원하는 것", 러너는 `hello`로 "가능한 것"(설치된 CLI · 모델 · 스킬)을 보고.
   서버가 dispatch 전에 대조하고, 안 맞으면 수신함에 "reviewer의 codex를 쓸 수 없음 → 다른 CLI로 실행?" 항목 생성

```mermaid
flowchart LR
    E[웹에서 수정] --> A[(agents<br/>현재 설정)]
    A -- 수정마다 1줄 --> V[(agent_versions<br/>이력 v1, v2, …)]
    A -- 작업 실행 시 복사 --> S[(steps.agent_snapshot)]
    R[러너 hello<br/>가능한 CLI · 모델] --> C{dispatch 전 대조}
    A --> C
    C -- OK --> S
    C -- 불일치 --> I[수신함]
```

**설정 적용 우선순위** (위가 이김)

| 순위 | 위치 | 시기 |
|---|---|---|
| 1 | 작업 생성 시 1회성 덮어쓰기 ("이번만 reviewer를 claude로") | R-2 ✅ (CLI · 모델) |
| 2 | 프로젝트 저장소의 `.crew/agents/*.md` | 필요해지면 |
| 3 | 워크스페이스 DB (`agents`) | **MVP** |
| 4 | 오피스 템플릿 기본값 (코드에 내장) | **MVP** |

**파일 형식 (내보내기 · 가져오기 · 프로젝트 덮어쓰기 공통)**
프로토타입의 `agents/*.md` 형식을 그대로 쓴다. 오피스 하나 = 폴더 하나.

```markdown
---
cli: codex
model: gpt-6
role: 리뷰
skills: review-checklist
---
너는 깐깐한 코드 리뷰어다. ...
```

### 4.5 디렉터리 구조

```
local-project/
├── Cargo.toml                # workspace
├── LICENSE-AGPL · LICENSE-MIT
├── README.md · CONTRIBUTING.md · SECURITY.md
├── docker-compose.yml        # server + postgres
├── Dockerfile
├── .github/workflows/        # CI · 릴리스
├── crates/
│   ├── crew/                 # 바이너리: `crew server` | `crew runner`
│   ├── core/       (MIT)     # 서버·러너 공용
│   │   ├── agent.rs          # 페르소나 · 스킬 → 프롬프트 조립
│   │   ├── plan.rs           # 팀장 출력 파싱
│   │   └── protocol.rs       # 서버↔러너 메시지 타입 (serde)
│   ├── runner/     (MIT)
│   │   ├── conn.rs           # WS 연결 · 재연결
│   │   ├── exec.rs           # CLI 실행 · 타임아웃 · stdin 프롬프트
│   │   ├── worktree.rs
│   │   └── scan.rs           # CLI 버전 · 설치된 스킬 탐색
│   └── server/     (AGPL)
│       ├── migrations/       # sqlx 마이그레이션
│       ├── api/              # REST 핸들러 (tasks, agents, runners, ...)
│       ├── auth.rs           # 로컬 로그인 · OAuth(선택)
│       ├── hub.rs            # 러너 WS · 브라우저 SSE
│       ├── orchestrator.rs   # 상태 머신 · 큐
│       ├── billing.rs        # 기본 꺼짐 (feature flag)
│       └── db.rs
└── web/            (AGPL)    # React + Vite + TS — 구조는 4.8
```

### 4.6 기술 스택

| 영역 | 선택 | 이유 |
|---|---|---|
| 서버 | axum + tokio | SSE · WebSocket 내장 |
| DB | Postgres + sqlx | 멀티 테넌트, 큐(SKIP LOCKED)까지 한 곳에서 처리 → Redis 불필요 |
| 인증 | 로컬 계정(argon2) + 쿠키 세션, GitHub OAuth는 선택 | 셀프호스팅은 외부 의존 없이 동작해야 함 |
| 결제 | Stripe (호스팅 버전에서만, 기본 꺼짐) | 사업화를 결정하면 켬 |
| 정적 파일 | rust-embed | 바이너리 하나에 웹까지 포함 |
| 프론트 | React + Vite + TS, React Router, TanStack Query | 요청사항 + 서버 상태 캐싱 |
| 러너 배포 | GitHub Releases + 설치 스크립트 / Homebrew | 단일 바이너리 |
| 서버 배포 | Docker 이미지 1개 + Postgres (`docker compose`) | 셀프호스팅 = 우리 배포 방식과 동일 |
| CI | GitHub Actions (fmt · clippy · test · web build) | 외부 기여 PR 검증 |

### 4.7 서버 ↔ 러너 프로토콜 (WS, JSON)

| 방향 | 메시지 |
|---|---|
| R→S | `hello {runner_token, version, clis[], skills[]}` |
| S→R | `dispatch {run_id, project_path, agents[], task}` |
| R→S | `event {run_id, kind: plan · step_start · step_done · error · done, data}` |
| S→R | `apply {run_id, mode: merge · pr}` / `cancel {run_id}` |
| 양방향 | `ping` / `pong` (30초) |

### 4.8 웹 아키텍처 (2026-12-02 재구성)

MVP 웹은 화면 파일 몇 개에 직접 만든 폴링 · 라우터 · CSS로 빠르게 만들었다. 화면이 7개로 늘어 다음 구조로 다시 짠다.

**스택**

| 영역 | 선택 | 대신한 것 |
|---|---|---|
| 스타일 | Tailwind CSS v4 (`@tailwindcss/vite`) | 손으로 쓴 `index.css` 270줄 |
| 컴포넌트 | shadcn/ui (Radix 기반, 소스를 `components/ui`에 복사해 직접 소유) + lucide 아이콘 | 기본 HTML 컨트롤, `confirm()` |
| 알림 | sonner (토스트) | 화면마다 흩어진 에러 문단 |
| 라우팅 | React Router v8 (data mode, 화면별 lazy 로딩) | `pushState` 직접 구현 |
| 서버 상태 | TanStack Query v5 (폴링 = `refetchInterval`, 변경 후 `invalidateQueries`) | `usePoll` + `reload()` 전달 |
| 글꼴 | Pretendard Variable (자체 호스팅, CSP `'self'` 그대로) | 시스템 글꼴 |

**폴더**

```
web/src/
├── main.tsx                 # QueryClient · Router 프로바이더
├── app/
│   ├── router.tsx           # 라우트 표 (화면은 lazy)
│   ├── RequireAuth.tsx      # /me 확인 → 없으면 /login · /setup
│   ├── Layout.tsx           # 사이드바 내비 + 본문 (모바일은 상단바 + 시트)
│   └── workspace.tsx        # useWorkspace(): 지금 워크스페이스 · 오피스 선택
├── features/                # 화면 단위. 각 폴더 = api.ts(쿼리 · 뮤테이션 훅) + 컴포넌트
│   ├── auth/                # 첫 설정 · 로그인
│   ├── tasks/               # 목록 · 작성 · 상세(단계 · 실시간 출력 · diff · 반영)
│   ├── inbox/  board/  office/
│   ├── team/                # 에이전트 편집 + 오피스 관리
│   ├── skills/
│   └── settings/            # 러너 · 프로젝트
├── components/
│   ├── ui/                  # shadcn 컴포넌트 (생성 후 필요한 만큼 수정)
│   └── …                    # 여러 화면이 쓰는 것: StatusBadge, Callout, Confirm, AgentAvatar, Markdown, Wordmark
├── lib/
│   ├── api.ts               # fetch 래퍼 · ApiError
│   ├── query.ts             # QueryClient · useApi(경로) · useSend · invalidate (401 → 로그인 확인)
│   ├── types.ts             # 서버 응답 타입
│   ├── cli.ts               # CLI별 색
│   └── utils.ts             # cn() · 시간 표시
└── styles.css               # Tailwind + 디자인 토큰
```

**규칙**
- 쿼리 키 = API 경로를 나눈 것 (`/w/1/tasks/2` → `['w','1','tasks','2']`). 그래서 `/w/1/tasks`를 무효화하면 목록과 그 아래 작업 상세가 모두 새로 고쳐진다. 키 목록을 따로 관리하지 않는다.
- 서버 데이터는 TanStack Query로만 읽고 쓴다. 컴포넌트끼리 `reload` 함수를 넘기지 않는다. 변경 후에는 관련 키를 무효화하면 목록 · 수신함 배지 · 보드가 함께 바뀐다.
- 폴링 간격은 데이터에 따라 정한다: 실행 중 작업 1초, 대기 1.5초, 끝난 작업은 멈춤 (`refetchInterval: (q) => …`). 탭이 숨겨지면 TanStack Query가 알아서 멈춘다.
- 화면 상태 중 URL에 둘 수 있는 것은 URL에 둔다 (선택한 작업 · 팀원 · 스킬 · 지난 실행 `?run=`).
- 되돌릴 수 없는 버튼(버리기 · PR · 삭제)은 `AlertDialog`로 확인한다.
- 마크다운 · 하이라이트는 계속 lazy 로딩 (번들의 대부분).
- 접근성: Radix가 포커스 · 키보드 · aria를 맡는다. 모든 아이콘 버튼에 이름, `prefers-reduced-motion` 존중.

**디자인** — 토큰 · 오피스 그림 규격 · 원칙은 [DESIGN.md](DESIGN.md)가 정본이다.

---

## 5. 사업화 (미정 — 반응을 보고 판단)

지금은 **만들 수 있는 데까지 만들어 공개하는 것**이 목표다. 사업화는 아래 신호가 보이면 검토한다.

| 판단 신호 | 기준 예시 |
|---|---|
| 관심 | GitHub 스타 · 포크 증가 추세 |
| 실사용 | 셀프호스팅 이슈 · 디스커션이 꾸준히 올라옴 |
| 수요 | "설치 없이 쓰고 싶다", "팀으로 쓰고 싶다" 요청 반복 |

### 가능한 모델 (참고)
- **호스팅 클라우드**: 서버를 대신 운영, 러너만 설치 (Supabase · PostHog · Cal.com 방식)
- **팀 기능**: SSO, 감사 로그 보관, 권한 관리
- **후원**: GitHub Sponsors

AI 사용료는 사용자의 구독에서 나가므로, 과금한다면 **오케스트레이션 · 운영 대행 · 협업 기능**에만 한다.
설계는 처음부터 멀티 테넌트(`workspace_id`)로 해 두어, 호스팅을 결정해도 구조를 바꾸지 않게 한다.

---

## 6. 개발 단계

### Step 0. CLI 프로토타입 ✅
- 팀장 분배 → claude · agy · codex 순차 실행, 단일 파일
- 결과: 3개 CLI 모두 한 번의 실행에서 호출 확인 (약 3분 20초)

### Step 1. 코드 구조 재편 + 러너 단독 실행 ✅
- Cargo workspace: `crates/core`(MIT) · `crates/runner`(MIT) · `crates/crew`(바이너리), `LICENSE-MIT`
- `crew runner --local "작업"` / `crew runner --scan`
- GitHub Actions CI (fmt · clippy · test + gitleaks 시크릿 검사), `.gitignore`
- 러너 실행기: `tokio::process`, 타임아웃 시 프로세스 종료 (기본 300초, 에이전트 `timeout:`으로 변경), 에이전트 `model:` 지원
- 이벤트 콜백(`Plan` · `StepStart` · `StepDone`) — Step 3에서 그대로 WS로 전송
- 스캐너: 설치된 CLI · 버전 + 스킬 폴더(`~/.claude/skills`, `~/.agents/skills`, `~/.codex/skills`, `~/.gemini/antigravity-cli/builtin/skills`)의 `SKILL.md`
- **결과**: 단위 테스트 6개 통과, 실제 실행 확인 (claude 팀장 → claude coder → codex reviewer, 38초)
- **계획과 달라진 점**
  - 프롬프트는 stdin이 아니라 인자로 전달 — `agy`가 stdin을 읽지 않음. 인자 한계(macOS ~1MB)에 닿으면 claude · codex만 stdin으로 전환
  - `server` crate와 `crew server`, `LICENSE-AGPL`은 Step 2에서 서버 코드와 함께 추가 (빈 껍데기를 미리 만들지 않음)

### Step 2. 서버 골격 + 인증 + 워크스페이스 ✅
- `crates/server`(AGPL): axum + Postgres + sqlx 마이그레이션 (`users` · `workspaces` · `memberships` · `sessions`)
- `crew server` 서브커맨드 (`DATABASE_URL`, `CREW_ADDR`, `CREW_WEB_DIR`, `CREW_COOKIE_SECURE`), 시작 시 마이그레이션 자동 적용
- 첫 실행 시 관리자 계정 + 워크스페이스 생성 (동시 요청은 advisory lock으로 1건만 성공)
  - **일회용 설정 토큰 필수**: 서버 시작 시 로그에 `/?setup=<토큰>` 출력 (`CREW_SETUP_TOKEN`으로 지정 가능). 설정 전 서버가 노출돼도 남이 관리자를 가져갈 수 없음
- 로그인: argon2 비밀번호, 쿠키 세션(HttpOnly · SameSite=Lax, DB에는 토큰의 sha256만 저장), 없는 이메일도 같은 시간 소요
- 테넌트 격리: 워크스페이스 API는 `Member` 추출기를 거쳐야만 접근, 멤버가 아니면 404
- React(Vite + TS) 화면 3개: 첫 설정 / 로그인 / 빈 대시보드. 개발 중엔 Vite가 `/api`를 `:3000`으로 프록시
- `Dockerfile`(웹 빌드 → Rust 빌드 → slim 런타임, 비루트 사용자), `docker-compose.yml`(DB 포트 기본 5433, `CREW_DB_PORT`로 변경)
- CI에 Postgres 서비스 + 웹 lint/build 추가
- **결과**: 통합 테스트(설정 → 중복 설정 409 → 로그인 → 남의 워크스페이스 404 → 로그아웃) 통과
- **미룬 것**
  - GitHub OAuth → 팀 기능(Step 9) 때
  - 로그인 시도 횟수 제한 → 인터넷에 노출하기 전 (코드에 `ponytail:` 표시)
  - 라우터 · TanStack Query → 화면이 늘어나는 Step 4
  - `LICENSE-AGPL` 원문 파일 → 공개(Step 5.5) 전까지 추가

### Step 3. 러너 페어링 + 원격 실행 ✅
- 페어링: 웹에서 8자리 코드 발급(10분, 1회용) → `crew runner login <서버 URL> <코드>` → 러너 토큰을 `~/.config/crew/runner.json`(권한 600)에 저장. `CREW_RUNNER_CONFIG`로 경로 변경 가능
- `crew runner`: WS 연결(`Authorization: Bearer`), `hello`로 CLI · 스킬 보고, 끊기면 2초→30초 백오프로 재연결. 토큰이 폐기되면 재시도 없이 종료
- 프로토콜 타입은 `crates/core/src/protocol.rs` (`RunnerMsg` · `ServerMsg` · `RunEvent`)
- 서버: 작업 등록 → `runs` 큐 → 접속한 러너에 dispatch → 이벤트를 DB에 저장. 러너는 자기에게 배정된 실행 중인 run에만 쓸 수 있음
- dispatch 전 대조: 러너에 없는 CLI의 에이전트는 팀에서 빼고 `notice`에 기록, orchestrator를 못 돌리면 즉시 실패
- 실행 당시 설정: run마다 팀 스냅샷(`runs.agents`), 단계마다 `steps.agent_snapshot`
- 연결 끊김 · 러너 재접속 · 서버 재시작 시 실행 중이던 run은 실패 처리. 러너 제거 시 즉시 연결 끊고 토큰 무효화
- 워크스페이스마다 기본 개발 팀(`agents/*.md`) 자동 생성 — 번들 스킬은 Step 7 전까지 페르소나에 합쳐 저장
- 웹: 러너 목록 · 연결(페어링 명령 표시) · 제거, 팀 목록, 작업 입력(⌘↵), 작업 목록, 단계별 상세(CLI · 모델 · 소요시간 · 결과)
- **결과**: 통합 테스트(실제 WS로 페어링 → 대기 중인 작업 dispatch → CLI 없는 에이전트 제외 → 이벤트 저장 → 스냅샷 → 러너 제거 후 토큰 거부) 통과.
  실제 실행: 웹 → 서버 → 러너 → claude(coder) → codex(reviewer) → 웹 표시, 41초
- **계획과 달라진 점**
  - 브라우저 실시간 표시는 SSE 대신 1.5초 폴링 — CLI가 결과를 단계 끝에 한 번에 주므로 체감 차이 없음. 부분 출력 스트리밍 때 SSE로
  - `agents`는 아직 `office_id` 없이 `workspace_id`에 붙음 — 오피스(Step 8)에서 추가
  - 수신함이 없어 CLI 불일치는 run의 `notice` / `error`로 표시 — 수신함(Step 6)에서 이동
  - 러너 선택은 "접속한 첫 러너", 러너 안에서는 run을 하나씩 순서대로 실행 (`ponytail:` 표시)

### Step 4. 웹 MVP
- 작업 상세: 계획 · 단계별 카드 (에이전트 · CLI · 사용 스킬 · 결과 · 소요시간)
- 팀 화면: 에이전트 추가/편집 (CLI · 모델 · 페르소나 · 스킬 배정). 러너에 없는 CLI · 모델은 선택 시 경고
- 작업 상세의 각 단계 카드에 **실행 당시 설정**(스냅샷) 표시
- 설정: 러너 상태 · CLI 버전
- **완료 기준**: 처음 보는 사람이 README만 보고 서버 실행 → 러너 연결 → 첫 작업 완료까지 혼자 할 수 있음
- ✅ **완료**
  - 서버: 에이전트 CRUD(`/agents`, 이름으로 식별), 엄격한 입력 검증(CLI 인자로 들어가므로 이름 · 모델 · 스킬 문자 제한, `--`로 시작하는 모델 거부), 수정마다 `version` +1, orchestrator 삭제 금지, 다른 워크스페이스 접근 404
  - 서버: `/skills` — 러너들이 보고한 설치 스킬을 이름별로 합쳐 제공. 사용자에게 보이는 오류 메시지 한국어화
  - 웹: 작업 / 팀 / 설정 화면, URL 이동(`/tasks/:id`, `/team/:name`, `/settings`)
  - 팀 편집: CLI · 모델 · 타임아웃 · 스킬 체크박스 · 페르소나, 어떤 러너에도 없는 CLI · 스킬이면 경고, 저장 시 "다음 작업부터 적용"
  - 설정: 러너별 연결 상태 · CLI 버전 · 스킬 수 · 러너 버전 · 마지막 접속, 페어링 안내, 제거
  - 단계 카드에 "실행 당시 설정"(CLI · 모델 · 스킬 · 페르소나)
  - README: 서버 실행 → 설정 토큰 → 러너 설치 · 연결 → 첫 작업, 환경 변수, 개발 방법
  - 결과: 통합 테스트(CRUD · 중복 409 · 검증 400 · 버전 증가 · orchestrator 보호 · 테넌트 격리 · 설치 스킬 집계) 포함 15개 통과.
    실제 실행: 웹에서 reviewer를 codex → claude + `caveman` 스킬로 바꾸고 작업 → reviewer가 claude로, 러너 PC의 `SKILL.md`를 붙여 실행된 것을 스냅샷으로 확인
  - 달라진 점: 라우터 · TanStack Query 대신 history API 훅(화면 3개) · 기존 폴링 훅 유지. 모델은 CLI가 목록을 주지 않아 자유 입력 + 형식 검증만. 에이전트 이름 변경은 미지원(삭제 후 생성)

### Step 5. 프로젝트 + 실제 코드 반영
- 프로젝트 등록 (러너가 접근할 로컬 폴더, 허용 목록 방식)
- 작업마다 `git worktree`로 격리 → 에이전트가 실제 파일 수정
- 결과 diff를 웹에서 보기 → 승인 시 merge 또는 GitHub PR 생성
- **완료 기준**: "기능 추가" 작업이 승인 후 브랜치에 반영됨
- ✅ **완료**
  - 프로젝트 허용 목록은 **러너에만**: `crew runner project add <폴더> [이름]` (git 저장소만), `list`, `remove`. 러너가 `hello`로 이름 · 경로 · 현재 브랜치 보고. 서버는 이름만 보내고 경로는 러너가 자기 설정에서 찾음
  - 프로젝트 작업은 그 프로젝트를 가진 러너에만 배정(꺼져 있으면 대기). 러너에 프로젝트가 없으면 즉시 실패
  - 작업마다 `~/.local/share/crew/worktrees/<run>`에 worktree + `crew/<id>` 브랜치. CLI에 파일 수정 권한(claude `--permission-mode=acceptEdits`, codex `--sandbox=workspace-write`, agy `--mode=accept-edits`)은 이때만 부여
  - 끝나면 Crew 이름으로 커밋 → diff(최대 300KB) · stat을 `Changes`로 보고 → 상태 `review`. 변경이 없으면 브랜치 삭제 후 `done`, 실패하면 worktree · 브랜치 정리
  - 웹: 작업 입력 시 프로젝트 선택, 변경 사항(stat · 색칠된 diff), **반영**(원래 브랜치에 `merge --no-ff`) / **버리기**(브랜치 삭제). 상태 `review → applying → applied | rejected`
  - 반영은 사용자 저장소가 원래 브랜치이고 커밋 안 된 변경이 없을 때만. 실패 · 충돌 시 `merge --abort` 후 이유와 함께 `review`로 복귀. 러너가 끊기면 `applying`도 `review`로 복귀
  - **보안 수정**: 페르소나 · 모델이 CLI 옵션으로 해석되지 않게 프롬프트는 `--` 뒤에, 모델은 `--model=값`으로 전달 (자동 보안 리뷰 지적)
  - 결과: 단위 · 통합 테스트 17개(실제 git 저장소로 worktree → 커밋 → 더러운 저장소 반영 거부 → merge → discard, 서버 프로젝트 흐름) 통과.
    실제 실행: 테스트 저장소에 "subtract 추가" → claude가 수정 → codex 리뷰 LGTM → 웹에서 반영 → `main`에 merge 확인. 다른 작업은 버리기 → 브랜치 삭제 확인
  - 실행하며 고친 것: worktree를 `.git/` 안에 두면 Claude Code가 민감 경로라며 수정을 거부 → 저장소 밖으로 이동. 반영 클릭 뒤 화면이 "반영 중"에서 멈추던 폴링 버그 → 폴링 간격을 방금 받은 데이터로 결정
  - 미룬 것: GitHub PR 생성(push가 외부 공개 동작이라 별도로), 연결이 끊겨 중단된 run의 worktree 자동 정리(`ponytail:` 표시)

### MVP 이후 진행 순서 (2026-12-01 결정)

UI 개선과 기능 8가지를 모두 하기로 하고, 의존 관계와 체감 효과 순으로 진행한다. 항목마다 커밋한다.

| 순서 | 항목 | 기존 단계 | 이유 |
|---|---|---|---|
| 6-1 ✅ | 결과 읽기 좋게 (마크다운 · 코드 하이라이트 · 접기) | Step 10 일부 | 작고 매일 보는 화면 |
| 6-2 ✅ | 리뷰 루프 + 재실행 / 취소 | Step 6 일부 | 결과 품질에 직접 영향. 재실행이 `runs` 여러 개를 만들어 보드 · 수신함의 토대가 됨 |
| 6-3 ✅ | 작업 보드 + 수신함 | Step 6 | 재실행 · 승인 대기가 생긴 뒤라 보여줄 것이 많음 |
| 6-4 ✅ | GitHub PR 생성 | Step 5 미룬 것 | 반영 방법 확장 (push · PR은 버튼을 누를 때만) |
| 6-5 ✅ | 실시간 진행 출력 (스트리밍) | Step 6 (부분 출력) | 서버 · 러너 · 웹 모두 바뀌어 큼. 폴링 → SSE 전환 |
| 6-6 ✅ | 스킬 라이브러리 | Step 7 | |
| 6-7 ✅ | 오피스 템플릿 | Step 8 | `agents.office_id` 추가 |
| 6-8 ✅ | 오피스 뷰 | Step 10 | 템플릿 · 실시간 상태가 있어야 의미 있음. 자체 제작 비주얼 |

> 오픈 소스 공개(Step 5.5) 시점은 이 목록 진행 중에 다시 정한다.
>
> **6-1 ~ 6-8 모두 완료 (2026-12-01).** 남은 것: 에이전트 수정 이력 · 되돌리기, 작업별 1회성 설정 덮어쓰기, 앱 안 GitHub 스킬 검색, 오픈 소스 공개(5.5), 팀 기능(9), v1.0(11)

#### 6-1 결과 읽기 좋게 ✅
- 단계 결과를 마크다운으로 렌더링(`react-markdown` + `remark-gfm` 표 · 체크리스트), 코드 블록 하이라이트(`rehype-highlight`, 앱 색상으로 맞춘 CSS — 테마 패키지 없음)
- 에이전트 출력의 HTML은 렌더링하지 않음(`<script>`는 글자로 표시), 링크는 새 탭 + `noopener`
- 30줄 넘는 결과는 접힌 채로 시작, 펼치기 / 접기
- 렌더러는 처음 쓸 때 불러옴(lazy) → 첫 화면 JS 573KB → 242KB

#### 6-8 오피스 뷰 ✅
- 상단 메뉴 **오피스**: 밤의 사무실을 위에서 본 평면도(SVG). 팀장은 가운데 둥근 계획 테이블, 나머지는 책상(한 줄에 4명). 사람은 CLI 색 원(claude 라벤더 · codex 초록 · agy 파랑) + 머리글자, 검토 역할은 체크 표시
- **일하는 동안 책상 스탠드가 켜짐**: 빛이 책상 주변으로 번지고(천천히 숨쉬는 애니메이션 하나), 모니터가 CLI 색으로 켜지고, 타이핑 말풍선. 쉬는 사람은 흐리게. 참고 앱의 아이소메트릭 그림은 쓰지 않고 자체 표현
- 옆 패널: 몇 명이 일하는지 · 대기 작업 수, 누가 어떤 작업에서 지금 무엇을 하는지(진행 텍스트의 마지막 줄). 아무도 없으면 작업 화면으로 안내
- 서버 `GET /offices/{id}/activity`: 오피스 팀 + 실행 중인 단계(진행 텍스트는 보내지 않고 마지막 한 줄만) + 계획 중인 run의 팀장 + 대기 수. 2초 폴링
- 접근성: 그림 전체에 상태 요약, 자리마다 "이름 (CLI, 검토) — 일하는 중: …" 라벨 · Tab 이동 · Enter로 그 작업(쉬면 팀 편집)으로 이동, `prefers-reduced-motion`이면 애니메이션 끔, 좁은 화면에서는 평면도 아래로 패널
- 같이 고친 것: 메뉴가 7개가 되면서 좁은 화면에서 메뉴 글자가 세로로 깨지던 문제 → 메뉴를 한 줄 가로 스크롤로
- 결과: 테스트 35개(활동: 마지막 줄 추출 · 계획 중 팀장 · 일하는 단계 · 대기 수 · 진행 텍스트 비공개) 통과. 브라우저에서 켜짐 / 꺼짐 · 키보드로 작업 열기 · 모바일 배치 확인

#### 6-7 오피스 템플릿 ✅
- **오피스** = 워크스페이스 안의 팀. `offices` 테이블, 에이전트 이름은 오피스마다 고유, 작업은 오피스를 기록(없으면 첫 오피스). 기존 워크스페이스는 "개발 오피스"로 옮김
- 프리셋 3종: **개발**(orchestrator · researcher · coder · reviewer), **문서**(orchestrator · researcher · writer · editor(검토)), **리서치**(orchestrator · searcher(agy) · analyst · critic(검토)) — `agents/`, `offices/docs/`, `offices/research/`의 md 파일
- 새 오피스: 프리셋 / 지금 오피스 복제 / 빈 오피스(orchestrator만). 이름 바꾸기, 삭제(마지막 하나는 불가, 작업 기록은 남음)
- **내보내기 · 가져오기**: 팀 + 팀이 쓰는 워크스페이스 스킬을 JSON 파일 하나(`crew-office/1`)로. 가져올 때 팀원은 편집과 같은 검증, orchestrator 필수, 이름이 겹치면 `(2)`, 기존 스킬은 덮어쓰지 않음
- 에이전트 API는 `?office=`로 오피스 지정(없으면 기본 오피스), 디스패치는 작업의 오피스 팀을 실행
- 웹: 팀 화면 위 오피스 선택 · 새로 만들기 · 이름 · 내보내기 · 가져오기 · 삭제, 작업 화면에서 "○○에 맡기기" 선택(워크스페이스별로 기억), 작업 상세에 오피스 이름
- **계획과 달라진 점**: 내보내기는 `.md` 폴더 대신 JSON 파일 하나(브라우저에서 폴더/zip을 다루려면 의존성이 필요). **미룬 것**: 에이전트 수정 이력 보기 · 되돌리기(`agent_versions`), 작업별 1회성 설정 덮어쓰기
- 결과: 테스트 33개(프리셋 · 오피스별 같은 이름 · 복제 · 빈 오피스 · 작업의 오피스 · 내보내기 → 가져오기 왕복 · 잘못된 가져오기 거부 · 이름 바꾸기 · 다른 워크스페이스 오피스 404 · 마지막 오피스 삭제 거부) 통과. 브라우저에서 리서치 프리셋으로 오피스 만들기 → 전환 → 리서치팀에 작업 맡기기 확인

#### 6-6 스킬 라이브러리 ✅
- **워크스페이스 스킬**(`skills` 테이블): 웹에서 작성 · 수정 · 삭제. 작업을 보낼 때 팀이 쓰는 스킬 본문을 `Dispatch.skills`로 함께 보내 **어느 러너에서든** 사용. 러너는 워크스페이스 스킬을 먼저, 없으면 설치된 `SKILL.md`를 찾음
- 기본 스킬(`code-style`, `review-checklist`)을 페르소나에 섞지 않고 진짜 워크스페이스 스킬로 심음(기존 워크스페이스는 페르소나 그대로, 스킬만 추가)
- **러너에 설치된 스킬**: 이름 · CLI · 설명 · 어느 러너에 있는지 (읽기 전용)
- **GitHub에서 가져오기**: `github.com/…/blob|tree/…` 또는 `raw.githubusercontent.com` 주소 → 서버가 `raw.githubusercontent.com`에서만, 리다이렉트 없이, 200KB 이내로 가져와 미리보기 → 사용자가 확인 후 저장(출처 기록). 문서만 가져오고 스크립트는 가져오지 않음. 주소 변환은 SSRF를 막도록 엄격(다른 호스트 · `..` · 쿼리 · `.md` 아닌 파일 · `github.com.evil.com` · `@` 거부)
- 팀 편집의 스킬 목록 = 워크스페이스 스킬 + 설치된 스킬(어느 러너에 있는지 표시)
- 미룬 것: 앱 안 GitHub 검색(인증 · 요청 한도 문제) → GitHub 코드 검색 링크로 대신 (R-5에서 함). 실행 스냅샷은 스킬 *이름*만 남기고 본문 버전은 남기지 않음
- 결과: 테스트 32개(GitHub 주소 허용 · 거부, 스킬 CRUD · 검증, 메타데이터 주소 가져오기 거부, 디스패치에 쓰는 워크스페이스 스킬만 실림, 기본 팀 스킬이 모두 번들됨) 통과.
  실제: Anthropic 공개 저장소의 `doc-coauthoring` 스킬을 주소로 가져와 미리보기 → 저장 → 팀 편집에 표시

#### 6-5 실시간 진행 출력 ✅
- CLI를 스트리밍 JSON 모드로 실행(claude `--output-format=stream-json --verbose`, codex `--json`, agy `--output-format=stream-json`)하고 줄 단위로 읽음(`exec::run_lines`)
- `stream.rs`: 세 형식을 하나로 — 쓴 글 + 도구 줄(`▸ Edit calc.py`, `▸ $ 명령`, `▸ write_file …`), 최종 답(claude · agy는 result, codex는 마지막 메시지), 실패 판정. 실제 CLI 출력을 잘라 만든 샘플로 테스트
- 러너가 0.7초마다 최대 한 번 `StepProgress`(지금까지의 전체 텍스트, 최대 20KB)를 보내고, 서버는 `steps.live`에 저장, 단계가 끝나면 비움
- 웹: 실행 중 단계에 자동으로 맨 아래로 스크롤되는 출력 상자(도구 줄 강조, 커서), 실행 중엔 1초 폴링
- **계획과 달라진 점**: SSE로 바꾸지 않음 — 1초 폴링으로 체감 차이가 없어 서버 · 웹 구조를 그대로 둠. 부분 출력이 더 잦아야 하면 그때 SSE
- 실행하며 고친 것: 스냅샷에 필드가 빠진 데이터 하나가 앱 전체를 빈 화면으로 만들던 문제 → 작업 상세를 오류 경계로 감싸고 선택 필드는 안전하게 읽음
- 결과: 테스트 30개(스트림 파서 3종 · 실패 판정 · 길이 제한, 줄 단위 실행 · 타임아웃, 진행 이벤트 순서, 서버 저장 · 비움) 통과.
  실제 실행: 프로젝트 작업에서 coder(claude)가 코드를 쓰는 동안 글이 실시간으로 보이고, reviewer(codex)가 실행하는 명령이 `▸ $ …`로 뜨며, DB에도 `▸ Bash` → `▸ Edit` → `▸ Bash python3 …` 순서로 쌓이는 것 확인

#### 6-4 GitHub PR 생성 ✅
- 확인 대기 변경에 세 번째 선택지 **PR 만들기**(작업 상세 · 수신함). 외부 공개 동작이라 버튼 + 확인 창에서만 실행
- 러너: `crew/<id>` 브랜치 하나만 `origin`에 push(`refs/heads/x:refs/heads/x`) → `gh pr create`. 브랜치는 run id에서 러너가 만들고, 제목 · 본문은 `--title=값` 형태로 붙여 전달(옵션 주입 방지). 출력에서 PR 주소 추출
- 서버: PR 제목은 `crew: <작업 첫 줄>`, 본문은 작업 + diff stat + run id. 상태 `pr`, 러너가 준 값이 공백 없는 `https://` 주소일 때만 `pr_url`로 저장(링크로 쓰이므로). PR 뒤 재실행 가능
- 러너 스캔에 `gh` 추가(설정 화면에 버전 표시)
- 결과: 테스트 26개(push가 run 브랜치만 올리는지 · 원격 없음 · 잘못된 기준 브랜치, `gh` 인자, 서버 PR 흐름 · `javascript:` 주소 거부) 통과.
  실제 실행: 로컬 bare 저장소를 origin으로, 기록만 하는 가짜 `gh`로 GitHub에 올리지 않고 확인 — claude가 수정 → PR 만들기 → 원격에 `crew/…`만 생김 · `gh`가 받은 인자 확인 · 로컬 main 그대로 · 화면에 PR 링크

#### 6-3 작업 보드 + 수신함 ✅
- **수신함은 테이블 없이 각 작업의 최신 run 상태에서 계산**(기획의 `inbox_items` 대신): 변경 승인 대기(`review`) · 실패 · 리뷰 미통과(마지막 검토 단계가 LGTM 아님) · 러너 필요(대기 중인데 맡을 러너가 꺼짐). 처리하거나 재실행하면 자동으로 사라지고, 실패 · 리뷰 미통과는 "확인함"(`runs.dismissed_at`)으로 숨김
- 수신함에서 바로 반영 / 버리기 / 다시 실행 / 확인함, 러너 필요는 설정으로 이동
- **보드**: 대기 · 실행 중 · 확인 필요 · 완료 4칸, 읽기 전용(상태는 시스템이 바꿈). 카드에 상태 · 프로젝트 · 마지막 변경 시각
- 상단 메뉴에 수신함 개수 배지. 작업 목록 폴링을 Shell 한 곳으로 모아 작업 · 보드 · 수신함 · 배지가 같은 데이터를 봄(처음엔 배지가 따로 폴링해 늦게 바뀌던 것을 고침)
- 작업 상세에 리뷰 미통과 안내
- 리뷰 통과 판정은 서버 SQL(`review_failed_sql!`)과 `crew_core::agent::passed`가 같은 규칙
- 결과: 통합 테스트 23개(리뷰 통과 · 미통과 판정, 러너 필요, 확인함 허용 · 거부, 재실행 후 확인함 초기화) 통과. 모든 상태의 작업을 넣어 브라우저에서 수신함 · 보드 · 배지 확인

#### 6-2 리뷰 루프 + 재실행 / 취소 ✅
- 에이전트에 **검토 역할**(`review`) 추가 — 팀 화면 체크박스, 기본 팀의 reviewer는 켜짐
- 검토 결과가 `LGTM`으로 시작하지 않으면 바로 앞(검토가 아닌) 단계의 팀원에게 "이전 결과 + 리뷰 지적"을 주고 고치게 한 뒤 다시 검토. 최대 2회(`MAX_REVIEW_ROUNDS`). 판정 형식 규칙은 러너가 검토 프롬프트에 직접 붙임
- 러너의 CLI 호출을 `Ask` 트레이트로 분리 → 가짜 CLI로 루프 테스트(지적이 수정 단계로 전달되는지, 횟수 제한)
- **재실행**: 같은 작업으로 새 run 생성, 이전 run은 기록으로 남음(`?run=`으로 보기). 실행 중 · 확인 대기 중엔 막음
- **취소**: 대기 중이면 즉시 `canceled`. 실행 중이면 서버가 먼저 `canceled`로 바꾸고(이후 러너 이벤트 무시) 러너에 `Cancel` → 러너가 CLI 종료(kill_on_drop) + worktree 정리. 러너에서 아직 시작 전인 run은 건너뜀
- 웹: 취소 / 다시 실행 버튼, 실행 기록 탭(`실행 1 · 취소됨`, `실행 2 · 완료`), 검토 단계에 `통과` / `수정 요청` 배지
- 결과: 테스트 22개(서버 통합: 대기 취소 → 디스패치 안 됨, 실행 중 취소 → 러너가 Cancel 받음 · 늦은 이벤트 무시, 재실행 기록 · 이전 run 조회) 통과.
  실제 실행: 피보나치 작업을 coder 단계 중 취소 → 러너가 즉시 중단 → 다시 실행 → 완료(reviewer LGTM). 엄격 리뷰 작업 → 반려 → 수정 1차 → 반려 → 수정 2차 → 반려 → 2회에서 멈춤
- 같이 고친 보안: 에이전트 출력의 이미지를 불러오지 않고 링크로 표시 + 서버가 모든 응답에 CSP(`img-src 'self' data:`, same-origin) · `nosniff` (자동 보안 리뷰 지적)

#### 보안 보강 (자동 보안 리뷰, Step 5 커밋 후) ✅
- 러너가 서버가 보낸 브랜치 이름을 믿지 않음: 브랜치는 run id에서 러너가 직접 만들고, 기준 브랜치는 `git check-ref-format`으로 검사 (`-`로 시작 거부)
- 에이전트가 worktree의 `.git` 파일 · 훅을 바꿔도 코드가 실행되지 않게: 에이전트 실행 후 git은 러너가 미리 계산한 `--git-dir` · `--work-tree`로 호출, 모든 git 호출에 `core.hooksPath=/dev/null` · `core.fsmonitor=false`
- run id는 UUID 형식만 허용 (경로 · 브랜치로 쓰이므로)
- `.git` 파일이 바뀌어 `git worktree remove`가 거부하면 폴더 삭제 + `worktree prune`으로 정리
- 테스트: 조작된 `.git` 포인터 · 심어진 post-commit 훅 · 경로 탈출 run id · 옵션 모양 브랜치 이름

### 웹 재구성 (2026-12-02 결정)

4.8 구조로 옮긴다. 단계마다 앱이 동작하는 상태로 커밋한다 (옮기기 전 화면은 기존 CSS로 그대로 보임).

| 순서 | 항목 |
|---|---|
| W-1 ✅ | 기반: Tailwind · shadcn/ui · Pretendard · React Router · TanStack Query, 새 폴더 구조, 사이드바 레이아웃, 첫 설정 · 로그인 화면 |
| W-2 ✅ | 작업 화면: 목록 · 작성 · 상세(단계 · 실시간 출력 · diff · 반영 · 실행 기록) |
| W-3 ✅ | 수신함 · 보드 · 오피스 뷰 |
| W-4 ✅ | 팀(에이전트 · 오피스 관리) · 스킬 · 설정 |
| W-5 ✅ | 마무리: 옛 CSS · 컴포넌트 삭제, 모바일 · 키보드 점검, README 갱신 |

- W-1: 옮기기 전 화면은 `app/legacy.tsx`가 라우트로 감싸고, 옛 CSS(`legacy.css`)는 `.legacy` 안에서만, Tailwind보다 낮은 레이어로 적용된다. 첫 설정 링크(`/?setup=…`)의 토큰은 `/setup`으로 넘어갈 때도 유지하고, 로그인하면 보던 화면으로 돌아간다.
- W-2: 작업 화면을 `features/tasks/`로 옮김. 단계는 팀원 아바타(CLI 색)를 잇는 타임라인으로, 실행 중인 단계는 스탠드 불빛 테두리와 실시간 출력으로 보인다. 버리기 · PR은 확인 창(AlertDialog)을 거치고, 실패는 토스트로 알린다. 공용 부품: `StatusBadge` · `Callout` · `Confirm` · `AgentAvatar` · `Markdown`. CLI 색은 `lib/cli.ts` 한 곳에서 정하고, codex를 민트(사용자 할 일 색)와 겹치지 않게 바꿨다.
- W-3: 수신함 · 보드 · 오피스 뷰를 `features/inbox|board|office/`로 옮김. 수신함 항목은 왼쪽 색 띠로 종류를 구분하고(민트 = 할 일, 빨강 = 실패), "러너 필요"도 사용자가 할 일이라 민트로 맞췄다. 보드의 실행 중 카드와 오피스 뷰의 일하는 팀원만 스탠드 불빛으로 켜진다. 오피스 평면도 애니메이션도 Tailwind 테마(`animate-glow` · `animate-dot`)로 옮겨 동작 줄이기 설정을 함께 따른다.
- W-4: 팀 · 스킬 · 설정을 `features/team|skills|settings/`로 옮겨 모든 화면이 새 구조가 됐다. 오피스 관리는 선택 상자 옆 `⋯` 메뉴(새 오피스 · 복제 · 이름 바꾸기 · 내보내기 · 가져오기 · 삭제)로 모으고, 새 오피스는 프리셋을 고르는 창에서 만든다. 에이전트 편집은 저장 줄이 화면 아래에 붙어 있고, 검토 역할은 스위치, 스킬은 체크 목록이다. 러너 연결 명령에는 복사 버튼이 있다. `app/legacy.tsx`와 옛 화면 파일은 삭제.
- W-5: 옛 CSS(`legacy.css`) · 연결용 파일(`api.ts` · `hooks.ts` · `Link.tsx`) · 쓰지 않는 shadcn 컴포넌트 삭제. "본문으로 건너뛰기" 링크 추가, 모바일 메뉴를 열면 지금 화면 항목에 포커스. 오피스 평면도 자리도 Tab · Enter로 이동되고 포커스 테두리가 보인다. **웹 재구성 완료 (2026-12-02).**

### 캐릭터 오피스 (2026-12-02 결정)

오피스 뷰를 "불만 켜지는 평면도"에서 **캐릭터가 돌아다니며 일을 주고받는 장면**으로 바꾼다. 에이전트마다 캐릭터를 고르고, 러너가 보내는 실제 이벤트(계획 → 단계 시작 → 단계 완료 → 리뷰)를 그대로 연기한다. 팀장이 계획을 세우면 서류를 들고 팀원에게 걸어가 건네고, 리뷰가 반려되면 서류가 앞 단계로 되돌아간다.

- 그림: 직접 생성한 16비트 픽셀아트 (2026-12-02 결정, 규격은 [DESIGN.md](DESIGN.md)). LPC 조합형(생김새가 마음에 안 듦) → Kenney 3D(C-1' · C-2) → 픽셀아트로 바꿨다. 3D에서 만든 배치 · 길 찾기 · 상태별 동작 규칙(`features/office/layout.ts`)은 그대로 옮겨 썼다.
- 참고 앱(Orbit Office)의 캐릭터와 그림은 쓰지 않는다.

| 순서 | 항목 |
|---|---|
| C-1 ✅ | 캐릭터 14종(사람 13 · 로봇, 동작: 걷기 · 서기 · 앉기 · 들기 · 건네기 · 좋아요/싫어요), 에이전트 `character` 설정(DB · API · 내보내기), 팀 화면에서 돌아가는 3D 미리보기로 고르기 |
| C-2 ✅ | 오피스를 내려다보는 3D 방으로 다시 그림(책상 · 모니터 · 계획 원탁 · 소파 · 커피 머신). 쉬는 팀원은 돌아다니고, 일하는 팀원은 자기 책상에 앉음 |
| P-1 ✅ | 디자인 정본 `DESIGN.md`: 앱 토큰, 픽셀아트 규격 · 팔레트, 시트 6종 격자, 색 바꾸기, 오피스 원칙 |
| P-2 ✅ | 그림 도구: 시트별 프롬프트(`art/prompts.md`), `tools/art/slice.py`(배경 제거 · 칸 자르기 · 같은 배율 축소 · 팔레트 맞춤 · 미리보기) · `pack.py`(아틀라스), 자체 확인 `test_art.py`. Python 표준 라이브러리만 씀 |
| P-2b ✅ | 그림 생성 (사용자가 이미지 모델로): o01 · o02 · o03 · i01, c1~c4 걷기 · 동작 → 자르기 → 미리보기 확인 → 묶기. 결과 `web/public/office/atlas.png`(195칸, 512 × 664) · `atlas.json`. 가구는 물건마다 실제 너비, 벽 · 바닥은 칸 통째로 타일, 아이콘 20px. o02 판자 이음선 · 벽 조명은 거칠어서 고친 프롬프트로 다시 생성할 수 있다 |
| P-2c ✅ | 방을 배경 한 장으로: 사용자가 B01 생성 → Claude가 좌표(`layout.ts`: 책상 8 · 원탁 · 라운지 자리 · 모니터 화면 · 스탠드 · 길) 적기 → 장면이 배경 위에 캐릭터 · 불빛만 그리게 → 가구 · 벽 · 바닥 시트 삭제. (픽셀 격자 프롬프트로 다시 만든 o01은 픽셀 굵기는 맞았지만 크기 비율을 무시해서 버림) 노트: `tools/art/room.py`가 B01을 384 × 256으로 줄임(블록마다 가장 많은 색 무리의 평균, 팔레트 맞춤 없음). 켜진 화면은 화면 사각형을 CLI 색으로 칠하고, 스탠드는 작은 램프색 사각형 + 빛. 책상 8개를 넘는 사람은 라운지에 남는다. 아틀라스는 캐릭터 · 아이콘만 (512 × 460). |
| P-3 ✅ | 오피스를 캔버스 2D 픽셀 장면으로 교체 (배치 · 길 찾기 재사용), 캐릭터 고르기를 기본형 · 머리색 · 옷색으로, three.js · Kenney 모델 삭제 |
| C-3 ✅ | 실제 이벤트를 장면으로: 서류 들고 가서 건네기 · 돌려보내기 · 착석 · 리뷰 통과/반려 몸짓. 오피스 상태 응답에 단계 순서를 더함 |
| C-4 ✅ | 다듬기: 말풍선에 지금 하는 일, 캐릭터를 누르면 그 작업으로, '동작 줄이기'면 걷지 않고 바로 이동 |

- C-1: 캐릭터는 `model=female-b` 같은 문자열로 저장한다. 서버는 형식(영문 소문자 · 숫자 · `=:._ -`, 200자)만 확인하고, 해석은 웹(`features/characters/models.ts`)이 한다. 고른 적 없는 에이전트는 이름에서 정해진 사람 모델로 나온다. 모델은 `web/public/models/characters/`(GLB + 공용 텍스처 한 장, 64px 썸네일)에 있고, 3D 미리보기(`Preview.tsx`, three.js 포함 약 256KB gzip)는 늦게 불러오며 그동안 썸네일을 보인다. drei는 번들이 커져서 쓰지 않고 GLTFLoader · AnimationMixer를 직접 쓴다(`Figure.tsx`). '동작 줄이기'면 멈춘 자세로 돌지 않는다. 처음 LPC 버전(b5b83b7)의 그림 · 색 바꾸기 코드는 삭제.
- C-2: 오피스 화면의 평면도(SVG)를 3D 방(`features/office/Room.tsx`, 늦게 불러옴)으로 바꿨다. 정사영 카메라가 방 전체가 들어오게 확대를 맞추고, 가구는 Kenney Furniture Kit(`web/public/models/furniture/`, CC0)를 캐릭터와 같은 크기로 쓴다. 배치(`layout.ts`)는 팀원 수에 따라 왼쪽에 책상(한 줄에 4개), 뒤에 팀장의 계획 원탁, 오른쪽에 라운지(소파 · 커피 머신 · 화분 · 1인 소파)를 둔다. 일하는 팀원은 자기 자리로 걸어가 앉고 모니터 · 책상 스탠드가 켜진다. 쉬는 팀원은 라운지의 빈 자리를 골라 몇 초씩 머물며 돌아다닌다. 길은 책상 줄 뒤 통로와 라운지 옆 복도를 따라가서 책상을 뚫고 지나가지 않는다. 머리 위 이름표는 일하는 동안 램프색. 캐릭터를 누르면 그 작업(쉬는 중이면 팀 화면)으로 간다. 키보드로는 옆 패널의 '지금 하는 일'과 '쉬는 중' 목록으로 같은 곳에 간다. '동작 줄이기'면 걷지 않고 바로 자리에 나타난다. 모델은 한 번에 미리 불러온다(React 19는 Suspense 형제를 차례로 불러와서, 안 하면 파일마다 기다림).
- P-3: 오피스는 캔버스 2D 하나(`features/office/Scene.tsx`)로 그린다. 아틀라스(`sprites.ts`)를 한 번 불러와 칸을 바닥 가운데 기준으로 그리고, 아래(화면 앞)에 있는 것부터 늦게 그린다. 화면 크기에 맞춰 정수배로만 키우고(장치 픽셀 기준), 이름표만 원래 해상도로 그려 글자가 선명하다. 배치(`layout.ts`)는 아트 픽셀 단위: 위 두 줄은 벽(창문 · 시계 · 액자 · TV), 왼쪽 나무 바닥에 책상(한 줄 4개)과 팀장의 원탁, 오른쪽 카펫 라운지(소파 · 커피 카운터 · 냉장고 · 1인 소파 · 빈백 · 자판기). 일하는 팀원은 걸어가 앉아 타이핑하고, 모니터가 CLI 색으로 켜지며 스탠드 불빛이 작게 번진다. 모니터 화면은 생성 모델이 밤 3으로 그려서, 모니터 칸에서 가장 큰 밤 3 덩어리를 화면으로 본다. 이름표가 겹치면 위로 쌓는다. 캐릭터 값은 `base=c2 skin=2 hair=brown cloth=navy`(`features/characters/look.ts`, 옛 `model=` 값은 키별로 이름에서 정한 값으로 대체), 색 바꾸기는 DESIGN 6장 규칙대로 브라우저 캔버스에서 하고 모습마다 한 번만 만든다. 고르기 화면은 움직이는 미리보기(걷기 · 서 있기 · 일하기 · 환호) + 기본형 4 · 피부 4 · 머리색 8 · 옷색 10. three.js · @react-three/fiber · Kenney 모델(3.7MB) 삭제, 오피스 코드는 약 10KB(gzip 5KB) + 아틀라스 40KB. 이름표 글꼴은 아직 Pretendard: Galmuri11은 글꼴 파일을 받아 자체 호스팅해야 해서 C-4에서. 첫 화면이 "구리다"는 의견으로 다듬음: 생성한 바닥 타일(끊긴 이음선 · 카펫 잡티)이 화면 대부분을 덮어서 바닥은 코드로 조용하게 그리고(판자 · 카펫), 밤 어둠을 깔고 켜진 불빛(스탠드 · 라운지 조명 · 자판기 · 커피 머신 · 모니터) 둘레만 밝힘, 창문을 띠로 잇고 굽도리와 벽 그림자, 책장 · 화이트보드 · 서류함 · 프린터 · 책상 위 서류/머그 추가, 방 높이를 줄여 빈 바닥을 줄임, 이름표는 일하는 사람과 마우스를 올린 사람만, 2배가 안 되는 좁은 화면에서는 폭을 채움.
- C-3: 오피스 상태 응답에 `steps`(진행 중이거나 20초 안에 끝난 실행의 단계를 순서대로: 사람, 끝났는지, 리뷰 단계면 `pass`/`reject`)를 더했다. 웹은 두 응답 사이에 바뀐 것을 심부름으로 바꾼다(`features/office/handoffs.ts`): 단계가 끝나면 그 사람이 서류를 들고 다음 사람 책상 옆까지 가서 건네고(첫 단계는 오케스트레이터가), 리뷰어는 통과면 환호, 반려면 고개를 젓고 서류를 돌려준다. 심부름이 끝나면 바로 자리나 라운지로 간다. 처음 보는 응답은 기준으로만 쓰고 지난 일을 다시 연기하지 않는다. 2초마다 묻기 때문에 그 사이 여러 단계가 끝나면 차례로 몰아서 연기한다.
- C-4: 일하는 사람의 이름표 위에 어두운 말풍선과 아이콘으로 지금 하는 일을 보인다(CLI 도구 줄로 고름: 읽기 · 고치기 · 실행, 도구 줄이 아니면 말풍선, 계획 중이면 생각). 마우스를 올리면 이름표에 활동 줄이 붙고(40자까지, 방 밖으로 안 나감), 다른 이름표는 말풍선까지 피해서 위로 비킨다. 라운지에서 조는 사람 위로 z가 떠오른다. 누르면 작업으로 가기 · 동작 줄이기면 바로 이동은 P-3에 이미 있었다. 스크롤바가 생겼다 없어지는 폭에서 크기 맞춤이 계속 돌며 캔버스를 지우던 문제도 고쳤다(2배 미만이면 CSS 폭 100%, 캔버스 크기는 바뀔 때만 다시 정함). 장면 글꼴은 Galmuri11 Bold(166 KB, OFL)를 `web/public/fonts`에 두고, 아틀라스와 같이 불러온 뒤 그린다.

### 남은 기능 (2026-12-02 결정)

C 단계까지 끝낸 뒤 아직 안 한 기능을 차례로 한다. 항목마다 커밋한다. 오픈 소스 공개(5.5)와 v1.0(11)은 외부에 공개하는 일이라 사용자가 정할 때 따로 한다.

| 순서 | 항목 | 출처 |
|---|---|---|
| R-1 ✅ | 에이전트 수정 이력 보기 · 되돌리기 | Step 8 |
| R-2 ✅ | 작업 생성 시 1회성 덮어쓰기 ("이번만 reviewer를 claude로") | Step 8 · 4.4.1 |
| R-3 ✅ | 로그인 시도 제한 (인터넷에 열기 전에) | `api.rs` ponytail |
| R-4 ✅ | 끊겨서 중단된 실행의 worktree 정리 | Step 5 미룬 것 |
| R-5 ✅ | 앱 안에서 GitHub 스킬 검색 · 설치 | Step 7 |
| R-6 | 팀 기능: 멤버 초대 · 역할, 감사 로그, 계정 · 데이터 삭제 | Step 9 |

- R-1: 에이전트를 저장할 때마다 DB 트리거가 그 버전의 설정을 `agent_versions`에 남긴다 (API · 프리셋 · 오피스 복제 · 가져오기 어느 길로 써도). 기존 에이전트는 지금 설정이 첫 버전. `GET /agents/{name}/versions`(최근 50개), `POST …/versions/{v}/restore`(그 설정을 새 버전으로 저장, 이력은 지우지 않음). 팀 화면 에이전트 편집 아래에 수정 이력: 버전마다 바뀐 항목(짧은 값은 `이전 → 이후`)과 시각, 되돌리기는 확인 창을 거친다.
- R-2: 작업을 만들 때 `overrides: { 에이전트: { cli, model } }`를 보내면 `tasks.overrides`에 남고(재실행도 같은 설정), 러너에 보낼 때 오피스 팀 설정 위에 얹는다. CLI를 바꾸면 팀의 모델은 버린다(다른 CLI용이라서). 없는 에이전트 · 모르는 CLI · 옵션처럼 보이는 모델은 400. 작성 화면의 `이번만` 버튼이 팀원마다 CLI · 모델 칸을 열고, 작업 상세에 "이번 작업만: reviewer → claude"로 보인다. 페르소나 · 스킬은 덮어쓰지 않는다(필요해지면 같은 자리에 더함).
- R-3: 한 계정에 5번 시도하면(첫 시도부터 15분 안) 그 계정 로그인을 15분 동안 막는다(429, 맞는 비밀번호도). 성공하면 셈을 지운다. 시도는 비밀번호 확인 전에 한 잠금 안에서 먼저 세어 동시 요청으로 5번을 넘지 못한다. IP가 아니라 계정으로 세는 건 프록시 뒤에서는 모든 요청이 프록시 주소이고 forwarded-for 헤더는 꾸밀 수 있어서다. 있는 계정만 세므로 기록은 사용자 수를 넘지 않고 아무것도 버릴 필요가 없다(보안 리뷰를 거쳐 정함: 크기 제한 + 버리기는 남의 잠금을 풀거나 모두를 막는 길이 됐다). 대가 둘: 6번 시도하면 그 이메일 계정이 있는지 알 수 있고, 남의 이메일을 알면 그 계정을 15분씩 잠글 수 있다. 서버 메모리에 두므로 재시작하면 잊는다(`ponytail:`, 서버를 여럿 띄우면 DB로).
- R-4: worktree를 만들 때 `git worktree add --lock --reason "crew-runner <pid>"`로 잠근다. 러너가 서버에 (다시) 연결할 때, 아직 아무것도 실행하지 않은 그 순간에 등록된 저장소마다 우리 폴더(`~/.local/share/crew/worktrees/<run id>`)의 worktree를 찾아, 잠근 프로세스가 살아 있는 다른 러너가 아니면 worktree와 `crew/<id>` 브랜치를 지운다(확인 대기 중인 실행은 worktree가 이미 없어서 브랜치가 남는다). 잠긴 worktree도 지우도록 `remove --force --force`. 등록에서 빠진 저장소의 폴더는 남는다(`ponytail:`).
- R-5: 스킬 가져오기 화면에 "GitHub에서 찾기". 서버가 api.github.com에만 묻는다(경로는 서버가 정하고 검색어는 퍼센트 인코딩한 값으로만, 리다이렉트 없음, 응답 5MB 이내). 서버에 `CREW_GITHUB_TOKEN`이 있으면 코드 검색으로 SKILL.md 파일을 바로 찾고, 없으면 저장소를 찾아(별 순) 저장소를 열면 기본 브랜치의 SKILL.md 목록을 보인다. 고르면 기존 가져오기(미리보기 → 저장)로 이어진다. 가져오기가 받지 않는 주소는 결과에서 뺀다. 한도에 걸리면 429와 토큰 안내. 서버 토큰이 비공개 저장소를 볼 수 있어도 결과는 공개 저장소만 보인다(검색 결과에서 비공개를 빼고, 저장소를 열 때 공개인지 먼저 확인. 보안 리뷰 지적). "설치"는 워크스페이스 스킬로 저장하는 것(작업과 함께 모든 러너로 감)이라 러너가 따로 설치하지 않는다.
- R-6a: 멤버 초대 · 역할. 소유자가 설정 → 멤버에서 역할(멤버 · 소유자)을 골라 초대 링크를 만든다. 링크는 한 번, 7일 동안 쓰이고, DB에는 토큰의 해시만 남아 만든 순간에만 보인다. 링크를 열면 로그인한 사람은 그 계정으로 들어가고, 아니면 그 자리에서 계정을 만든다(이미 있는 이메일이면 로그인 안내). 소유자는 역할을 바꾸고 멤버를 내보내며 안 쓴 링크를 취소한다. 누구나 스스로 나갈 수 있다. 마지막 소유자는 내려가거나 나갈 수 없다(행 잠금으로 동시 요청도 막음). 워크스페이스가 둘 이상이면 사이드바 위에서 고르고, 고른 것은 브라우저에 기억한다. 멤버는 지금처럼 워크스페이스의 모든 것을 쓴다. 역할로 갈리는 건 멤버 관리뿐이다(더 나눌 일이 생기면 `Member::owner()`를 거기에 건다).

### Step 5.5. 오픈 소스 공개 🚀
- 이름 중복 확인 (GitHub · crates.io · 도메인), 커밋 이력 전체 시크릿 스캔
- README (데모 GIF, 설치 한 줄, 구조도), CONTRIBUTING, SECURITY(취약점 제보 경로), 이슈 · PR 템플릿
- 러너 바이너리 릴리스 (GitHub Releases: macOS · Linux · Windows), Docker 이미지 공개
- 각 AI CLI 약관 관련 안내문 ("본인 계정 · 본인 PC에서 실행")
- **완료 기준**: 공개 저장소 + 설치 문서대로 동작하는 릴리스 v0.1.0

### Step 6. 작업 보드 + 수신함
- 칸반: 접수 / 실행 중 / 확인 대기 / 완료
- 수신함: 변경 승인, 에이전트 질문, 실패 알림
- 리뷰 루프: 리뷰어가 반려하면 개발 에이전트로 되돌림 (최대 N회)
- **완료 기준**: 여러 작업을 동시에 걸어 두고 수신함에서만 처리 가능

### Step 7. 스킬 라이브러리
- 러너가 스캔한 로컬 스킬 목록 (배정 가능 / 조회 전용 구분)
- 에이전트에 스킬 배정 → 실행 시 해당 CLI에 전달
- GitHub 저장소에서 스킬 검색 · 설치 (러너가 설치 수행)
- **완료 기준**: 웹에서 고른 스킬이 실제 실행 프롬프트에 반영됨

### Step 8. 오피스 템플릿
- 개발 / 문서 / 리서치 오피스 프리셋 (에이전트 구성 + 기본 흐름)
- 오피스 복제 · 커스터마이즈
- 에이전트 수정 이력(`agent_versions`) 보기 · 되돌리기
- 오피스를 `.md` 폴더로 내보내기 / 가져오기 (팀 구성 공유)
- 작업 생성 시 1회성 덮어쓰기 ("이번만 reviewer를 claude로")
- **완료 기준**: 신규 가입자가 템플릿을 골라 1분 안에 첫 작업 시작

### Step 9. 팀 기능
- 팀 워크스페이스: 멤버 초대 · 역할
- 감사 로그, 계정 · 데이터 삭제
- **완료 기준**: 셀프호스팅 서버 하나를 여러 명이 각자 러너로 함께 사용

### Step 10. 오피스 뷰 + 다듬기
- 자체 제작 일러스트로 에이전트 상태 시각화 (작업 중 · 대기)
- 온보딩, 빈 화면 안내, 에러 메시지 정리
- **완료 기준**: 첫 화면만 보고 팀이 무엇을 하는지 알 수 있음

### Step 11. v1.0
- 러너 자동 업데이트, 문서 사이트, 마이그레이션 · 업그레이드 가이드
- **완료 기준**: 안정 버전 v1.0 릴리스

### (선택) Step 12. 호스팅 클라우드
5장의 신호가 보일 때만 진행한다.
- Stripe 구독 · 한도 · 사용량 집계 (billing feature 켜기)
- 운영 모니터링 (로그 · 에러 추적 · 업타임), 이용약관 · 개인정보처리방침
- 호스팅 버전에 대한 각 AI 서비스 약관 재검토

> **MVP = Step 1~5, 공개 = Step 5.5.** 이후 순서는 이슈 · 사용자 피드백을 보고 조정한다.

---

## 7. 보안

| 위협 | 대응 |
|---|---|
| 서버 침해 시 사용자 PC에서 임의 명령 실행 | 러너는 등록된 프로젝트 폴더 안에서만 실행, 작업 실행 전 로컬 확인 옵션, 메시지 서명 |
| 러너 토큰 유출 | 토큰은 해시로만 저장, 웹에서 즉시 폐기 가능, 러너별 권한 |
| 워크스페이스 간 데이터 노출 | 모든 쿼리에 `workspace_id` 강제, 통합 테스트로 검증 |
| 에이전트가 프로젝트 밖 파일 수정 | worktree 격리 + CLI 샌드박스 모드 사용 |
| 결과 텍스트에 비밀값 포함 | 업로드 전 러너에서 `.env` · 키 패턴 마스킹 |

---

## 8. 리스크

| 리스크 | 대응 |
|---|---|
| **각 AI 서비스 약관** (구독 CLI를 제3자 서비스로 자동화) | 셀프호스팅은 본인 서버 · 본인 PC · 본인 로그인. 호스팅 클라우드를 할 경우에만 별도 재검토, 필요 시 BYOK 경로 제공 |
| 혼자 개발하다 지침 | 단계마다 동작하는 결과물로 끊기, 공개 후 기여자 유입 (good first issue 라벨) |
| 외부 PR로 러너에 악성 코드 유입 | 러너 · 프로토콜 변경은 메인테이너 2차 검토, 릴리스 바이너리는 CI에서만 빌드 · 서명 |
| 시크릿이 커밋 이력에 남음 | 공개 전 전체 이력 스캔 (gitleaks), 발견 시 키 폐기 후 이력 정리 |
| CLI 출력 형식 · 옵션 변경 | CLI별 어댑터를 러너에 격리, 러너 자동 업데이트 |
| CLI 응답 지연 (수십 초~수 분) | 실시간 이벤트, 단계별 타임아웃, 작업 동시 실행 |
| 사용자 구독 한도 소진 | 단계별 소요시간 · 횟수 표시, 작업당 최대 단계 수 |
| 설정을 바꾼 뒤 과거 결과를 재현 · 비교할 수 없음 | 실행 시 스냅샷 저장, 버전 이력 |
| 팀장이 계획 형식을 안 지킴 | JSON 스키마 강제 (`agy --json-schema`, `claude --output-format json`), 실패 시 1회 재요청 |
| 러너 설치가 진입장벽 | 설치 한 줄 + 페어링 코드, 설치 전 데모 오피스 체험 |
