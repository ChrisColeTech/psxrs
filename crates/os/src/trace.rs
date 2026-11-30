use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    Lift,
    Native,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TraceResult {
    Return(String),
    Error(String),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ImportTrace {
    pub sequence: u64,
    pub backend: Backend,
    pub thread: u64,
    pub module: String,
    pub nid: String,
    pub name: Option<String>,
    pub caller: u64,
    pub args: String,
    pub result: TraceResult,
}

impl ImportTrace {
    pub fn semantic_eq(&self, other: &Self) -> bool {
        self.sequence == other.sequence
            && self.thread == other.thread
            && self.module == other.module
            && self.nid == other.nid
            && self.name == other.name
            && self.caller == other.caller
            && self.args == other.args
            && self.result == other.result
    }

    pub fn parity_eq(&self, other: &Self) -> bool {
        self.sequence == other.sequence
            && self.module == other.module
            && self.nid == other.nid
            && self.name == other.name
            && self.result == other.result
    }
}
