use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComponentEntry {
    pub name: String,
    pub version: String,
    pub arch: String,
    pub sha256: String,
    pub url: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComponentManifest {
    pub schema_version: u32,
    pub published_utc: String,
    pub components: Vec<ComponentEntry>,
}

impl ComponentManifest {
    pub fn find(&self, name: &str, arch: &str) -> Option<&ComponentEntry> {
        self.components
            .iter()
            .find(|c| c.name == name && c.arch == arch)
    }
}
