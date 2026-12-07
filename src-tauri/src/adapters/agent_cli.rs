//! The local consumer sleeps on the same change notification as MCP long polls.
//! A queued CLI request is persisted as running before any provider is launched.
use crate::application::ReviewService;
use crate::domain::{Address, Delivery, Origin, Phase};
use crate::feedback::{Completion, Job, validate_cli};
use serde_json::{Value, json};
use std::{
    env, io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
    time,
};
use uuid::Uuid;

pub async fn watch(service: Arc<ReviewService>) {
    let mut changes = service.changes.subscribe();
    loop {
        let next = service.read(|docs| {
            for d in docs {
                for f in &d.feedback {
                    if f.delivery != Delivery::Cli || f.phase != Phase::Queued {
                        continue;
                    }
                    let address = Address {
                        session: d.session.clone(),
                        agent: f.origin.agent.clone(),
                        agent_session_id: f.origin.agent_session_id.clone(),
                    };
                    if !docs.iter().any(|doc| {
                        doc.feedback.iter().any(|other| {
                            other.phase == Phase::Running && address.matches(&other.origin)
                        })
                    }) {
                        return Some((address, f.id.clone()));
                    }
                }
            }
            None
        });
        let Some((address, id)) = next else {
            if changes.changed().await.is_err() {
                return;
            }
            continue;
        };
        let token = Uuid::new_v4().to_string();
        match service.claim(&address, &id, &token, Delivery::Cli) {
            Ok(job) => {
                let result = run(&job, None).await;
                let (phase, completion) = match result {
                    Ok(c) => (Phase::Applied, c),
                    Err((p, reply)) => (
                        p,
                        Completion {
                            work_title: None,
                            reply,
                            blocks: vec![],
                        },
                    ),
                };
                // Retry persistence, never the provider call. An app restart fences an unfinished claim.
                loop {
                    if service
                        .finish(&address, &id, &token, phase, completion.clone())
                        .is_ok()
                    {
                        break;
                    }
                    time::sleep(Duration::from_secs(2)).await;
                }
            }
            Err(_) => time::sleep(Duration::from_millis(350)).await,
        }
    }
}

type Error = (Phase, String);
fn uncertain(e: impl ToString) -> Error {
    (Phase::Uncertain, e.to_string())
}
fn failed(e: impl ToString) -> Error {
    (Phase::Failed, e.to_string())
}

fn search_path() -> Result<std::ffi::OsString, Error> {
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .iter()
        .flat_map(env::split_paths)
        .filter(|p| p.is_absolute())
        .collect();
    if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
        dirs.extend([".local/bin", ".cargo/bin", ".bun/bin", "Library/pnpm"].map(|s| home.join(s)));
    }
    #[cfg(unix)]
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from));
    env::join_paths(dirs).map_err(failed)
}

async fn limited(reader: impl AsyncRead + Unpin, max: u64) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    reader.take(max + 1).read_to_end(&mut data).await?;
    if data.len() as u64 > max {
        return Err(io::Error::other("CLI 출력 한도를 초과했습니다."));
    }
    Ok(data)
}

async fn run(job: &Job, executable: Option<&Path>) -> Result<Completion, Error> {
    let agent = validate_cli(&job.origin).map_err(failed)?;
    let Origin {
        cwd,
        agent_session_id: id,
        ..
    } = &job.origin;
    let mut command = Command::new(executable.unwrap_or_else(|| Path::new(agent)));
    match agent {
        "claude" => {
            command.args(["--print", "--output-format", "json", "--resume", id]);
        }
        "codex" => {
            command.args(["exec", "--json", "--skip-git-repo-check", "resume", id, "-"]);
        }
        "pi" => {
            command.args(["--print", "--mode", "json", "--session", id]);
        }
        _ => return Err(failed("지원하지 않는 CLI입니다.")),
    }
    let context =
        json!({"session":job.session,"goal":job.goal,"file":job.file,"request_id":job.id});
    let input = format!(
        "Sidecar Review feedback for this existing conversation. Apply the reviewer's request in this workspace. For a question, answer it directly. Return your final response as JSON: {{\"reply\":\"your answer in the reviewer's language\",\"blocks\":[]}}. For changed blocks also supply a short top-level work_title describing the change across files. Put any requested review blocks inside the top-level blocks array, never as Markdown inside reply. Supported code block: {{\"type\":\"code\",\"file\":\"path\",\"code\":\"contents\"}}. For changes use: {{\"type\":\"diff\",\"file\":\"path\",\"before\":\"...\",\"after\":\"...\"}}. Sidecar will publish the response atomically; do not call push_review or finish_feedback for this request.\nReview context: {context}\n\nReviewer feedback:\n{}",
        job.text
    );
    let mut child = command
        .current_dir(cwd)
        .env("PATH", search_path()?)
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| failed(format!("{agent} 실행 실패: {e}")))?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let write = async move {
        stdin.write_all(input.as_bytes()).await?;
        stdin.shutdown().await
    };
    let execution = async {
        tokio::try_join!(
            child.wait(),
            limited(stdout, 32 * 1024 * 1024),
            limited(stderr, 2 * 1024 * 1024),
            write
        )
    };
    let (status, out, err, ()) = time::timeout(Duration::from_secs(1800), execution)
        .await
        .map_err(|_| uncertain("CLI 응답 시간이 초과되었습니다. 작업 폴더를 확인하세요."))?
        .map_err(uncertain)?;
    if !status.success() {
        let diagnostic = String::from_utf8_lossy(&err);
        let message = diagnostic
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("세션 및 CLI 로그인 상태를 확인하세요.");
        return Err(uncertain(format!(
            "{agent} {status}: {}",
            message.chars().take(450).collect::<String>()
        )));
    }
    decode(agent, id, &out)
}

fn decode(agent: &str, id: &str, out: &[u8]) -> Result<Completion, Error> {
    let mut session = None;
    let mut text = None;
    let mut done = false;
    let events: Vec<Value> = if agent == "claude" {
        vec![serde_json::from_slice(out).map_err(uncertain)?]
    } else {
        out.split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .filter_map(|l| serde_json::from_slice(l).ok())
            .collect()
    };
    for e in &events {
        match (agent, e["type"].as_str()) {
            ("claude", Some("result")) => {
                session = e["session_id"].as_str();
                done = e["subtype"] == "success" && e["is_error"] != true;
                text = e["result"].as_str().map(str::to_owned);
            }
            ("codex", Some("thread.started")) => session = e["thread_id"].as_str(),
            ("codex", Some("item.completed")) if e["item"]["type"] == "agent_message" => {
                text = e["item"]["text"].as_str().map(str::to_owned)
            }
            ("codex", Some("turn.completed")) => done = true,
            ("codex", Some("turn.failed")) => done = false,
            ("pi", Some("session")) => session = e["id"].as_str(),
            ("pi", Some("message_end")) if e["message"]["role"] == "assistant" => {
                let m = &e["message"];
                done = m["stopReason"] == "stop";
                text = m["content"].as_array().map(|items| {
                    items
                        .iter()
                        .filter(|b| b["type"] == "text")
                        .filter_map(|b| b["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                });
            }
            _ => {}
        }
    }
    if session != Some(id) || !done {
        return Err(uncertain(
            "원래 세션의 완료 응답을 확인할 수 없습니다. 작업 폴더를 확인하세요.",
        ));
    }
    let text = text.as_deref().unwrap_or("").trim();
    let payload = text
        .strip_prefix("```json")
        .and_then(|s| s.strip_suffix("```"))
        .unwrap_or(text)
        .trim();
    let completion: Completion = serde_json::from_str(payload).map_err(|_| {
        uncertain("에이전트의 최종 응답 형식을 읽을 수 없습니다. 대화와 작업 폴더를 확인하세요.")
    })?;
    if completion.reply.trim().is_empty() {
        return Err(uncertain("에이전트의 최종 응답이 비어 있습니다."));
    }
    Ok(completion)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_receipts_require_same_session_and_completed_turn() {
        let id = Uuid::new_v4().to_string();
        let response=json!({"reply":"반영했습니다","blocks":[{"type":"code","file":"example","code":"done"}]}).to_string();
        let samples = [
            (
                "claude",
                vec![
                    json!({"type":"result","subtype":"success","session_id":id,"result":response}),
                ],
            ),
            (
                "codex",
                vec![
                    json!({"type":"thread.started","thread_id":id}),
                    json!({"type":"item.completed","item":{"type":"agent_message","text":response}}),
                    json!({"type":"turn.completed"}),
                ],
            ),
            (
                "pi",
                vec![
                    json!({"type":"session","id":id}),
                    json!({"type":"message_end","message":{"role":"assistant","stopReason":"stop","content":[{"type":"text","text":response}]}}),
                ],
            ),
        ];
        for (provider, events) in samples {
            let data = events
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n");
            let result = decode(provider, &id, data.as_bytes()).unwrap();
            assert_eq!(result.blocks.len(), 1);
            assert!(decode(provider, "different", data.as_bytes()).is_err());
            assert!(decode(provider, &id, b"{}").is_err());
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn actual_process_receives_stdin_in_selected_directory_and_resumes_by_id() {
        use std::os::unix::fs::PermissionsExt;
        let base = env::temp_dir().join(format!("sidecar-cli-{}", Uuid::new_v4()));
        std::fs::create_dir(&base).unwrap();
        let fake = base.join("codex");
        let id = Uuid::new_v4().to_string();
        std::fs::write(&fake,format!("#!/bin/sh\npwd > where\nprintf '%s\\n' \"$@\" > args\ncat > input\ncat <<'END'\n{}\n{}\n{}\nEND\n",
            json!({"type":"thread.started","thread_id":id}),json!({"type":"item.completed","item":{"type":"agent_message","text":json!({"reply":"done","blocks":[]}).to_string()}}),json!({"type":"turn.completed"}))).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
        let job = Job {
            id: Uuid::new_v4().to_string(),
            session: "review".into(),
            goal: "goal".into(),
            text: "literal $HOME\nsecond line".into(),
            file: Some("a.rs".into()),
            origin: Origin {
                agent: "codex".into(),
                cwd: base.display().to_string(),
                agent_session_id: id.clone(),
            },
        };
        assert_eq!(run(&job, Some(&fake)).await.unwrap().reply, "done");
        assert_eq!(
            std::fs::canonicalize(std::fs::read_to_string(base.join("where")).unwrap().trim())
                .unwrap(),
            base.canonicalize().unwrap()
        );
        assert!(
            std::fs::read_to_string(base.join("args"))
                .unwrap()
                .ends_with(&format!("resume\n{id}\n-\n"))
        );
        assert!(
            std::fs::read_to_string(base.join("input"))
                .unwrap()
                .ends_with(&job.text)
        );
        std::fs::remove_dir_all(base).unwrap();
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    // Opt-in only: creates a throwaway conversation and consumes two provider turns.
    async fn live(agent: &str) {
        use crate::{
            adapters::file_repo::FileRepo, application::DocumentNotifier, domain::Document,
        };
        struct Quiet;
        impl DocumentNotifier for Quiet {
            fn changed(&self, _: &[Document]) {}
        }
        let dir = env::temp_dir().join(format!("sidecar-live-{}", Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let marker = Uuid::new_v4().simple().to_string();
        let prompt = format!(
            "Remember this marker for our next turn: {marker}. Reply only OK. Do not use tools or change files."
        );
        let mut cmd = Command::new(agent);
        cmd.current_dir(&dir)
            .kill_on_drop(true)
            .stdin(Stdio::null());
        match agent {
            "claude" => {
                cmd.args(["--print", "--output-format", "json", &prompt]);
            }
            "codex" => {
                cmd.args(["exec", "--skip-git-repo-check", "--json", &prompt]);
            }
            _ => {
                cmd.args(["--print", "--mode", "json", &prompt]);
            }
        }
        let init = time::timeout(Duration::from_secs(120), cmd.output())
            .await
            .unwrap()
            .unwrap();
        assert!(
            init.status.success(),
            "initial {agent} process exited with {}",
            init.status
        );
        let session = init
            .stdout
            .split(|b| *b == b'\n')
            .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
            .find_map(|e| {
                let field = match e["type"].as_str()? {
                    "thread.started" => "thread_id",
                    "result" => "session_id",
                    "session" => "id",
                    _ => return None,
                };
                e[field].as_str().map(str::to_owned)
            })
            .expect("new provider session");
        let origin = Origin {
            agent: agent.into(),
            agent_session_id: session.clone(),
            cwd: dir.display().to_string(),
        };
        let service = Arc::new(ReviewService::new(
            Box::new(FileRepo::open(dir.join("review.json")).unwrap()),
            Box::new(Quiet),
        ));
        service
            .push(
                "smoke".into(),
                "Recall a marker from the existing conversation".into(),
                vec![],
                origin.clone(),
            )
            .unwrap();
        let a = Address {
            session: "smoke".into(),
            agent: agent.into(),
            agent_session_id: session,
        };
        service.submit(&a,&origin.cwd,&Uuid::new_v4().to_string(),"Recall the marker from the previous turn. Set the top-level JSON blocks array to one object with type code, file marker.txt and code equal to the marker. Put the same marker in reply. This is a review excerpt. Do not create any files or call tools.".into(),None,Delivery::Cli).unwrap();
        let worker = tokio::spawn(watch(service.clone()));
        let mut changed = service.changes.subscribe();
        time::timeout(Duration::from_secs(150), async {
            loop {
                let docs = service.documents();
                let f = &docs[0].feedback[0];
                if !f.phase.active() {
                    assert_eq!(f.phase, Phase::Applied, "{agent}: {}", f.reply);
                    assert!(
                        f.reply.contains(&marker)
                            || serde_json::to_string(&docs[0].blocks)
                                .unwrap()
                                .contains(&marker)
                    );
                    assert!(!docs[0].blocks.is_empty());
                    break;
                }
                changed.changed().await.unwrap();
            }
        })
        .await
        .unwrap();
        worker.abort();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    #[ignore = "uses a real CLI account"]
    async fn live_claude() {
        live("claude").await;
    }
    #[tokio::test]
    #[ignore = "uses a real CLI account"]
    async fn live_codex() {
        live("codex").await;
    }
    #[tokio::test]
    #[ignore = "uses a real CLI account"]
    async fn live_pi() {
        live("pi").await;
    }
}
