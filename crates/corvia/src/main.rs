use corvia_core::protocol::RunEvent;
use corvia_runner::{local, remote, scan, service};
use std::{path::Path, process::exit};

const USAGE: &str = "usage:
  corvia server                     run the server (needs DATABASE_URL; CORVIA_ADDR defaults to 127.0.0.1:3000)
  corvia runner login <url> <code>  pair this PC with a server (the command shown in Settings)
  corvia runner install             run the runner in the background, also after a restart
  corvia runner status              is it running, and its last log lines
  corvia runner uninstall           stop running it in the background
  corvia runner                     run it here, in this terminal
  corvia runner --local \"task\"      run once on this PC (agents/ and skills/ from the current folder)
  corvia runner --scan              list installed CLIs and skills";

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["server"] => serve().await,
        ["runner"] => remote::serve().await,
        ["runner", "login", server, code] => remote::login(server, code).await.map(|path| {
            println!(
                "paired. token saved to {}\n\
                 now run: corvia runner install   (in the background, from now on)\n\
                 or:      corvia runner           (in this terminal)",
                path.display()
            )
        }),
        ["runner", "install"] => service::install().map(|m| println!("{m}")),
        ["runner", "uninstall"] => service::uninstall().map(|m| println!("{m}")),
        ["runner", "status"] => service::status().map(|m| println!("{m}")),
        ["runner", "project", "add", path, rest @ ..] if rest.len() <= 1 => {
            remote::add_project(Path::new(path), rest.first().copied())
                .await
                .and_then(|name| restarted().map(|how| println!("project `{name}` added. {how}")))
        }
        ["runner", "project", "list"] => remote::load_config().map(|c| {
            for (name, path) in c.projects {
                println!("{name}\t{}", path.display());
            }
        }),
        ["runner", "project", "remove", name] => remote::remove_project(name)
            .and_then(|()| restarted().map(|how| println!("removed. {how}"))),
        ["runner", "--scan"] => {
            print_scan().await;
            Ok(())
        }
        ["runner", "--local", task @ ..] if !task.is_empty() => {
            local::run(Path::new("."), &task.join(" "), print_event).await
        }
        _ => {
            eprintln!("{USAGE}");
            exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        exit(1);
    }
}

/// After a config change: the background runner restarts by itself; one in a terminal can't.
fn restarted() -> Result<&'static str, String> {
    if service::installed() {
        service::restart()?;
        Ok("the background runner restarted with it")
    } else {
        Ok("restart `corvia runner` to report it")
    }
}

fn print_event(e: RunEvent) {
    match e {
        RunEvent::Plan { text } => println!("=== plan ===\n{text}\n"),
        RunEvent::StepStart {
            agent, instruction, ..
        } => println!("=== {agent} ===\n> {instruction}\n"),
        RunEvent::StepDone { output, .. } => println!("{output}\n"),
        RunEvent::Failed { .. }
        | RunEvent::Changes { .. }
        | RunEvent::StepProgress { .. }
        | RunEvent::Done => {}
    }
}

async fn print_scan() {
    println!("== CLI");
    let found = scan::clis().await;
    for cli in scan::CLIS {
        match found.iter().find(|(c, _)| *c == cli) {
            Some((_, v)) => println!("  ✓ {cli:<7} {v}"),
            None => println!("  ✗ {cli:<7} not installed"),
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let skills = scan::skills(Path::new(&home));
    println!("\n== Skills ({})", skills.len());
    for s in skills {
        let desc: String = s.description.chars().take(60).collect();
        println!("  [{:<6}] {:<28} {desc}", s.cli, s.name);
    }
}

async fn serve() -> Result<(), String> {
    let env = |k: &str, default: &str| std::env::var(k).unwrap_or_else(|_| default.to_string());
    let db_url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required")?;
    let addr = env("CORVIA_ADDR", "127.0.0.1:3000");
    let web_dir = env("CORVIA_WEB_DIR", "web/dist");

    let db = sqlx::PgPool::connect(&db_url)
        .await
        .map_err(|e| format!("database: {e}"))?;
    corvia_server::prepare(&db).await?;
    let setup_token = corvia_server::setup_token(std::env::var("CORVIA_SETUP_TOKEN").ok());
    if corvia_server::needs_setup(&db)
        .await
        .map_err(|e| format!("database: {e}"))?
    {
        println!("first-run setup: open /?setup={setup_token} on this server");
    }
    let state = corvia_server::AppState::new(
        db,
        env("CORVIA_COOKIE_SECURE", "false") == "true",
        setup_token,
    );

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("{addr}: {e}"))?;
    println!("corvia server on http://{addr}");
    axum::serve(listener, corvia_server::app(state, &web_dir))
        .await
        .map_err(|e| e.to_string())
}
