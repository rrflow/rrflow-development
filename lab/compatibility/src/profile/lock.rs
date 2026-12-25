//! The reference server and clients a profile is measured against, by digest.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub family: String,
    pub version: String,
    /// The container image by digest, never by a tag that can move.
    pub image: String,
    pub platform: String,
    /// What the server in that image reports as its version.
    pub reports: String,
    pub source_url: String,
    pub source_sha256: String,
    /// Arguments the server is started with.
    pub server_arguments: Vec<String>,
    /// Environment the container is started with, as `NAME=value`.
    pub environment: Vec<String>,
}

/// One client the profile promises to serve.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub provenance: String,
    /// The artifact's digest once it is resolved; a client without one is
    /// selected, not locked, and cannot be run.
    #[serde(default)]
    pub artifact: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub reference: Reference,
    #[serde(rename = "client")]
    pub clients: Vec<Client>,
}

impl Lock {
    pub fn unlocked_clients(&self) -> Vec<&str> {
        self.clients
            .iter()
            .filter(|client| client.sha256.is_none())
            .map(|client| client.name.as_str())
            .collect()
    }

    pub(super) fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let digest = self
            .reference
            .image
            .split_once("@sha256:")
            .map(|(_, digest)| digest);
        if !digest.is_some_and(is_sha256) {
            problems.push("the reference image is not named by a sha256 digest".to_owned());
        }
        if !is_sha256(&self.reference.source_sha256) {
            problems.push("the reference source archive has no sha256".to_owned());
        }
        for client in &self.clients {
            if client
                .sha256
                .as_deref()
                .is_some_and(|digest| !is_sha256(digest))
            {
                problems.push(format!("client {} has a malformed sha256", client.name));
            }
            if client.sha256.is_some() != client.artifact.is_some() {
                problems.push(format!(
                    "client {} names an artifact or a digest, not both",
                    client.name
                ));
            }
        }
        problems
    }
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
