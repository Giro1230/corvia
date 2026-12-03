//! One run: the orchestrator plans, then each step runs on its agent's CLI.
//! A review agent that doesn't pass sends the work back to the previous step's agent.
use corvia_core::{
    agent::{passed, plan_prompt, review_rule, step_prompt, system_prompt, Agent},
    plan::parse_plan,
    protocol::RunEvent,
};
use std::{collections::BTreeMap, future::Future, path::Path};

/// One CLI call. A trait so tests can run the flow with a fake CLI.
pub trait Ask {
    /// `progress` receives the step's live text while it runs.
    fn ask(
        &self,
        agent: &Agent,
        prompt: &str,
        progress: &(dyn Fn(String) + Sync),
    ) -> impl Future<Output = Result<String, String>> + Send;
}

/// The real one: runs the agent's CLI, in `cwd` (a project worktree it may edit) if given.
pub struct Cli<'a> {
    pub cwd: Option<&'a Path>,
}

impl Ask for Cli<'_> {
    fn ask(
        &self,
        agent: &Agent,
        prompt: &str,
        progress: &(dyn Fn(String) + Sync),
    ) -> impl Future<Output = Result<String, String>> + Send {
        crate::cli::ask(agent, prompt, self.cwd, progress)
    }
}

/// Fix → re-review rounds per review step before moving on.
// ponytail: fixed; make it per agent when someone needs more.
pub const MAX_REVIEW_ROUNDS: u32 = 2;

pub async fn orchestrate(
    agents: &BTreeMap<String, Agent>,
    task: &str,
    skill_doc: impl Fn(&str) -> Result<String, String>,
    ask: &impl Ask,
    on: impl Fn(RunEvent) + Sync,
) -> Result<(), String> {
    let orch = agents.get("orchestrator").ok_or("no orchestrator agent")?;
    let team: Vec<&Agent> = agents
        .values()
        .filter(|a| a.name != "orchestrator")
        .collect();

    let plan_text = ask
        .ask(
            orch,
            &plan_prompt(&system_prompt(orch, &skill_doc)?, &team, task),
            &|_| {},
        )
        .await?;
    on(RunEvent::Plan {
        text: plan_text.clone(),
    });
    let plan = parse_plan(&plan_text, |n| {
        n != "orchestrator" && agents.contains_key(n)
    });
    if plan.is_empty() {
        return Err("orchestrator returned no `agent: instruction` lines".into());
    }

    let mut s = Steps {
        task,
        skill_doc: &skill_doc,
        ask,
        on: &on,
        idx: 0,
    };
    let mut prev = String::new();
    // the last non-review step: where a failed review sends the work back
    let mut maker: Option<(&Agent, String)> = None;
    for (name, instruction) in plan {
        let a = &agents[&name];
        prev = s.run(a, &instruction, &prev).await?;
        if !a.review {
            maker = Some((a, prev.clone()));
            continue;
        }
        let Some((fixer, made)) = &mut maker else {
            continue;
        };
        for round in 1..=MAX_REVIEW_ROUNDS {
            if passed(&prev) {
                break;
            }
            let who = &a.name;
            let context = tr!(
                "## 네 이전 결과\n{made}\n\n## {who}의 리뷰 지적\n{prev}",
                "## Your previous result\n{made}\n\n## Review notes from {who}\n{prev}",
                "## あなたの前回の結果\n{made}\n\n## {who} のレビュー指摘\n{prev}"
            );
            let fix = tr!(
                "리뷰 지적을 반영해 고쳐라 ({round}차)",
                "Fix what the review pointed out (round {round})",
                "レビューの指摘を反映して直せ（{round} 回目）"
            );
            *made = s.run(fixer, &fix, &context).await?;
            let again = tr!(
                "수정본을 다시 검토해라 ({round}차)",
                "Review the fixed version again (round {round})",
                "修正版をもう一度レビューせよ（{round} 回目）"
            );
            prev = s.run(a, &again, made).await?;
        }
    }
    Ok(())
}

struct Steps<'a, S, A, O> {
    task: &'a str,
    skill_doc: &'a S,
    ask: &'a A,
    on: &'a O,
    idx: u32,
}

impl<S, A, O> Steps<'_, S, A, O>
where
    S: Fn(&str) -> Result<String, String>,
    A: Ask,
    O: Fn(RunEvent) + Sync,
{
    /// One step: events around one CLI call. Review agents get the verdict rule appended.
    async fn run(&mut self, a: &Agent, instruction: &str, prev: &str) -> Result<String, String> {
        let idx = self.idx;
        self.idx += 1;
        (self.on)(RunEvent::StepStart {
            idx,
            agent: a.name.clone(),
            instruction: instruction.to_string(),
        });
        let mut system = system_prompt(a, self.skill_doc)?;
        if a.review {
            system.push_str(&review_rule());
        }
        let on = self.on;
        let progress = move |text: String| on(RunEvent::StepProgress { idx, text });
        let output = self
            .ask
            .ask(
                a,
                &step_prompt(&system, self.task, prev, instruction),
                &progress,
            )
            .await?;
        (self.on)(RunEvent::StepDone {
            idx,
            output: output.clone(),
        });
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use corvia_core::agent::parse_agent;
    use std::sync::Mutex;

    fn team() -> BTreeMap<String, Agent> {
        [
            ("orchestrator", false),
            ("coder", false),
            ("reviewer", true),
        ]
        .into_iter()
        .map(|(n, review)| {
            let mut a = parse_agent(n, "---\ncli: claude\n---\np").unwrap();
            a.review = review;
            (n.to_string(), a)
        })
        .collect()
    }

    /// Fake CLI: records prompts; `reviews` are the reviewer's answers in order.
    #[derive(Default)]
    struct Fake {
        calls: Mutex<Vec<(String, String)>>,
        reviews: Mutex<Vec<String>>,
    }

    impl Ask for Fake {
        fn ask(
            &self,
            a: &Agent,
            prompt: &str,
            progress: &(dyn Fn(String) + Sync),
        ) -> impl Future<Output = Result<String, String>> + Send {
            progress(format!("{} 작성 중", a.name));
            let mut calls = self.calls.lock().unwrap();
            calls.push((a.name.clone(), prompt.to_string()));
            let out = match a.name.as_str() {
                "orchestrator" => "coder: 짜라\nreviewer: 봐라".to_string(),
                "coder" => format!("코드 v{}", calls.len()),
                _ => self.reviews.lock().unwrap().remove(0),
            };
            std::future::ready(Ok(out))
        }
    }

    async fn run(verdicts: &[&str]) -> (Vec<String>, Vec<(String, String)>) {
        let fake = Fake {
            reviews: Mutex::new(verdicts.iter().map(|v| v.to_string()).collect()),
            ..Default::default()
        };
        let events = Mutex::new(vec![]);
        let on = |e: RunEvent| events.lock().unwrap().push(e);
        orchestrate(&team(), "task", |_| Ok(String::new()), &fake, on)
            .await
            .unwrap();
        let events = events.into_inner().unwrap();
        // every step streams progress between its start and its end
        for w in events.windows(2) {
            if let RunEvent::StepStart { idx, agent, .. } = &w[0] {
                assert_eq!(
                    w[1],
                    RunEvent::StepProgress {
                        idx: *idx,
                        text: format!("{agent} 작성 중")
                    }
                );
            }
        }
        let steps = events
            .into_iter()
            .filter_map(|e| match e {
                RunEvent::StepStart { agent, .. } => Some(agent),
                _ => None,
            })
            .collect();
        (steps, fake.calls.into_inner().unwrap())
    }

    #[tokio::test]
    async fn failed_review_goes_back_to_the_maker() {
        let (steps, calls) = run(&["- 버그: 0 처리 누락", "LGTM"]).await;
        assert_eq!(steps, ["coder", "reviewer", "coder", "reviewer"]);
        let fix = &calls[3].1; // orchestrator, coder, reviewer, coder(fix)
        assert!(fix.contains("0 처리 누락") && fix.contains("코드 v2") && fix.contains("(1차)"));
        assert!(calls[2].1.contains("판정 규칙")); // reviewer gets the verdict rule
        assert!(!calls[1].1.contains("판정 규칙"));
    }

    #[tokio::test]
    async fn review_rounds_are_capped() {
        let (steps, _) = run(&["no", "no", "still no"]).await;
        assert_eq!(steps.len(), 2 + 2 * MAX_REVIEW_ROUNDS as usize);
        let (steps, _) = run(&["LGTM"]).await;
        assert_eq!(steps, ["coder", "reviewer"]);
    }
}
