use crate::{
    application::{ReviewService, now},
    domain::*,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use uuid::Uuid;

impl Document {
    pub fn check_binding(&self, next: &Origin) -> Result<(), String> {
        if &self.origin != next && self.feedback.iter().any(|f| f.phase.active()) {
            return Err("진행 중인 피드백을 마친 후 연결을 변경하세요.".into());
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Offer {
    pub version: u64,
    pub request_id: Option<String>,
}

#[derive(Serialize)]
pub struct Job {
    pub id: String,
    pub text: String,
    pub file: Option<String>,
    pub origin: Origin,
    pub session: String,
    pub goal: String,
}

#[derive(Clone, Deserialize)]
pub struct Completion {
    pub work_title: Option<String>,
    pub reply: String,
    #[serde(default)]
    pub blocks: Vec<Block>,
}

pub fn validate_cli(origin: &Origin) -> Result<&'static str, String> {
    let provider = match origin.agent.trim().to_ascii_lowercase().as_str() {
        "claude" | "claude code" => "claude",
        "codex" => "codex",
        "pi" => "pi",
        _ => return Err("CLI 재개는 Claude, Codex, pi를 지원합니다.".into()),
    };
    if Uuid::parse_str(&origin.agent_session_id).is_err() {
        return Err("CLI가 발급한 전체 세션 UUID를 입력하세요.".into());
    }
    let cwd = std::path::Path::new(&origin.cwd);
    if !cwd.is_absolute() || !cwd.is_dir() {
        return Err("CLI가 사용할 기존 작업 폴더의 절대 경로를 입력하세요.".into());
    }
    Ok(provider)
}

impl ReviewService {
    pub fn bind(&self, session: &str, expected: &Origin, origin: Origin) -> Result<(), String> {
        self.update(session, false, false, |doc, _| {
            if &doc.origin != expected {
                return Err("연결 정보가 변경되었습니다. 현재 값으로 다시 시도하세요.".into());
            }
            doc.check_binding(&origin)?;
            let changed = doc.origin != origin;
            doc.origin = origin;
            Ok(((), changed))
        })
    }

    pub fn submit(
        &self,
        address: &Address,
        expected_cwd: &str,
        id: &str,
        text: String,
        file: Option<String>,
        delivery: Delivery,
    ) -> Result<(), String> {
        Uuid::parse_str(id).map_err(|_| "요청 ID가 올바르지 않습니다.")?;
        if text.trim().is_empty() {
            return Err("피드백을 입력하세요.".into());
        }
        self.update(&address.session, false, false, |doc, _| {
            if !address.matches(&doc.origin) || expected_cwd != doc.origin.cwd {
                return Err("에이전트와 세션 연결을 확인하세요.".into());
            }
            if let Some(prior) = doc.feedback.iter().find(|f| f.id == id) {
                return if prior.text == text
                    && prior.file == file
                    && prior.origin == doc.origin
                    && prior.delivery == delivery
                {
                    Ok(((), false))
                } else {
                    Err("다른 피드백에 사용된 요청 ID입니다.".into())
                };
            }
            if doc.feedback.iter().any(|f| f.phase.active()) {
                return Err("이 리뷰에서 이전 피드백을 처리하고 있습니다.".into());
            }
            if delivery == Delivery::Cli {
                validate_cli(&doc.origin)?;
            }
            doc.feedback.push(Feedback {
                id: id.into(),
                text,
                file,
                origin: doc.origin.clone(),
                delivery,
                phase: Phase::Queued,
                created_at: now(),
                reply: String::new(),
                claim_id: None,
            });
            doc.feedback_version += 1;
            Ok(((), true))
        })
    }

    /// Subscribe before reading to cover a submission between lookup and suspension.
    pub async fn poll(
        &self,
        address: &Address,
        after: Option<u64>,
        wait_ms: u64,
    ) -> Result<Offer, String> {
        let mut changes = self.changes.subscribe();
        let deadline = Instant::now() + Duration::from_millis(wait_ms.min(30_000));
        loop {
            let offer = self.read(|docs| {
                let doc = docs
                    .iter()
                    .find(|doc| doc.session == address.session && address.matches(&doc.origin))
                    .ok_or("리뷰와 에이전트 세션이 일치하지 않습니다.")?;
                let busy = docs.iter().any(|d| {
                    d.feedback
                        .iter()
                        .any(|f| f.phase == Phase::Running && address.matches(&f.origin))
                });
                let request_id = doc
                    .feedback
                    .iter()
                    .find(|f| {
                        !busy
                            && f.delivery == Delivery::Agent
                            && f.phase == Phase::Queued
                            && address.matches(&f.origin)
                    })
                    .map(|f| f.id.clone());
                Ok::<_, String>(Offer {
                    version: doc.feedback_version,
                    request_id,
                })
            })?;
            if offer.request_id.is_some()
                || after != Some(offer.version)
                || Instant::now() >= deadline
            {
                return Ok(offer);
            }
            let _ = timeout_at(deadline, changes.changed()).await;
        }
    }

    pub fn claim(
        &self,
        address: &Address,
        id: &str,
        token: &str,
        delivery: Delivery,
    ) -> Result<Job, String> {
        Uuid::parse_str(token).map_err(|_| "claim_id에는 새로운 UUID가 필요합니다.")?;
        self.update(&address.session, false, false, |doc, docs| {
            if !address.matches(&doc.origin) {
                return Err("대상 세션이 변경되었습니다.".into());
            }
            let f = doc
                .feedback
                .iter_mut()
                .find(|f| f.id == id && f.delivery == delivery && address.matches(&f.origin))
                .ok_or("이 세션의 피드백을 찾을 수 없습니다.")?;
            if f.phase != Phase::Queued {
                return Err("이미 수신했거나 종료된 피드백입니다.".into());
            }
            if docs.iter().any(|d| {
                d.feedback
                    .iter()
                    .any(|other| other.phase == Phase::Running && address.matches(&other.origin))
            }) {
                return Err("같은 에이전트 대화에서 다른 요청을 처리하고 있습니다.".into());
            }
            f.phase = Phase::Running;
            f.claim_id = Some(token.into());
            doc.feedback_version += 1;
            Ok((
                Job {
                    id: f.id.clone(),
                    text: f.text.clone(),
                    file: f.file.clone(),
                    origin: f.origin.clone(),
                    session: doc.session.clone(),
                    goal: doc.goal.clone(),
                },
                true,
            ))
        })
    }

    pub fn finish(
        &self,
        address: &Address,
        id: &str,
        token: &str,
        phase: Phase,
        completion: Completion,
    ) -> Result<(), String> {
        if !matches!(phase, Phase::Applied | Phase::Failed | Phase::Uncertain)
            || completion.reply.trim().is_empty()
            || (phase != Phase::Applied && !completion.blocks.is_empty())
        {
            return Err("완료 상태와 응답을 확인하세요.".into());
        }
        self.update(&address.session, false, false, |doc, _| {
            let f = doc
                .feedback
                .iter_mut()
                .find(|f| {
                    f.id == id && address.matches(&f.origin) && f.claim_id.as_deref() == Some(token)
                })
                .ok_or("수신 기록이 일치하지 않습니다.")?;
            if f.phase == phase {
                return Ok(((), false));
            }
            if f.phase != Phase::Running || !address.matches(&doc.origin) {
                return Err("이미 종료되었거나 연결이 변경된 요청입니다.".into());
            }
            f.phase = phase;
            f.reply = completion.reply;
            let title = completion
                .work_title
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    f.text
                        .lines()
                        .find(|line| !line.trim().is_empty())
                        .unwrap_or("피드백 반영")
                })
                .to_owned();
            doc.append_work(Some(&title), completion.blocks);
            doc.feedback_version += 1;
            Ok(((), true))
        })
    }

    pub fn edit_queued(
        &self,
        session: &str,
        id: &str,
        expected: &str,
        text: String,
    ) -> Result<(), String> {
        if text.trim().is_empty() {
            return Err("피드백을 입력하세요.".into());
        }
        self.update(session, false, false, |doc, _| {
            let feedback = doc
                .feedback
                .iter_mut()
                .find(|f| f.id == id)
                .ok_or("피드백을 찾을 수 없습니다.")?;
            if feedback.phase != Phase::Queued {
                return Err("이미 수신한 피드백입니다. 수정본을 새로 보내세요.".into());
            }
            if feedback.text == text {
                return Ok(((), false));
            }
            if feedback.text != expected {
                return Err("다른 곳에서 먼저 수정했습니다. 현재 원문을 확인하세요.".into());
            }
            feedback.text = text;
            doc.feedback_version += 1;
            Ok(((), true))
        })
    }

    pub fn cancel(&self, session: &str, id: &str) -> Result<(), String> {
        self.update(session, false, false, |doc, _| {
            let f = doc
                .feedback
                .iter_mut()
                .find(|f| f.id == id)
                .ok_or("피드백을 찾을 수 없습니다.")?;
            match (f.phase, f.delivery) {
                (Phase::Queued, _) => f.phase = Phase::Cancelled,
                (Phase::Running, Delivery::Agent) => {
                    f.phase = Phase::Uncertain;
                    f.reply =
                        "수신을 종료했습니다. 에이전트에서 실제 반영 여부를 확인하세요.".into();
                }
                _ => return Err("현재 상태에서는 수신을 종료할 수 없습니다.".into()),
            }
            doc.feedback_version += 1;
            Ok(((), true))
        })
    }

    pub fn recover_cli(&self) -> Result<(), String> {
        for doc in self.documents() {
            if doc
                .feedback
                .iter()
                .any(|f| f.phase == Phase::Running && f.delivery == Delivery::Cli)
            {
                self.update(&doc.session,false,false,|d,_| {
                    for f in &mut d.feedback {
                        if f.phase==Phase::Running && f.delivery==Delivery::Cli {
                            f.phase=Phase::Uncertain;
                            f.reply="앱이 종료되어 실행 결과를 확인할 수 없습니다. 작업 폴더를 확인하세요.".into();
                        }
                    }
                    d.feedback_version+=1;
                    Ok(((),true))
                })?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{adapters::file_repo::FileRepo, application::DocumentNotifier};
    struct Quiet;
    impl DocumentNotifier for Quiet {
        fn changed(&self, _: &[Document]) {}
    }
    fn address() -> Address {
        Address {
            session: "review".into(),
            agent: "codex".into(),
            agent_session_id: Uuid::new_v4().to_string(),
        }
    }
    fn origin(a: &Address) -> Origin {
        Origin {
            agent: a.agent.clone(),
            agent_session_id: a.agent_session_id.clone(),
            cwd: std::env::temp_dir().to_string_lossy().into(),
        }
    }
    fn open(path: &std::path::Path) -> ReviewService {
        ReviewService::new(
            Box::new(FileRepo::open(path.into()).unwrap()),
            Box::new(Quiet),
        )
    }
    fn applied() -> Completion {
        Completion {
            work_title: None,
            reply: "반영했습니다.".into(),
            blocks: vec![Block::Code {
                title: "검증".into(),
                file: "a.rs".into(),
                code: "42".into(),
                mermaid: String::new(),
            }],
        }
    }

    #[test]
    fn edits_persist_on_the_same_request_until_a_consumer_claims_it() {
        let path = std::env::temp_dir().join(format!("sidecar-{}.json", Uuid::new_v4()));
        let service = open(&path);
        let a = address();
        let origin = origin(&a);
        let id = Uuid::new_v4().to_string();
        service
            .push(a.session.clone(), "first".into(), vec![], origin.clone())
            .unwrap();
        service
            .submit(
                &a,
                &origin.cwd,
                &id,
                "before".into(),
                Some("src/a".into()),
                Delivery::Agent,
            )
            .unwrap();
        assert!(
            service
                .edit_queued(&a.session, &id, "before", "  ".into())
                .is_err()
        );
        service
            .edit_queued(&a.session, &id, "before", "after\nline two".into())
            .unwrap();
        service
            .edit_queued(&a.session, &id, "before", "after\nline two".into())
            .unwrap();
        assert!(
            service
                .edit_queued(&a.session, &id, "before", "stale".into())
                .is_err()
        );
        drop(service);
        let service = open(&path);
        let token = Uuid::new_v4().to_string();
        let job = service.claim(&a, &id, &token, Delivery::Agent).unwrap();
        assert_eq!(job.text, "after\nline two");
        assert_eq!(job.file.as_deref(), Some("src/a"));
        assert!(
            service
                .edit_queued(&a.session, &id, &job.text, "late".into())
                .is_err()
        );
        service
            .finish(&a, &id, &token, Phase::Applied, applied())
            .unwrap();
        let new_id = Uuid::new_v4().to_string();
        service
            .submit(
                &a,
                &origin.cwd,
                &new_id,
                "follow-up".into(),
                job.file,
                Delivery::Agent,
            )
            .unwrap();
        let d = &service.documents()[0];
        assert_eq!(d.feedback.len(), 2);
        assert_eq!(
            (d.feedback[0].id.as_str(), d.feedback[0].text.as_str()),
            (id.as_str(), "after\nline two")
        );
        assert_eq!(d.work_units[0].title, "after");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn new_units_partition_only_new_blocks_after_loading_a_legacy_review() {
        let path = std::env::temp_dir().join(format!("sidecar-{}.json", Uuid::new_v4()));
        std::fs::write(&path,r#"[{"session":"review","goal":"goal","blocks":[{"type":"code","file":"old.rs","code":"old"}]}]"#).unwrap();
        let service = open(&path);
        let mut blocks = applied().blocks;
        blocks.push(Block::Diff {
            title: "second file".into(),
            file: "b.rs".into(),
            before: String::new(),
            after: "b".into(),
            mermaid: String::new(),
        });
        service
            .push_guarded(
                "review",
                "goal".into(),
                blocks,
                Origin::default(),
                None,
                Some("shared change"),
            )
            .unwrap();
        service
            .push_guarded(
                "review",
                "goal".into(),
                vec![],
                Origin::default(),
                None,
                Some("empty"),
            )
            .unwrap();
        service
            .push_guarded(
                "review",
                "goal".into(),
                applied().blocks,
                Origin::default(),
                None,
                None,
            )
            .unwrap();
        let d = &open(&path).documents()[0];
        assert_eq!(d.blocks.len(), 4);
        assert_eq!(
            d.work_units
                .iter()
                .map(|u| (u.start, u.title.as_str()))
                .collect::<Vec<_>>(),
            [(1, "shared change"), (3, "검증")]
        );
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn survives_disconnect_and_commits_receipt_and_blocks_once() {
        let path = std::env::temp_dir().join(format!("sidecar-{}.json", Uuid::new_v4()));
        std::fs::write(&path, r#"[{"session":"review","goal":"goal","blocks":[]}]"#).unwrap();
        let service = open(&path);
        let a = address();
        let origin = origin(&a);
        service
            .bind(&a.session, &Origin::default(), origin.clone())
            .unwrap();
        let id = Uuid::new_v4().to_string();
        let token = Uuid::new_v4().to_string();
        let submit = || {
            service.submit(
                &a,
                &origin.cwd,
                &id,
                "one\ntwo".into(),
                None,
                Delivery::Agent,
            )
        };
        submit().unwrap();
        submit().unwrap();
        assert!(
            service
                .bind(&a.session, &origin, Origin::default())
                .is_err()
        );
        drop(service);
        let service = open(&path);
        let wrong = Address {
            agent_session_id: "unrelated".into(),
            ..a.clone()
        };
        assert!(service.poll(&wrong, None, 0).await.is_err());
        for after in [None, Some(1)] {
            assert_eq!(
                service
                    .poll(&a, after, 0)
                    .await
                    .unwrap()
                    .request_id
                    .as_deref(),
                Some(id.as_str())
            );
        }
        assert!(service.claim(&a, &id, &token, Delivery::Cli).is_err());
        let job = service.claim(&a, &id, &token, Delivery::Agent).unwrap();
        assert_eq!(job.text, "one\ntwo");
        assert!(
            service
                .claim(&a, &id, &Uuid::new_v4().to_string(), Delivery::Agent)
                .is_err()
        );
        assert!(
            service
                .finish(&a, &id, "wrong", Phase::Applied, applied())
                .is_err()
        );
        drop(service);
        let service = open(&path);
        for _ in 0..2 {
            service
                .finish(&a, &id, &token, Phase::Applied, applied())
                .unwrap();
        }
        assert!(
            service
                .poll(&a, None, 0)
                .await
                .unwrap()
                .request_id
                .is_none()
        );
        let docs = open(&path).documents();
        let doc = &docs[0];
        assert_eq!(
            (doc.feedback.len(), doc.blocks.len(), doc.feedback[0].phase),
            (1, 1, Phase::Applied)
        );
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn wakes_waiter_and_fences_abandoned_claim() {
        let path = std::env::temp_dir().join(format!("sidecar-{}.json", Uuid::new_v4()));
        let service = open(&path);
        let a = address();
        let origin = origin(&a);
        let id = Uuid::new_v4().to_string();
        service
            .push(a.session.clone(), "goal".into(), vec![], origin.clone())
            .unwrap();
        let wait = service.poll(&a, Some(0), 5000);
        let send = async {
            tokio::task::yield_now().await;
            service
                .submit(&a, &origin.cwd, &id, "text".into(), None, Delivery::Agent)
                .unwrap();
        };
        let (offer, ()) = tokio::join!(wait, send);
        assert_eq!(offer.unwrap().request_id, Some(id.clone()));
        let token = Uuid::new_v4().to_string();
        service.claim(&a, &id, &token, Delivery::Agent).unwrap();
        service.cancel(&a.session, &id).unwrap();
        assert!(
            service
                .finish(&a, &id, &token, Phase::Applied, applied())
                .is_err()
        );
        assert_eq!(service.documents()[0].blocks.len(), 0);
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn competing_consumers_and_restart_fence_execution() {
        let path = std::env::temp_dir().join(format!("sidecar-{}.json", Uuid::new_v4()));
        let a = address();
        let origin = origin(&a);
        let service = open(&path);
        service
            .push(a.session.clone(), "goal".into(), vec![], origin.clone())
            .unwrap();
        let id = Uuid::new_v4().to_string();
        service
            .submit(&a, &origin.cwd, &id, "task".into(), None, Delivery::Cli)
            .unwrap();
        let service = open(&path);
        service.recover_cli().unwrap();
        assert_eq!(service.documents()[0].feedback[0].phase, Phase::Queued);
        assert!(
            service
                .poll(&a, None, 0)
                .await
                .unwrap()
                .request_id
                .is_none()
        );
        let outcomes = std::thread::scope(|scope| {
            (0..6)
                .map(|_| {
                    scope.spawn(|| {
                        let token = Uuid::new_v4().to_string();
                        service
                            .claim(&a, &id, &token, Delivery::Cli)
                            .ok()
                            .map(|_| token)
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(|handle| handle.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(outcomes.len(), 1);
        let service = open(&path);
        service.recover_cli().unwrap();
        assert_eq!(service.documents()[0].feedback[0].phase, Phase::Uncertain);
        assert!(
            service
                .finish(&a, &id, &outcomes[0], Phase::Applied, applied())
                .is_err()
        );
        assert!(
            service
                .claim(&a, &id, &Uuid::new_v4().to_string(), Delivery::Cli)
                .is_err()
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn copied_binding_and_failed_writes_do_not_change_reviews() {
        let dir = std::env::temp_dir().join(format!("sidecar-{}", Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("reviews.json");
        let service = open(&path);
        let a = address();
        let original = origin(&a);
        service
            .push(a.session.clone(), "first".into(), vec![], original.clone())
            .unwrap();
        let moved = Origin {
            agent: "pi".into(),
            ..Origin::default()
        };
        service
            .push(a.session.clone(), "next".into(), vec![], moved)
            .unwrap();
        let current = service.documents()[0].origin.clone();
        assert!(current.agent_session_id.is_empty());
        assert!(
            service
                .push_guarded(
                    &a.session,
                    "late".into(),
                    vec![],
                    Origin::default(),
                    Some(&original),
                    None,
                )
                .is_err()
        );
        assert!(
            service
                .push_guarded(
                    "other",
                    "wrong".into(),
                    vec![],
                    Origin::default(),
                    Some(&original),
                    None,
                )
                .is_err()
        );
        std::fs::create_dir(path.with_extension("tmp")).unwrap();
        assert!(service.bind(&a.session, &current, original).is_err());
        assert_eq!(service.documents()[0].origin, current);
        assert_eq!(open(&path).documents()[0].goal, "next");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
