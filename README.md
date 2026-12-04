<p align="center">
  <img src="web/public/favicon.svg" width="88" height="88" alt="">
</p>

<h1 align="center">Corvia</h1>

<p align="center">
  The AI CLIs you already use — <b>Claude Code · Codex · Antigravity</b> — working as one team.<br>
  Give them roles, personas and skills, hand out the work, and run it on your own machine.
</p>

<p align="center">
  <a href="LICENSE-AGPL"><img src="https://img.shields.io/badge/server-AGPL--3.0-7dd3b0" alt="server AGPL-3.0"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/runner-MIT-7dd3b0" alt="runner MIT"></a>
  <img src="https://img.shields.io/badge/self--hosted-Docker-2c3a45" alt="self-hosted">
  <img src="https://img.shields.io/badge/UI-EN%20·%20KO%20·%20JA-f2c66d" alt="EN · KO · JA">
</p>

<p align="center">
  <b>English</b> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a>
</p>

<p align="center">
  <img src="docs/office.gif" width="760" alt="The Corvia office during one task: the orchestrator plans at the round table, then the researcher, coder and reviewer each walk to a desk and work while the side panel shows what they are doing">
</p>

## Why Corvia

- **No API keys.** The runner starts the CLIs on your machine, with the logins you already have.
- **A different CLI and model per agent.** A claude lead, an agy researcher and a codex reviewer can share one team.
- **The lead splits the work.** Hand over one task: the orchestrator plans it, agents take the steps in turn, and the reviewer sends it back until it passes.
- **Code changes stay apart.** Repositories are only edited in a separate worktree and branch. You read the diff and choose merge, discard or open a PR.
- **Everything is recorded.** Who did what, with which CLI, model, persona and skills, step by step.
- **Built for teams.** Invite links, owner and member roles, a history of changes, and an interface in English, Korean and Japanese.

## How it works

```mermaid
flowchart LR
  B[Browser] <--> S[corvia server<br>+ Postgres]
  S <-- WebSocket --> R1[Your PC<br>corvia runner]
  S <-- WebSocket --> R2[Teammate's PC<br>corvia runner]
  R1 --> C1[claude · codex · agy]
  R2 --> C2[claude · codex · agy]
```

The server only keeps plans, status and history. The CLIs always run **on each person's machine, under their own account**.

## Quick start

**You need**: [Docker](https://docs.docker.com/get-docker/) and at least one AI CLI you're logged in to (`claude`, `codex`, `agy`).

**1. Server**

```bash
git clone https://github.com/Giro1230/corvia.git && cd corvia
cp .env.example .env          # change the database password first
docker compose up -d
docker compose logs server | grep setup
```

Open the `first-run setup: open /?setup=…` link as `http://localhost:3000/?setup=…` and create the admin account and workspace. Without this one-time token nobody can become admin.

**2. Runner** (on a machine with an AI CLI)

```bash
curl -fsSL https://raw.githubusercontent.com/Giro1230/corvia/main/install.sh | sh   # macOS · Linux; from source: cargo install --path crates/corvia
corvia runner login http://localhost:3000 ABCD-EFGH   # the command shown in Settings → + Connect a runner
corvia runner install    # runs in the background, and again after a restart
```

When Settings shows the runner as connected, with its CLIs, you're ready. `corvia runner status` shows it is running and its last log lines; `corvia runner uninstall` stops it. To run it in a terminal instead, use `corvia runner`.

**3. First task**

Write it on the **Tasks** page and press **Assign** (⌘↵). Each step's result streams in, and the **Office** shows who is working.

## Using it

<details>
<summary><b>Let agents edit code (projects)</b></summary>

Register a git repository on the runner's machine. A runner installed in the background restarts by itself to report it.

```bash
corvia runner project add ~/code/my-app
```

Pick the project when you assign a task:

1. The runner creates a separate worktree on a `corvia/<id>` branch, and agents edit **only there**. Your own working folder is untouched.
2. When they finish, the change is committed and its diff shows up as **awaiting review**.
3. Choose **Merge** (into the original branch), **Discard** (delete the branch) or **Open a PR**.

The runner never touches a folder you didn't register, whatever the server asks.
</details>

<details>
<summary><b>Offices (several teams)</b></summary>

Pick or create an office at the top of the **Team** page.

- Presets: **Dev** (code changes, review), **Docs** (minutes, reports), **Research** (compare sources, back claims)
- Duplicate the current office, or start empty with only the orchestrator
- **Export** a team and the skills it uses as one `.corvia.json`, and **Import** it in another workspace
</details>

<details>
<summary><b>Changing an agent</b></summary>

| Field | |
|---|---|
| CLI | `claude` · `codex` · `agy` |
| Model | Empty means the CLI's default. E.g. `opus`, `gpt-6` |
| Persona | Role, tone, rules |
| Skills | Workspace skills written on the **Skills** page or imported from GitHub, or `SKILL.md` files installed on the runner |
| Character | How they look walking around the office |

Changes apply **from the next task**; past tasks keep the settings they ran with.
</details>

<details>
<summary><b>Try it once without a server</b></summary>

```bash
corvia runner --local "Write a Rust function that converts Celsius to Fahrenheit, then review it"
corvia runner --scan     # installed CLIs and skills
```

Run it in the cloned `corvia` folder: the team is read from its `agents/*.md` and `skills/*.md` files.
</details>

## Put it on a server

The server listens on `127.0.0.1:3000` only; the outside world reaches it through an HTTPS proxy. This assumes a Linux server with the domain `corvia.example.com` pointing at it.

**1.** In `.env`, set `POSTGRES_PASSWORD` (before the first start!) and `CORVIA_COOKIE_SECURE=true`, then `docker compose up -d`.

**2.** Put [Caddy](https://caddyserver.com/docs/install) in front for HTTPS. It gets certificates and passes WebSockets through on its own. `/etc/caddy/Caddyfile`:

```
corvia.example.com {
    reverse_proxy 127.0.0.1:3000
}
```

**3.** Pair runners with the `https://` address (the connection becomes `wss://` automatically).

```bash
corvia runner login https://corvia.example.com ABCD-EFGH
```

- Open only ports 80 and 443. 3000 (server) and 5433 (database) stay inside the server.
- Backup: `docker compose exec db pg_dump -U corvia corvia > corvia-$(date +%F).sql`
- Update: `git pull && docker compose up -d --build` (database changes apply at startup)

## Configuration

Every value is explained in [`.env.example`](.env.example).

| Variable | Default | |
|---|---|---|
| `POSTGRES_PASSWORD` | `corvia` | Database password. Change it before the first start |
| `CORVIA_COOKIE_SECURE` | `false` | `true` behind HTTPS |
| `CORVIA_GITHUB_TOKEN` | (none) | Raises GitHub's request limit for skill search (skills.sh, then GitHub) on the Skills page. A fine-grained token reading public repositories only is enough |
| `CORVIA_SETUP_TOKEN` | random | Fix the first-run setup token |
| `CORVIA_DB_PORT` | `5433` | Local port of the database |
| `CORVIA_ADDR` | `127.0.0.1:3000` | Server address (`0.0.0.0:3000` in Docker) |
| `CORVIA_WEB_DIR` | `web/dist` | Built web files |
| `CORVIA_RUNNER_CONFIG` | `~/.config/corvia/runner.json` | Runner token file (several runners on one machine) |

## Development

```bash
docker compose up -d db
DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia cargo run -- server
cd web && npm install && npm run dev      # http://localhost:5173, /api goes to :3000
DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia cargo test
```

- Web: React + Vite + TypeScript, Tailwind CSS v4, shadcn/ui, React Router, TanStack Query. Pages live in `web/src/features/<page>/`.
- Languages: each page keeps its Korean, English and Japanese texts together in `texts.ts` (`web/src/lib/i18n.ts`). Server messages use `tr!` (`crates/server/src/i18n.rs`).
- Design notes are in [PLAN.md](PLAN.md) and, for the visual rules and how the pixel art is made, [DESIGN.md](DESIGN.md) (both in Korean).

| Folder | What | License |
|---|---|---|
| `crates/core` | Agent files, prompts, server↔runner protocol | MIT |
| `crates/runner` | Running CLIs, scanning, talking to the server | MIT |
| `crates/server` | API, auth, runner hub, task queue | AGPL-3.0 |
| `crates/corvia` | The `corvia server` / `corvia runner` binary | AGPL-3.0 |
| `web` | React web app | AGPL-3.0 |
| `web/public/office`, `art/` | Office pixel art (our own, tools in `tools/art`) | AGPL-3.0 |
| `web/public/fonts/Galmuri11-Bold.woff2` | Galmuri11 (Lee Minseo, [quiple/galmuri](https://github.com/quiple/galmuri)) | OFL-1.1 |

## Security and terms

- Please report vulnerabilities as described in [SECURITY.md](SECURITY.md), not in public issues.
- Each AI CLI runs **under your own account, on your own machine**. Check each service's terms before using it this way.
