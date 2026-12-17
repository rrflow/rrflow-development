//! Attaching one more project to a process that is already serving.
//!
//! Anyone, a person or an AI, may **propose** that a project be attached: the
//! proposal is a file in that project's own `.rrflow` directory and changes
//! nothing. A proposal is acted on only when the operator **approves** it, and
//! the approval names the proposal's SHA-256, so what was approved is exactly
//! what the proposal said. The approval is the request the serving process
//! reads: a second file in the project's own folder, and a pointer in the
//! folder of a project that process already serves, so that it knows where to
//! look. The serving process opens the project, serves it under the approved
//! name and publishes its serving record, or writes why it refused.
//!
//! Authority is the filesystem's, as it is for a stop request: approving
//! takes write access to the `.rrflow` directory of both projects. Files
//! cannot tell a person from a program running as that person, so the
//! separation of proposing from approving is what a caller builds on: an
//! interface gives an AI the first step and keeps the second for a person.

use super::*;

pub(super) const PROPOSAL_PATH: &str = ".rrflow/attach-proposal.json";
pub(super) const PROPOSAL_PENDING: &str = ".rrflow/.attach-proposal.pending";
pub(super) const REQUEST_PATH: &str = ".rrflow/attach-request.json";
pub(super) const REQUEST_PENDING: &str = ".rrflow/.attach-request.pending";
pub(super) const REFUSAL_PATH: &str = ".rrflow/attach-refusal.json";
pub(super) const REFUSAL_PENDING: &str = ".rrflow/.attach-refusal.pending";
pub(super) const POINTER_PATH: &str = ".rrflow/attach-pointer.json";
pub(super) const POINTER_PENDING: &str = ".rrflow/.attach-pointer.pending";
const ATTACHMENT_FORMAT: u16 = 1;
const MAX_PROPOSER_BYTES: usize = 128;
const MAX_REASON_BYTES: usize = 1024;

/// What was proposed: serve this project, under this name, in the process
/// that serves the target project. It holds no credential.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttachProposal {
    pub format_version: u16,
    /// The project to attach.
    pub instance_id: CanonicalId,
    /// A project the serving process already serves, and where it is.
    pub target_instance_id: CanonicalId,
    pub target_project_root: String,
    /// The `namespace::project` to serve the project under.
    pub served_as: String,
    /// Who proposed it, in the proposer's own words: a person's name, or the
    /// AI session that asked. It is shown to the operator and proves nothing.
    pub proposed_by: String,
    pub proposed_at_unix_ms: u64,
}

/// A proposal as it is stored, with the digest an approval must name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProposedAttachment {
    pub proposal: AttachProposal,
    pub proposal_sha256: String,
}

/// The approval: the proposal the operator approved, addressed to the one
/// serving process it was approved for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AttachRequest {
    format_version: u16,
    instance_id: CanonicalId,
    proposal_sha256: String,
    url: String,
    process_id: u32,
}

/// Where the serving process is to look, left in a folder it already serves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AttachPointer {
    format_version: u16,
    url: String,
    process_id: u32,
    project_root: String,
}

/// Why the serving process did not attach the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AttachRefusal {
    format_version: u16,
    url: String,
    process_id: u32,
    proposal_sha256: String,
    reason: String,
}

/// What the projects record now about an approved attachment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServingAttachState {
    /// The serving process has not answered yet.
    Pending,
    /// The project is served by that process: this is its serving record.
    Attached(ServingRecord),
    /// The serving process refused, or stopped before it answered.
    Refused(String),
}

/// An approved attachment this process published and is waiting on.
#[derive(Debug)]
pub struct ServingAttachRequest {
    project: EngramFilesystem,
    instance_id: CanonicalId,
    target: ServingRecord,
    target_project: EngramFilesystem,
    proposal_sha256: String,
}

/// An approved attachment a serving process found addressed to it.
#[derive(Debug)]
pub struct ServingAttachCandidate {
    served: EngramFilesystem,
    record: ServingRecord,
    project_root: PathBuf,
}

fn attachment_error(reason: impl std::fmt::Display) -> ServiceError {
    ServiceError::Contract(format!("the attachment {reason}"))
}

fn to_bytes(value: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(|error| ServiceError::Contract(error.to_string()))
}

fn read_json<T: serde::de::DeserializeOwned>(
    project: &EngramFilesystem,
    relative: &str,
) -> Result<Option<(T, Vec<u8>)>> {
    let Some(bytes) = read_if_present(&safe_join(project, relative)?, Managed::Attachment)? else {
        return Ok(None);
    };
    let value = serde_json::from_slice(&bytes)
        .map_err(|error| attachment_error(format!("file at {relative} is malformed: {error}")))?;
    Ok(Some((value, bytes)))
}

fn write_json(
    project: &EngramFilesystem,
    relative: &str,
    pending: &str,
    value: &impl Serialize,
) -> Result<Vec<u8>> {
    let bytes = to_bytes(value)?;
    let temporary = safe_join(project, pending)?;
    remove_stale(&temporary, Managed::Attachment)?;
    replace_file(&safe_join(project, relative)?, &temporary, &bytes)?;
    Ok(bytes)
}

fn remove(project: &EngramFilesystem, relative: &str) -> Result<bool> {
    remove_if_present(&safe_join(project, relative)?)
}

/// The folder as one absolute path, so the other process finds the same one.
fn canonical(folder: &Path) -> Result<String> {
    std::fs::canonicalize(folder)
        .map(|path| path.display().to_string())
        .map_err(|error| ServiceError::Storage(format!("{}: {error}", folder.display())))
}

fn served_name(text: &str) -> Result<StoreAddress> {
    text.split_once("::")
        .and_then(|(namespace, project)| StoreAddress::new(namespace, project).ok())
        .ok_or_else(|| attachment_error("names its project with an invalid served name"))
}

fn stored(project: &EngramFilesystem) -> Result<Option<ProposedAttachment>> {
    Ok(
        read_json::<AttachProposal>(project, PROPOSAL_PATH)?.map(|(proposal, bytes)| {
            ProposedAttachment {
                proposal,
                proposal_sha256: rrflow_core::digest::sha256_hex(&bytes),
            }
        }),
    )
}

impl AttachProposal {
    fn validate(&self, instance_id: &CanonicalId) -> Result<()> {
        if self.format_version != ATTACHMENT_FORMAT {
            return Err(attachment_error(
                "proposal has an unsupported format version",
            ));
        }
        if &self.instance_id != instance_id {
            return Err(attachment_error("proposal names another project"));
        }
        if self.instance_id == self.target_instance_id {
            return Err(attachment_error(
                "proposal asks a project to attach to itself",
            ));
        }
        if self.proposed_by.trim().is_empty() || self.proposed_by.len() > MAX_PROPOSER_BYTES {
            return Err(attachment_error(format!(
                "proposal must say who proposed it, in at most {MAX_PROPOSER_BYTES} bytes"
            )));
        }
        served_name(&self.served_as).map(|_| ())
    }
}

impl RrdEngine {
    /// Proposes that the process serving `served` also serve `project` under
    /// `served_as`. Nothing is attached: the proposal waits for an approval.
    /// A proposal already waiting is replaced, and an approval of the earlier
    /// one no longer matches.
    pub fn propose_serving_attach(
        project: &Path,
        served: &Path,
        served_as: &StoreAddress,
        proposed_by: &str,
        now_unix_ms: u64,
    ) -> Result<ProposedAttachment> {
        let target_project_root = canonical(served)?;
        let (project, locator, _) = read_locator(project)?;
        let (_, served_locator, _) = read_locator(served)?;
        let proposal = AttachProposal {
            format_version: ATTACHMENT_FORMAT,
            instance_id: locator.identity.instance_id.clone(),
            target_instance_id: served_locator.identity.instance_id,
            target_project_root,
            served_as: served_as.to_string(),
            proposed_by: proposed_by.to_owned(),
            proposed_at_unix_ms: now_unix_ms,
        };
        proposal.validate(&locator.identity.instance_id)?;
        // An approval or a refusal left from an earlier proposal says nothing
        // about this one.
        remove(&project, REQUEST_PATH)?;
        remove(&project, REFUSAL_PATH)?;
        let bytes = write_json(&project, PROPOSAL_PATH, PROPOSAL_PENDING, &proposal)?;
        Ok(ProposedAttachment {
            proposal,
            proposal_sha256: rrflow_core::digest::sha256_hex(&bytes),
        })
    }

    /// The proposal waiting in this project's folder, if there is one.
    pub fn read_attach_proposal(project: &Path) -> Result<Option<ProposedAttachment>> {
        let (project, locator, _) = read_locator(project)?;
        let Some(proposed) = stored(&project)? else {
            return Ok(None);
        };
        proposed.proposal.validate(&locator.identity.instance_id)?;
        Ok(Some(proposed))
    }

    /// Removes the waiting proposal when it is the one named. False means no
    /// proposal with that digest was waiting.
    pub fn reject_attach_proposal(project: &Path, expect_sha256: &str) -> Result<bool> {
        let (project, _, _) = read_locator(project)?;
        match stored(&project)? {
            Some(proposed) if proposed.proposal_sha256 == expect_sha256 => {
                remove(&project, REQUEST_PATH)?;
                remove(&project, PROPOSAL_PATH)
            }
            _ => Ok(false),
        }
    }

    /// Approves the waiting proposal named by `expect_sha256` and asks the
    /// serving process to act on it. `None` means the target project is not
    /// being served, so there is no process to ask.
    ///
    /// Approval is refused when no proposal is waiting, when the waiting one
    /// is not the one named, and when the target is served by a process that
    /// gave it no name: such a process answers requests that name no project,
    /// and a second project would end that.
    pub fn approve_serving_attach(
        project: &Path,
        expect_sha256: &str,
    ) -> Result<Option<ServingAttachRequest>> {
        let project_root = canonical(project)?;
        let (project, locator, _) = read_locator(project)?;
        let proposed = stored(&project)?
            .ok_or_else(|| attachment_error("has no proposal waiting in this project"))?;
        proposed.proposal.validate(&locator.identity.instance_id)?;
        if proposed.proposal_sha256 != expect_sha256 {
            return Err(attachment_error(format!(
                "proposal waiting is {}, not the one approved",
                proposed.proposal_sha256
            )));
        }
        let (target_project, target_locator, _) =
            read_locator(Path::new(&proposed.proposal.target_project_root))?;
        if target_locator.identity.instance_id != proposed.proposal.target_instance_id {
            return Err(attachment_error(
                "proposal's target folder now holds another project",
            ));
        }
        let Some(target) = read_record(&target_project, &target_locator.identity.instance_id)?
        else {
            return Ok(None);
        };
        if target.served_as.is_none() {
            return Err(attachment_error(
                "target is served without a name; a process attaches projects only when it serves each under a name",
            ));
        }
        remove(&project, REFUSAL_PATH)?;
        write_json(
            &project,
            REQUEST_PATH,
            REQUEST_PENDING,
            &AttachRequest {
                format_version: ATTACHMENT_FORMAT,
                instance_id: locator.identity.instance_id.clone(),
                proposal_sha256: proposed.proposal_sha256.clone(),
                url: target.url.clone(),
                process_id: target.process_id,
            },
        )?;
        // Written last: the serving process follows the pointer, and must
        // find the approval already in place.
        write_json(
            &target_project,
            POINTER_PATH,
            POINTER_PENDING,
            &AttachPointer {
                format_version: ATTACHMENT_FORMAT,
                url: target.url.clone(),
                process_id: target.process_id,
                project_root,
            },
        )?;
        Ok(Some(ServingAttachRequest {
            project,
            instance_id: locator.identity.instance_id,
            target,
            target_project,
            proposal_sha256: proposed.proposal_sha256,
        }))
    }
}

impl ServingAttachRequest {
    /// The record of the process that was asked.
    pub fn record(&self) -> &ServingRecord {
        &self.target
    }

    /// Reads what the projects record now. The project's own serving record
    /// decides: once the asked process has published it, the project is
    /// attached.
    pub fn observe(&self) -> Result<ServingAttachState> {
        if let Some(record) = read_record(&self.project, &self.instance_id)? {
            if record.url == self.target.url && record.process_id == self.target.process_id {
                return Ok(ServingAttachState::Attached(record));
            }
            return Ok(ServingAttachState::Refused(format!(
                "this project is already served at {}",
                record.url
            )));
        }
        if let Some((refusal, _)) = read_json::<AttachRefusal>(&self.project, REFUSAL_PATH)? {
            if refusal.url == self.target.url
                && refusal.process_id == self.target.process_id
                && refusal.proposal_sha256 == self.proposal_sha256
            {
                let _ = remove(&self.project, REFUSAL_PATH);
                return Ok(ServingAttachState::Refused(refusal.reason));
            }
        }
        let target_now = read_record(&self.target_project, &self.target.instance_id)?;
        if target_now.as_ref() != Some(&self.target) {
            let _ = remove(&self.project, REQUEST_PATH);
            let _ = remove(&self.target_project, POINTER_PATH);
            return Ok(ServingAttachState::Refused(
                "the serving process stopped before it attached the project".into(),
            ));
        }
        Ok(ServingAttachState::Pending)
    }

    /// Looks every `poll_interval` until the asked process has answered, for
    /// at most `limit`. `Pending` means the limit ended first. A look that
    /// fails while the serving process is writing is repeated at the next
    /// interval; only a failure still there when the limit ends is returned.
    pub fn wait(&self, limit: Duration, poll_interval: Duration) -> Result<ServingAttachState> {
        let started = Instant::now();
        loop {
            let look = self.observe();
            if matches!(
                look,
                Ok(ServingAttachState::Attached(_) | ServingAttachState::Refused(_))
            ) {
                return look;
            }
            let waited = started.elapsed();
            if waited >= limit {
                return look;
            }
            std::thread::sleep(poll_interval.min(limit - waited));
        }
    }
}

impl ServingRegistration {
    /// The approved attachment a pointer in this record's project folder
    /// addresses to this process, if there is one. A pointer for another
    /// process, or a file that is not a pointer, is not this process's to act
    /// on.
    pub fn attach_requested(&self) -> Result<Option<ServingAttachCandidate>> {
        let served = self.project()?;
        let pointer = match read_json::<AttachPointer>(&served, POINTER_PATH) {
            Ok(Some((pointer, _))) => pointer,
            Ok(None) | Err(ServiceError::Contract(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        if pointer.format_version != ATTACHMENT_FORMAT
            || pointer.url != self.record().url
            || pointer.process_id != self.record().process_id
        {
            return Ok(None);
        }
        Ok(Some(ServingAttachCandidate {
            served,
            record: self.record().clone(),
            project_root: PathBuf::from(pointer.project_root),
        }))
    }
}

impl ServingAttachCandidate {
    /// The folder of the project to attach.
    pub fn project_root(&self) -> &Path {
        &self.project_root
    }

    /// Reads the approval in the project's own folder and returns the name to
    /// serve it under. The approval must be addressed to this process and
    /// name the proposal that is waiting there, and that proposal must name a
    /// project this process serves as its target.
    pub fn approved(&self) -> Result<StoreAddress> {
        let (project, locator, _) = read_locator(&self.project_root)?;
        let proposed = stored(&project)?
            .ok_or_else(|| attachment_error("has no proposal in the project's folder"))?;
        proposed.proposal.validate(&locator.identity.instance_id)?;
        let (request, _) = read_json::<AttachRequest>(&project, REQUEST_PATH)?
            .ok_or_else(|| attachment_error("has no approval in the project's folder"))?;
        if request.format_version != ATTACHMENT_FORMAT
            || request.instance_id != locator.identity.instance_id
            || request.url != self.record.url
            || request.process_id != self.record.process_id
        {
            return Err(attachment_error("approval is addressed to another process"));
        }
        if request.proposal_sha256 != proposed.proposal_sha256 {
            return Err(attachment_error(
                "approval names a proposal that is not the one waiting",
            ));
        }
        if proposed.proposal.target_instance_id != self.record.instance_id {
            return Err(attachment_error(
                "proposal names another project as its target",
            ));
        }
        served_name(&proposed.proposal.served_as)
    }

    /// Ends the request once the project is served: the proposal, its
    /// approval and the pointer have done their work.
    pub fn accept(&self) -> Result<()> {
        if let Ok((project, _, _)) = read_locator(&self.project_root) {
            remove(&project, REQUEST_PATH)?;
            remove(&project, PROPOSAL_PATH)?;
        }
        remove(&self.served, POINTER_PATH).map(|_| ())
    }

    /// Ends the request without attaching, saying why in the project's own
    /// folder when that folder can be written. The proposal stays, so the
    /// operator can see what was refused.
    pub fn refuse(&self, reason: &str) -> Result<()> {
        if let Ok((project, _, _)) = read_locator(&self.project_root) {
            if let Ok(Some(proposed)) = stored(&project) {
                let mut reason = reason.to_owned();
                if reason.len() > MAX_REASON_BYTES {
                    let mut end = MAX_REASON_BYTES;
                    while !reason.is_char_boundary(end) {
                        end -= 1;
                    }
                    reason.truncate(end);
                }
                let _ = write_json(
                    &project,
                    REFUSAL_PATH,
                    REFUSAL_PENDING,
                    &AttachRefusal {
                        format_version: ATTACHMENT_FORMAT,
                        url: self.record.url.clone(),
                        process_id: self.record.process_id,
                        proposal_sha256: proposed.proposal_sha256,
                        reason,
                    },
                );
            }
            let _ = remove(&project, REQUEST_PATH);
        }
        remove(&self.served, POINTER_PATH).map(|_| ())
    }
}
