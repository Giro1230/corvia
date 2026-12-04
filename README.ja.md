<p align="center">
  <img src="web/public/favicon.svg" width="88" height="88" alt="">
</p>

<h1 align="center">Corvia</h1>

<p align="center">
  いつも使っている AI CLI — <b>Claude Code · Codex · Antigravity</b> — をひとつのチームに。<br>
  役割・ペルソナ・スキルを与えて仕事を分担し、自分の PC で動かします。
</p>

<p align="center">
  <a href="LICENSE-AGPL"><img src="https://img.shields.io/badge/server-AGPL--3.0-7dd3b0" alt="server AGPL-3.0"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/runner-MIT-7dd3b0" alt="runner MIT"></a>
  <img src="https://img.shields.io/badge/self--hosted-Docker-2c3a45" alt="self-hosted">
  <img src="https://img.shields.io/badge/UI-EN%20·%20KO%20·%20JA-f2c66d" alt="EN · KO · JA">
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.ko.md">한국어</a> · <b>日本語</b>
</p>

<p align="center">
  <img src="docs/office.gif" width="760" alt="タスクを処理する Corvia のオフィス：オーケストレーターが円卓で計画を立て、リサーチャー・コーダー・レビュアーが順にデスクへ行って作業し、横のパネルに作業内容が表示されます">
</p>

## Corvia の特長

- **API キーは不要です。** ランナーが自分の PC で、すでにログイン済みの CLI をそのまま実行します。
- **エージェントごとに別の CLI・モデル。** リーダーは claude、リサーチャーは agy、レビュアーは codex のように混ぜられます。
- **リーダーが仕事を分けます。** タスクをひとつ依頼すると orchestrator が計画を立て、エージェントが順に処理し、レビュアーが通すまで直します。
- **コードの変更は別の場所で。** リポジトリは専用の worktree とブランチでだけ編集されます。diff を見て、反映・破棄・PR 作成を選べます。
- **すべて記録されます。** 誰がどの CLI・モデル・ペルソナ・スキルで何をしたか、ステップごとに残ります。
- **チームで使えます。** 招待リンク、オーナーとメンバーの役割、変更履歴、英語・韓国語・日本語の画面。

## しくみ

```mermaid
flowchart LR
  B[ブラウザ] <--> S[corvia server<br>+ Postgres]
  S <-- WebSocket --> R1[自分の PC<br>corvia runner]
  S <-- WebSocket --> R2[メンバーの PC<br>corvia runner]
  R1 --> C1[claude · codex · agy]
  R2 --> C2[claude · codex · agy]
```

サーバーが持つのは計画・状態・履歴だけです。CLI はいつも**それぞれの PC で、それぞれのアカウントで**実行されます。

## クイックスタート

**必要なもの**：[Docker](https://docs.docker.com/get-docker/)、ログイン済みの AI CLI ひとつ以上（`claude`・`codex`・`agy`）

**1. サーバー**

```bash
git clone https://github.com/Giro1230/corvia.git && cd corvia
cp .env.example .env          # まずデータベースのパスワードを変更
docker compose up -d
docker compose logs server | grep setup
```

ログの `first-run setup: open /?setup=…` を `http://localhost:3000/?setup=…` として開き、管理者とワークスペースを作成します。このワンタイムトークンがなければ、誰も管理者になれません。

**2. ランナー**（AI CLI がある PC で）

```bash
curl -fsSL https://raw.githubusercontent.com/Giro1230/corvia/main/install.sh | sh   # macOS・Linux、ソースから: cargo install --path crates/corvia
corvia runner login http://localhost:3000 ABCD-EFGH   # 設定 → + ランナーを接続 に表示されるコマンド
corvia runner install    # バックグラウンドで実行、再起動後も自動で
```

設定画面でランナーが「接続中」になり、CLI の一覧が見えれば準備完了です。`corvia runner status` で実行中かどうかと最近のログを確認し、`corvia runner uninstall` で止めます。ターミナルで直接動かすなら `corvia runner`。

**3. 最初のタスク**

**タスク**画面にやることを書いて**依頼**（⌘↵）。ステップごとの結果がリアルタイムで表示され、**オフィス**では誰が作業中かが見えます。

## 使い方

<details>
<summary><b>コードを編集させる（プロジェクト）</b></summary>

ランナーの PC で git リポジトリを登録します。バックグラウンドにインストールしたランナーは自動で再起動してサーバーに知らせます。

```bash
corvia runner project add ~/code/my-app
```

タスクを依頼するときにプロジェクトを選ぶと：

1. ランナーが `corvia/<id>` ブランチで専用の worktree を作り、エージェントは**その中だけ**を編集します。自分の作業フォルダはそのままです。
2. 終わると変更がコミットされ、diff が**確認待ち**として表示されます。
3. **反映**（元のブランチに merge）・**破棄**（ブランチを削除）・**PR を作成** から選びます。

登録していないフォルダには、サーバーが何を求めてもランナーは触れません。
</details>

<details>
<summary><b>オフィス（複数のチーム）</b></summary>

**チーム**画面の上でオフィスを選ぶか作成します。

- プリセット：**開発**（コード修正・レビュー）、**ドキュメント**（議事録・レポート）、**リサーチ**（資料の比較・根拠の整理）
- 今のオフィスを複製、または orchestrator だけの空のオフィス
- チームと使っているスキルを `.corvia.json` ひとつに**エクスポート**し、別のワークスペースで**インポート**
</details>

<details>
<summary><b>エージェントの設定を変える</b></summary>

| 項目 | |
|---|---|
| CLI | `claude` · `codex` · `agy` |
| モデル | 空欄なら CLI の既定値。例：`opus`、`gpt-6` |
| ペルソナ | 役割・口調・ルール |
| スキル | **スキル**画面で書いたものや GitHub から取り込んだワークスペーススキル、またはランナーにインストールされた `SKILL.md` |
| キャラクター | オフィスを歩き回る姿 |

変更は**次のタスクから**反映され、過去のタスクには当時の設定がそのまま残ります。
</details>

<details>
<summary><b>サーバーなしで一度だけ試す</b></summary>

```bash
corvia runner --local "摂氏を華氏に変換する Rust の関数を書いてレビューして"
corvia runner --scan     # インストール済みの CLI とスキルを確認
```

クローンした `corvia` フォルダで実行してください。チームはそのフォルダの `agents/*.md`・`skills/*.md` から読み込みます。
</details>

## インターネット上のサーバーに置く

サーバーは `127.0.0.1:3000` でだけ待ち受け、外からは HTTPS プロキシ経由で入ります。ドメイン `corvia.example.com` をサーバーに向けた Linux を想定しています。

**1.** `.env` で `POSTGRES_PASSWORD` を決め（最初の起動前に！）、`CORVIA_COOKIE_SECURE=true` にしてから `docker compose up -d`。

**2.** [Caddy](https://caddyserver.com/docs/install) で HTTPS を付けます。証明書と WebSocket は自動で扱われます。`/etc/caddy/Caddyfile`：

```
corvia.example.com {
    reverse_proxy 127.0.0.1:3000
}
```

**3.** ランナーは `https://` のアドレスで接続します（通信は自動で `wss://` になります）。

```bash
corvia runner login https://corvia.example.com ABCD-EFGH
```

- ファイアウォールで開けるのは 80 と 443 だけ。3000（サーバー）と 5433（データベース）はサーバー内に閉じておきます。
- バックアップ：`docker compose exec db pg_dump -U corvia corvia > corvia-$(date +%F).sql`
- アップデート：`git pull && docker compose up -d --build`（データベースの変更は起動時に自動で適用）

## 設定

すべての値は [`.env.example`](.env.example) に説明付きで載っています。

| 変数 | 既定値 | |
|---|---|---|
| `POSTGRES_PASSWORD` | `corvia` | データベースのパスワード。最初の起動前に変更 |
| `CORVIA_COOKIE_SECURE` | `false` | HTTPS の後ろでは `true` |
| `CORVIA_GITHUB_TOKEN` | （なし） | スキル画面の検索（skills.sh、次に GitHub）で GitHub のリクエスト上限を上げる。公開リポジトリだけを読める fine-grained トークンで十分 |
| `CORVIA_SETUP_TOKEN` | ランダム | 初回セットアップのトークンを固定 |
| `CORVIA_DB_PORT` | `5433` | データベースのローカルポート |
| `CORVIA_ADDR` | `127.0.0.1:3000` | サーバーのアドレス（Docker では `0.0.0.0:3000`） |
| `CORVIA_WEB_DIR` | `web/dist` | ビルド済みの Web ファイル |
| `CORVIA_RUNNER_CONFIG` | `~/.config/corvia/runner.json` | ランナーのトークンファイル（1 台で複数のランナー） |

## 開発

```bash
docker compose up -d db
DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia cargo run -- server
cd web && npm install && npm run dev      # http://localhost:5173、/api は :3000 へ
DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia cargo test
```

- Web：React + Vite + TypeScript、Tailwind CSS v4、shadcn/ui、React Router、TanStack Query。画面は `web/src/features/<画面>/`。
- 言語：画面ごとに `texts.ts` に韓国語・英語・日本語をまとめて置きます（`web/src/lib/i18n.ts`）。サーバーのメッセージは `tr!`（`crates/server/src/i18n.rs`）。
- 設計は [PLAN.md](PLAN.md)、デザインの基準とピクセルアートの作り方は [DESIGN.md](DESIGN.md)（どちらも韓国語）。

| フォルダ | 内容 | ライセンス |
|---|---|---|
| `crates/core` | エージェントファイル・プロンプト・サーバー↔ランナーのプロトコル | MIT |
| `crates/runner` | CLI の実行・スキャン・サーバーとの接続 | MIT |
| `crates/server` | API・認証・ランナーハブ・タスクキュー | AGPL-3.0 |
| `crates/corvia` | `corvia server` / `corvia runner` の実行ファイル | AGPL-3.0 |
| `web` | React の Web アプリ | AGPL-3.0 |
| `web/public/office`、`art/` | オフィスのピクセルアート（自作、ツールは `tools/art`） | AGPL-3.0 |
| `web/public/fonts/Galmuri11-Bold.woff2` | Galmuri11（Lee Minseo、[quiple/galmuri](https://github.com/quiple/galmuri)） | OFL-1.1 |

## セキュリティと利用規約

- 脆弱性は公開 issue ではなく、[SECURITY.md](SECURITY.md) の方法で報告してください。
- 各 AI CLI は**自分のアカウントで、自分の PC で**実行されます。利用前に各サービスの利用規約を確認してください。
