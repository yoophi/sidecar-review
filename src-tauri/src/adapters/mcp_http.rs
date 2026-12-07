//! Inbound adapter: MCP (JSON-RPC over HTTP POST) for coding agents.
// shortcut: hand-rolled MCP (tools only, no SSE, no sessions); switch to the rmcp crate when resources/prompts/streaming are needed

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::application::ReviewService;
use crate::domain::{Address, Block, Delivery, Origin, Phase};
use crate::feedback::Completion;

#[derive(Deserialize)]
struct PushArgs {
    work_title: Option<String>,
    session: String,
    goal: String,
    blocks: Vec<Block>,
    #[serde(default)]
    expected_origin: Option<Origin>,
    #[serde(flatten)]
    origin: Origin,
}

fn tool() -> Value {
    json!({
        "name": "push_review",
        "description": "Show the human reviewer what this coding session is doing, live in the Sidecar Review desktop app. \
    Each session is one document; call this after every meaningful unit of work with the same `session` and the new blocks are appended in order. \
    Send `agent`, `cwd` and `agent_session_id` with every call so the reviewer can tell where the review comes from. \
    Send only the core: the few lines that carry the logic, trimmed of imports, boilerplate, formatting and unrelated context. \
    No prose explanations — `goal` and `title` are one short line each, written in the user's language. \
    Give every `diff` and `code` block a `mermaid` diagram that best explains that code (its flow, sequence, state or structure); leave it out only when the code is obvious without one. \
    Answer one review question per chart. Label branches with real conditions, messages with actual calls and state transitions with their triggers. Use :::reviewFocus on one or two focal flowchart nodes. Put a shared cross-file flow in one standalone mermaid block. \
    Block types: `diff` (file, before, after, mermaid), `code` (file, code, mermaid), `mermaid` (source), `html` (html: a self-contained chart or diagram, rendered in a sandboxed iframe).",
        "inputSchema": {
            "type": "object",
            "required": ["session", "goal", "blocks"],
            "properties": {
                "session": { "type": "string", "description": "Stable id of this coding session, e.g. the branch or task name." },
                "work_title": {"type":"string","description":"Short title for this atomic change. Send all files for one logical change together, and use a separate push for the next change."},
                "goal": { "type": "string", "description": "One line stating the purpose of the work: what it should achieve for the user, not a list of the changes made. Shown as the heading of the review." },
                "agent": { "type": "string", "description": "Name of the coding agent sending this, e.g. claude, opencode, codex." },
                "cwd": { "type": "string", "description": "Absolute path of the agent's working directory." },
                "agent_session_id": { "type": "string", "description": "The agent's own id for this conversation, when it knows one." },
                "expected_origin": {"type":"object","description":"Optional binding guard for a pasted review context. Supply the exact agent, cwd and agent_session_id from get_review."},
                "blocks": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["type"],
                        "properties": {
                            "type": { "enum": ["diff", "code", "mermaid", "html"] },
                            "title": { "type": "string", "description": "One line: the function or behavior this block is about." },
                            "file": { "type": "string", "description": "diff, code: path of the file (picks syntax highlighting)." },
                            "before": { "type": "string", "description": "diff: core code before the change. Omit for new code." },
                            "after": { "type": "string", "description": "diff: core code after the change. Omit for deleted code." },
                            "code": { "type": "string", "description": "code: the snippet." },
                            "mermaid": { "type": "string", "description": "diff, code: Mermaid source of the diagram that best explains this code, shown above it. Omit only when the code is obvious without one." },
                            "source": { "type": "string", "description": "mermaid: diagram source." },
                            "html": { "type": "string", "description": "html: full HTML document or fragment." }
                        }
                    }
                }
            }
        }
    })
}

fn feedback_tools() -> Vec<Value> {
    let push = tool();
    let mut tools = vec![push.clone()];
    for (name, description, extra, required) in [
        (
            "get_review",
            "Read the current review with this exact session and coding-agent conversation.",
            json!({}),
            vec![],
        ),
        (
            "poll_feedback",
            "Long-poll for reviewer feedback. Use the returned version as after; queued offers survive reconnect. Only claim_feedback authorizes execution.",
            json!({"after":{"type":"integer","minimum":0},"wait_ms":{"type":"integer","minimum":0,"maximum":30000}}),
            vec![],
        ),
        (
            "claim_feedback",
            "Claim a queued request exactly once before acting. Pick a fresh UUID as claim_id and keep it for completion. An error means do not execute.",
            json!({"request_id":{"type":"string"},"claim_id":{"type":"string","format":"uuid"}}),
            vec!["request_id", "claim_id"],
        ),
        (
            "finish_feedback",
            "After applying feedback, atomically append the changed blocks and report the reply. A successful retry with the same claim does not append twice.",
            json!({"work_title":{"type":"string","description":"Short title for the resulting work unit."},"request_id":{"type":"string"},"claim_id":{"type":"string","format":"uuid"},"status":{"enum":["applied","failed","uncertain"]},"reply":{"type":"string"},"blocks":push["inputSchema"]["properties"]["blocks"]}),
            vec!["request_id", "claim_id", "status", "reply"],
        ),
    ] {
        let mut props = json!({"session":{"type":"string"},"agent":{"type":"string"},"agent_session_id":{"type":"string"}});
        props
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let mut keys = vec!["session", "agent", "agent_session_id"];
        keys.extend(required);
        tools.push(json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":props,"required":keys}}));
    }
    tools
}

#[derive(Deserialize)]
struct PollArgs {
    after: Option<u64>,
    #[serde(default)]
    wait_ms: u64,
}
#[derive(Deserialize)]
struct Receipt {
    request_id: String,
    claim_id: String,
}
#[derive(Deserialize)]
struct FinishArgs {
    status: Phase,
    #[serde(flatten)]
    completion: Completion,
    #[serde(flatten)]
    receipt: Receipt,
}

fn parse<T: serde::de::DeserializeOwned>(args: &Value) -> Result<T, String> {
    serde_json::from_value(args.clone()).map_err(|e| e.to_string())
}

async fn call(service: &ReviewService, params: &Value) -> Result<String, String> {
    let args = &params["arguments"];
    let name = params["name"].as_str().unwrap_or("");
    if name == "push_review" {
        let args: PushArgs = parse(args)?;
        let session = args.session;
        let count = service.push_guarded(
            &session,
            args.goal,
            args.blocks,
            args.origin,
            args.expected_origin.as_ref(),
            args.work_title.as_deref(),
        )?;
        return Ok(format!("ok: session '{session}' now shows {count} blocks"));
    }
    let address: Address = parse(args)?;
    let answer = match name {
        "get_review" => service.read(|docs| {
            let d = docs
                .iter()
                .find(|d| d.session == address.session && address.matches(&d.origin))
                .ok_or("대상 리뷰와 세션을 확인하세요.")?;
            Ok::<_, String>(
                json!({"session":d.session,"goal":d.goal,"origin":d.origin,"blocks":d.blocks,"work_units":d.work_units}),
            )
        })?,
        "poll_feedback" => {
            let a: PollArgs = parse(args)?;
            json!(service.poll(&address, a.after, a.wait_ms).await?)
        }
        "claim_feedback" => {
            let a: Receipt = parse(args)?;
            json!(service.claim(&address, &a.request_id, &a.claim_id, Delivery::Agent)?)
        }
        "finish_feedback" => {
            let a: FinishArgs = parse(args)?;
            service.finish(
                &address,
                &a.receipt.request_id,
                &a.receipt.claim_id,
                a.status,
                a.completion,
            )?;
            json!({"ok":true})
        }
        _ => return Err(format!("unknown tool: {name}")),
    };
    Ok(answer.to_string())
}

/// One JSON-RPC message in, one out. `None` for notifications.
async fn rpc(service: &ReviewService, skill_path: &Path, req: &Value) -> Option<Value> {
    let id = req.get("id")?;
    let result = match req["method"].as_str().unwrap_or("") {
        "initialize" => json!({
            "protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "sidecar", "version": env!("CARGO_PKG_VERSION") },
            "instructions": format!("For local review setup and feedback, read {}. Once your existing review binding is confirmed or your first push_review succeeds, start its bundled feedback watcher for this agent session.", skill_path.display())
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": feedback_tools() }),
        "tools/call" => {
            let (text, is_error) = match call(service, &req["params"]).await {
                Ok(t) => (t, false),
                Err(t) => (t, true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
        }
        m => {
            return Some(
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("method not found: {m}") } }),
            );
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

async fn mcp(
    State((service, skill_path)): State<(Arc<ReviewService>, PathBuf)>,
    headers: HeaderMap,
    Json(req): Json<Value>,
) -> Response {
    // browsers always send Origin on cross-site POSTs and agents never do: keeps web pages from writing here
    if headers.contains_key("origin") {
        return StatusCode::FORBIDDEN.into_response();
    }
    match rpc(&service, &skill_path, &req).await {
        Some(res) => Json(res).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

pub fn router(service: Arc<ReviewService>, skill_path: PathBuf) -> Router {
    Router::new()
        .route("/mcp", post(mcp))
        .with_state((service, skill_path))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::adapters::file_repo;
    use crate::application::DocumentNotifier;
    use crate::domain::Document;

    static NOTIFIED: AtomicUsize = AtomicUsize::new(0);
    struct Count;
    impl DocumentNotifier for Count {
        fn changed(&self, _: &[Document]) {
            NOTIFIED.fetch_add(1, Ordering::SeqCst);
        }
    }

    const SKILL_PATH: &str = "/test bundle/skills/sidecar-review/SKILL.md";

    async fn rpc(service: &ReviewService, req: &Value) -> Option<Value> {
        super::rpc(service, Path::new(SKILL_PATH), req).await
    }

    async fn push(service: &ReviewService, args: Value) -> Value {
        let req = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "push_review", "arguments": args } });
        rpc(service, &req).await.unwrap()["result"].clone()
    }

    #[tokio::test]
    async fn mcp_flow() {
        let service = ReviewService::new(Box::new(file_repo::temp("mcp")), Box::new(Count));
        let init = rpc(&service, &json!({ "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } })).await.unwrap();
        assert!(
            init["result"]["instructions"]
                .as_str()
                .unwrap()
                .contains(SKILL_PATH)
        );
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(
            rpc(&service, &json!({ "method": "notifications/initialized" }))
                .await
                .is_none()
        );
        assert_eq!(
            rpc(&service, &json!({ "id": 1, "method": "tools/list" }))
                .await
                .unwrap()["result"]["tools"][0]["name"],
            "push_review"
        );
        assert_eq!(
            rpc(&service, &json!({ "id": 2, "method": "nope" }))
                .await
                .unwrap()["error"]["code"],
            -32601
        );

        let blocks = json!([
            { "type": "diff", "title": "t", "file": "a.rs", "after": "fn a() {}", "mermaid": "graph LR; a-->b" },
            { "type": "code", "file": "a.rs", "code": "fn a() {}" },
            { "type": "mermaid", "source": "graph LR; a-->b" },
            { "type": "html", "html": "<b>hi</b>" }
        ]);
        assert_eq!(push(&service, json!({ "session": "s1", "goal": "g1", "blocks": blocks, "agent": "claude", "cwd": "/repo" })).await["isError"], false);
        push(
            &service,
            json!({ "session": "s2", "goal": "g", "blocks": [] }),
        )
        .await;
        push(
            &service,
            json!({ "session": "s1", "goal": "g2", "blocks": blocks }),
        )
        .await;
        // rejected input changes nothing and notifies nobody
        assert_eq!(
            push(
                &service,
                json!({ "session": "s1", "goal": "g", "blocks": [{ "type": "video" }] })
            )
            .await["isError"],
            true
        );
        assert_eq!(NOTIFIED.load(Ordering::SeqCst), 3);

        let docs = service.documents();
        assert_eq!(docs.len(), 2);
        let last = docs.last().unwrap();
        assert_eq!(
            (last.session.as_str(), last.goal.as_str(), last.blocks.len()),
            ("s1", "g2", 8)
        );
        // the second s1 push named no agent: the first one's answer stays
        assert_eq!(
            (
                last.origin.agent.as_str(),
                last.origin.cwd.as_str(),
                last.origin.agent_session_id.as_str()
            ),
            ("claude", "/repo", "")
        );
        assert!(last.created_at > 0 && last.updated_at >= last.created_at);
        // the diagram stays with its code block; blocks sent without one get an empty string
        let saved = serde_json::to_value(&last.blocks).unwrap();
        assert_eq!(
            (&saved[0]["mermaid"], &saved[1]["mermaid"]),
            (&json!("graph LR; a-->b"), &json!(""))
        );
    }

    #[tokio::test]
    async fn feedback_roundtrip_over_rpc() {
        struct Quiet;
        impl DocumentNotifier for Quiet {
            fn changed(&self, _: &[Document]) {}
        }
        let service =
            ReviewService::new(Box::new(file_repo::temp("feedback-rpc")), Box::new(Quiet));
        let address = Address {
            session: "target".into(),
            agent: "pi".into(),
            agent_session_id: "conversation".into(),
        };
        let scope = json!(address);
        let mut initial = scope.clone();
        initial["goal"] = json!("example");
        initial["work_title"] = json!("introduce both files");
        initial["blocks"] =
            json!([{"type":"code","file":"a","code":"a"},{"type":"code","file":"b","code":"b"}]);
        assert_eq!(push(&service, initial).await["isError"], false);
        let id = uuid::Uuid::new_v4().to_string();
        service
            .submit(&address, "", &id, "hello".into(), None, Delivery::Agent)
            .unwrap();
        let invoke = |name: &str, args: Value| json!({"id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
        let offered = rpc(&service, &invoke("poll_feedback", scope.clone()))
            .await
            .unwrap();
        let value: Value =
            serde_json::from_str(offered["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(value["request_id"], id);
        let mut claim = scope;
        claim["request_id"] = json!(id);
        claim["claim_id"] = json!(uuid::Uuid::new_v4().to_string());
        assert_eq!(
            rpc(&service, &invoke("claim_feedback", claim.clone()))
                .await
                .unwrap()["result"]["isError"],
            false
        );
        claim["work_title"] = json!("follow-up");
        claim["status"] = json!("applied");
        claim["reply"] = json!("done");
        claim["blocks"] = json!([{"type":"code","file":"a","code":"42"}]);
        for _ in 0..2 {
            assert_eq!(
                rpc(&service, &invoke("finish_feedback", claim.clone()))
                    .await
                    .unwrap()["result"]["isError"],
                false
            );
        }
        let read = rpc(&service, &invoke("get_review", json!(address)))
            .await
            .unwrap();
        let review: Value =
            serde_json::from_str(read["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(review["blocks"].as_array().unwrap().len(), 3);
        assert_eq!(
            review["work_units"],
            json!([{"start":0,"title":"introduce both files"},{"start":2,"title":"follow-up"}])
        );
    }
}
