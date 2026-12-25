//! A server to run a profile against, and the locked reference as a container.

use crate::profile::{read_toml, Reference};
use crate::{Error, Result};
use serde::Deserialize;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// How a case gets a database of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provision {
    /// The harness creates and drops one database per case through the maintenance database.
    CreateDatabase,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub maintenance_database: String,
    pub provision: Provision,
    /// The container the reference runs in; absent for a server the harness does not start.
    #[serde(default)]
    pub container: Option<String>,
}

impl Target {
    pub fn load(path: &Path) -> Result<Self> {
        read_toml(path)
    }

    /// Starts the locked reference image and waits until it accepts a connection.
    pub fn start_reference(&self, reference: &Reference) -> Result<()> {
        let container = self.container()?;
        let mut command = Command::new("docker");
        command
            .args(["run", "--detach", "--rm", "--name", container])
            .args(["--publish", &format!("{}:{}:5432", self.host, self.port)]);
        for variable in &reference.environment {
            command.args(["--env", variable]);
        }
        command
            .arg(&reference.image)
            .args(&reference.server_arguments);
        docker(command)?;
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            // The image restarts its server once after initialising, so one
            // answer is not enough: it must hold over a second look.
            if self.answers() {
                std::thread::sleep(Duration::from_secs(2));
                if self.answers() {
                    return Ok(());
                }
            }
            if Instant::now() > deadline {
                return Err(Error::Reference(format!(
                    "{container} did not accept a connection on {}:{} within 90 seconds",
                    self.host, self.port
                )));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    pub fn stop_reference(&self) -> Result<()> {
        let mut command = Command::new("docker");
        command.args(["stop", self.container()?]);
        docker(command)
    }

    fn container(&self) -> Result<&str> {
        self.container
            .as_deref()
            .ok_or_else(|| Error::Reference(format!("target {} names no container", self.name)))
    }

    fn answers(&self) -> bool {
        crate::session::maintenance(self).is_ok()
    }
}

fn docker(mut command: Command) -> Result<()> {
    let output = command
        .output()
        .map_err(|error| Error::Reference(format!("docker did not start: {error}")))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::Reference(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ))
    }
}
