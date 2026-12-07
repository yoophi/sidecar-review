use std::path::PathBuf;
use std::{fs, io};

use crate::application::DocumentRepository;
use crate::domain::Document;

// shortcut: rewrites one JSON file per save and never prunes; move to SQLite when documents get large or need deleting
pub struct FileRepo {
    path: PathBuf,
    docs: Vec<Document>,
}

impl FileRepo {
    /// A missing file is an empty repo. An unreadable one is an error, so it is never overwritten.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let docs = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e),
        };
        Ok(Self { path, docs })
    }

    fn persist(&self, docs: &[Document]) -> io::Result<()> {
        // write-then-rename: a crash mid-write cannot truncate the saved documents
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec(docs)?)?;
        fs::rename(tmp, &self.path)
    }
}

impl DocumentRepository for FileRepo {
    fn documents(&self) -> &[Document] {
        &self.docs
    }

    fn save(&mut self, doc: Document, promote: bool) -> io::Result<()> {
        let mut next = self.docs.clone();
        if let Some(index) = next
            .iter()
            .position(|current| current.session == doc.session)
        {
            if promote {
                next.remove(index);
                next.push(doc);
            } else {
                next[index] = doc;
            }
        } else {
            next.push(doc);
        }
        self.persist(&next)?;
        self.docs = next;
        Ok(())
    }
}

#[cfg(test)]
pub fn temp(name: &str) -> FileRepo {
    let path =
        std::env::temp_dir().join(format!("sidecar-test-{}-{name}.json", std::process::id()));
    let _ = fs::remove_file(&path);
    FileRepo::open(path).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_reopen() {
        let mut repo = temp("reopen");
        repo.save(Document::new("s1".into(), 0), true).unwrap();
        repo.save(Document::new("s2".into(), 0), true).unwrap();
        let path = repo.path.clone();

        let reopened = FileRepo::open(path.clone()).unwrap();
        assert_eq!(reopened.documents().len(), 2);
        assert_eq!(reopened.documents()[0].session, "s1");

        fs::write(&path, "not json").unwrap();
        assert!(FileRepo::open(path).is_err());
    }
}
