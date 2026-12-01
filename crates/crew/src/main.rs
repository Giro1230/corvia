use crew_runner::{local, scan};
use std::{path::Path, process::exit};

const USAGE: &str = "usage:
  crew runner --local \"할 일\"   이 PC에서 바로 실행 (agents/, skills/ 는 현재 폴더 기준)
  crew runner --scan            설치된 CLI · 스킬 확인";

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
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

fn print_event(e: local::Event) {
    match e {
        local::Event::Plan(text) => println!("=== 계획 ===\n{text}\n"),
        local::Event::StepStart { agent, instruction } => {
            let model = agent
                .model
                .as_deref()
                .map(|m| format!(" · {m}"))
                .unwrap_or_default();
            println!(
                "=== {} ({}{model}) ===\n> {instruction}\n",
                agent.name, agent.cli
            );
        }
        local::Event::StepDone { output, .. } => println!("{output}\n"),
    }
}

async fn print_scan() {
    println!("== CLI");
    let found = scan::clis().await;
    for cli in scan::CLIS {
        match found.iter().find(|(c, _)| *c == cli) {
            Some((_, v)) => println!("  ✓ {cli:<7} {v}"),
            None => println!("  ✗ {cli:<7} 설치 안 됨"),
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let skills = scan::skills(Path::new(&home));
    println!("\n== 스킬 ({}개)", skills.len());
    for s in skills {
        let desc: String = s.description.chars().take(60).collect();
        println!("  [{:<6}] {:<28} {desc}", s.cli, s.name);
    }
}
