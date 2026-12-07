use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::domain::{Block, Document, Origin};
use tokio::sync::watch;

pub trait DocumentRepository: Send {
    fn documents(&self) -> &[Document];
    fn save(&mut self, doc: Document, promote: bool) -> std::io::Result<()>;
}
pub trait DocumentNotifier: Send + Sync {
    fn changed(&self, docs: &[Document]);
}

pub struct ReviewService {
    repo: Mutex<Box<dyn DocumentRepository>>,
    notifier: Box<dyn DocumentNotifier>,
    pub(crate) changes: watch::Sender<()>,
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

impl ReviewService {
    pub fn new(repo: Box<dyn DocumentRepository>, notifier: Box<dyn DocumentNotifier>) -> Self {
        Self {
            repo: Mutex::new(repo),
            notifier,
            changes: watch::channel(()).0,
        }
    }

    /// The check, update and disk commit share one lock. A failed save publishes nothing.
    pub(crate) fn update<T>(
        &self,
        session: &str,
        create: bool,
        promote: bool,
        change: impl FnOnce(&mut Document, &[Document]) -> Result<(T, bool), String>,
    ) -> Result<T, String> {
        let mut repo = self.repo.lock().unwrap();
        let mut doc = repo
            .documents()
            .iter()
            .find(|d| d.session == session)
            .cloned()
            .or_else(|| create.then(|| Document::new(session.into(), now())))
            .ok_or("리뷰 문서를 찾을 수 없습니다.")?;
        let (result, changed) = change(&mut doc, repo.documents())?;
        if changed {
            doc.updated_at = now();
            repo.save(doc, promote)
                .map_err(|e| format!("리뷰를 저장할 수 없습니다. {e}"))?;
            self.notifier.changed(repo.documents());
            self.changes.send_replace(());
        }
        Ok(result)
    }

    #[cfg(test)]
    pub fn push(
        &self,
        session: String,
        goal: String,
        blocks: Vec<Block>,
        origin: Origin,
    ) -> Result<usize, String> {
        self.push_guarded(&session, goal, blocks, origin, None, None)
    }

    pub fn push_guarded(
        &self,
        session: &str,
        goal: String,
        blocks: Vec<Block>,
        origin: Origin,
        expected: Option<&Origin>,
        work_title: Option<&str>,
    ) -> Result<usize, String> {
        self.update(session, expected.is_none(), true, |doc, _| {
            if expected.is_some_and(|known| known != &doc.origin) {
                return Err("복사한 리뷰의 연결이 변경되었습니다.".into());
            }
            let next = doc.origin.merged(origin);
            doc.check_binding(&next)?;
            doc.goal = goal;
            doc.origin = next;
            doc.append_work(work_title, blocks);
            Ok((doc.blocks.len(), true))
        })
    }

    pub fn documents(&self) -> Vec<Document> {
        self.repo.lock().unwrap().documents().to_vec()
    }
    pub(crate) fn read<T>(&self, f: impl FnOnce(&[Document]) -> T) -> T {
        f(self.repo.lock().unwrap().documents())
    }
}
