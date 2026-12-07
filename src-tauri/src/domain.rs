use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Block {
    Diff {
        #[serde(default)]
        title: String,
        file: String,
        #[serde(default)]
        before: String,
        #[serde(default)]
        after: String,
        /// Diagram that explains this code, shown above it. Empty when the code is obvious on its own.
        #[serde(default)]
        mermaid: String,
    },
    Code {
        #[serde(default)]
        title: String,
        file: String,
        code: String,
        /// Diagram that explains this code, shown above it. Empty when the code is obvious on its own.
        #[serde(default)]
        mermaid: String,
    },
    Mermaid {
        #[serde(default)]
        title: String,
        source: String,
    },
    Html {
        #[serde(default)]
        title: String,
        html: String,
    },
}

impl Block {
    fn title(&self) -> &str {
        match self {
            Self::Code { title, .. }
            | Self::Diff { title, .. }
            | Self::Mermaid { title, .. }
            | Self::Html { title, .. } => title,
        }
    }
}

/// Blocks stay append-only. A unit ends at the next start, or at blocks.len().
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkUnit {
    pub title: String,
    pub start: usize,
}

/// Where a review comes from, as told by the agent. An empty field means it did not say.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub agent_session_id: String,
}

/// Everything one coding-agent session has shown the reviewer, in order.
#[derive(Clone, Serialize, Deserialize)]
pub struct Document {
    pub session: String,
    pub goal: String,
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub work_units: Vec<WorkUnit>,
    /// Unix ms. 0 in documents saved before these fields existed.
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub origin: Origin,
    #[serde(default)]
    pub feedback: Vec<Feedback>,
    #[serde(default)]
    pub feedback_version: u64,
}

impl Document {
    pub fn new(session: String, now: u64) -> Self {
        Self {
            session,
            goal: String::new(),
            blocks: vec![],
            work_units: vec![],
            created_at: now,
            updated_at: now,
            origin: Origin::default(),
            feedback: vec![],
            feedback_version: 0,
        }
    }

    pub fn append_work(&mut self, title: Option<&str>, blocks: Vec<Block>) {
        if blocks.is_empty() {
            return;
        }
        let label = title
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                blocks
                    .iter()
                    .map(|b| b.title().trim())
                    .find(|s| !s.is_empty())
            })
            .unwrap_or(&self.goal);
        self.work_units.push(WorkUnit {
            start: self.blocks.len(),
            title: label.to_owned(),
        });
        self.blocks.extend(blocks);
    }
}

impl Origin {
    /// Missing provenance on a later push keeps the current binding. A new agent
    /// or working directory cannot inherit the previous conversation's ID.
    pub fn merged(&self, told: Self) -> Self {
        let moved = (!told.agent.is_empty() && told.agent != self.agent && !self.agent.is_empty())
            || (!told.cwd.is_empty() && told.cwd != self.cwd && !self.cwd.is_empty());
        Self {
            agent: if told.agent.is_empty() {
                self.agent.clone()
            } else {
                told.agent
            },
            cwd: if told.cwd.is_empty() {
                self.cwd.clone()
            } else {
                told.cwd
            },
            agent_session_id: if told.agent_session_id.is_empty() && !moved {
                self.agent_session_id.clone()
            } else {
                told.agent_session_id
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    Agent,
    Cli,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Queued,
    Running,
    Applied,
    Failed,
    Uncertain,
    Cancelled,
}

impl Phase {
    pub fn active(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Feedback {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub file: Option<String>,
    pub origin: Origin,
    pub delivery: Delivery,
    pub phase: Phase,
    pub created_at: u64,
    pub reply: String,
    pub claim_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Address {
    pub session: String,
    pub agent: String,
    pub agent_session_id: String,
}

impl Address {
    pub fn matches(&self, origin: &Origin) -> bool {
        !self.agent.trim().is_empty()
            && !self.agent_session_id.trim().is_empty()
            && self.agent == origin.agent
            && self.agent_session_id == origin.agent_session_id
    }
}
