//! The deliberately small primary RRFlow product surface.
//!
//! Data, reasoning, recall, backup, and administration operations are exposed
//! through authenticated generated clients after `serve`; the primary binary
//! does not reopen a raw database or create a second lifecycle authority.

use clap::{Parser, Subcommand, ValueEnum};
mod configuration;
pub use configuration::ConfigurationAction;

pub struct Execution {
    pub text: String,
    pub success: bool,
}

impl From<String> for Execution {
    fn from(text: String) -> Self {
        Self {
            text,
            success: true,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "rrflow",
    about = "Install, run, discover, and verify one RRFlow reasoning and recall engine",
    long_about = "RRFlow is an independently installable reasoning and recall engine. Install a sealed plan, run its authenticated service, then use generated SDK operations for governed effects."
)]
pub struct Cli {
    /// Emit machine-readable JSON.
    #[arg(long, global = true)]
    pub json: bool,

    /// Directory of this user's instance registry, resolved against the
    /// working directory. Without it the absolute directory
    /// RRFLOW_INSTANCE_REGISTRY names is used, or else this user's state
    /// directory.
    #[arg(long, global = true, value_name = "DIR")]
    pub instance_registry: Option<std::path::PathBuf>,

    /// How long to wait for the instance registry's lock. Without it the
    /// milliseconds RRFLOW_INSTANCE_REGISTRY_LOCK_WAIT_MS names are used, or
    /// else 5000. A registry still locked after the wait is reported and
    /// never fails `install` or `serve`.
    #[arg(long, global = true, value_name = "MS")]
    pub instance_registry_lock_wait_ms: Option<u64>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Command {
    /// Author global user policies and preferences through an explicit local source.
    UserConfiguration {
        #[command(subcommand)]
        action: ConfigurationAction,
    },
    /// Print the immutable RRFlow product and protocol version.
    Version,
    /// Preview or apply one explicit, content-bound installation plan.
    Install {
        #[command(subcommand)]
        action: InstallAction,
    },
    /// Start the loopback HTTP service for SDK and UI clients: one installed
    /// project, or several that each have a name.
    Serve {
        /// An installed project: `PATH`, or `NAMESPACE::PROJECT=PATH` to serve
        /// it under a name. Give it once for each project; more than one must
        /// each have a name, and a request then names its project in the
        /// `x-rrd-project` header. Without it the current directory is served.
        #[arg(long, value_name = "[NAMESPACE::PROJECT=]PATH")]
        project: Vec<String>,
        #[arg(long, default_value = "127.0.0.1:9477")]
        bind: std::net::SocketAddr,
        /// JSON mapping of endpoint credential references to explicit environment names.
        #[arg(long)]
        endpoint_credentials: Option<std::path::PathBuf>,
        /// How often to look for a stop request from `rrflow stop`.
        #[arg(
            long,
            value_name = "MS",
            default_value_t = rrd_engine::DEFAULT_STOP_POLL_INTERVAL_MS,
            value_parser = clap::value_parser!(u64).range(1..)
        )]
        stop_poll_interval_ms: u64,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// Stop serving a project, and wait until it has stopped. Other projects the same process serves go on.
    Stop {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// End the process that serves the project, with every project it serves.
        #[arg(long)]
        every_project: bool,
        /// How long to wait for the serving process to withdraw its record.
        #[arg(long, value_name = "MS", default_value_t = rrd_engine::DEFAULT_STOP_WAIT_MS)]
        wait_ms: u64,
        /// How often to look at the project's serving record while waiting.
        #[arg(
            long,
            value_name = "MS",
            default_value_t = rrd_engine::DEFAULT_STOP_POLL_INTERVAL_MS,
            value_parser = clap::value_parser!(u64).range(1..)
        )]
        poll_interval_ms: u64,
    },
    /// Add a project to a process that is already serving: propose it, then
    /// approve the proposal by its digest.
    Attach {
        #[command(subcommand)]
        action: AttachAction,
    },
    /// Manage the namespaces that group this user's projects.
    Namespace {
        #[command(subcommand)]
        action: NamespaceAction,
    },
    /// List the projects this user installed or served, with what each project records now.
    Instances,
    /// Authenticate against a running engram and return UI discovery documents.
    Ready {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// Address to prove. Without it, the endpoint `rrflow serve` recorded
        /// for this project is proved.
        #[arg(long)]
        address: Option<std::net::SocketAddr>,
        /// The name the server serves this project under, when it serves
        /// several: the `NAMESPACE::PROJECT` given to `rrflow serve`.
        #[arg(long, value_name = "NAMESPACE::PROJECT")]
        served_as: Option<String>,
    },
    /// Report one event of an AI client's session to the engine serving this
    /// project. A host's hook runs this with the event on standard input; what
    /// is kept and what is handed back is decided by the operator's settings.
    HostEvent {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// The host product whose event format standard input carries.
        #[arg(long, default_value = "claude-code")]
        host: String,
        /// Address of the engine. Without it, the endpoint `rrflow serve`
        /// recorded for this project is used.
        #[arg(long)]
        address: Option<std::net::SocketAddr>,
        /// The name the server serves this project under, when it serves several.
        #[arg(long, value_name = "NAMESPACE::PROJECT")]
        served_as: Option<String>,
    },
    /// Verify an installed engram that is stopped.
    Verify {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long, value_enum, default_value_t = VerifyLevel::Quick)]
        level: VerifyLevel,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// Explicitly repair only a validated incomplete final WAL frame while stopped.
    Repair {
        #[command(subcommand)]
        action: RepairAction,
    },
    /// Delete a stopped project's data for good: read the plan, then apply it
    /// by its digest and the project's whole name.
    Delete {
        #[command(subcommand)]
        action: DeleteAction,
    },
    /// After RRFlow is updated, let a stopped project go on with this
    /// executable: read the plan, then apply it by its digest. Its data and
    /// everything it holds stay as they are.
    Upgrade {
        #[command(subcommand)]
        action: UpgradeAction,
    },
    /// Give one worker of a project a store of its own, serve it from a
    /// process of its own, and fold what it wrote into the project.
    Worker {
        #[command(subcommand)]
        action: WorkerAction,
    },
    /// Preview or apply the publication of a verified restore while the engram is stopped.
    Restore {
        #[command(subcommand)]
        action: RestoreAction,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum RepairAction {
    /// Inspect the installed engram and emit an exact plan without changing bytes.
    Plan {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// Truncate only the incomplete tail approved by this exact plan digest.
    Apply {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        plan: std::path::PathBuf,
        #[arg(long)]
        expect: String,
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum RestoreAction {
    /// Emit an exact, digest-bound publication plan for one staged restore and perform no writes.
    Plan {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// The restore id the `restore-create` operation staged.
        #[arg(long)]
        restore: String,
        /// The SHA-256 identity of the catalogued backup the restore was staged from.
        #[arg(long)]
        backup: String,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// Publish only the supplied plan after its SHA-256 is explicitly accepted.
    Apply {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        plan: std::path::PathBuf,
        #[arg(long)]
        expect: String,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum DeleteAction {
    /// Say exactly what would be deleted and what would stay. Changes nothing.
    Plan {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// Delete this project's backups too. Without it they stay.
        #[arg(long)]
        with_backups: bool,
    },
    /// Delete exactly what the plan names. It cannot be taken back.
    Apply {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        plan: std::path::PathBuf,
        /// The plan's `plan_sha256`.
        #[arg(long)]
        expect: String,
        /// The project's whole name, as the plan gives it.
        #[arg(long)]
        name: String,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum WorkerAction {
    /// Make a store for a worker: a copy of the stopped project's store as
    /// it is now.
    Create {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// Lowercase letters, digits and `-`.
        #[arg(long)]
        name: String,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// The project's workers, and how much of each is folded in.
    List {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
    },
    /// Serve a worker's store until interrupted. The project may be served
    /// at the same time, on another address.
    Serve {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long)]
        bind: std::net::SocketAddr,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// Stop the process that serves a worker, and wait until it has stopped.
    Stop {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long, default_value_t = rrd_engine::DEFAULT_STOP_WAIT_MS)]
        wait_ms: u64,
    },
    /// Remove a stopped worker's store. Refused while it holds what the
    /// project does not.
    Remove {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        name: String,
        /// Remove it with what it wrote and the project does not hold.
        #[arg(long)]
        discard: bool,
    },
    /// Fold what a stopped worker wrote into the stopped project: read the
    /// plan, then apply it by its digest.
    Fold {
        #[command(subcommand)]
        action: WorkerFoldAction,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum WorkerFoldAction {
    /// Say what would be folded, or which of the worker's commits cannot be.
    /// Changes nothing.
    Plan {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        name: String,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// Fold exactly what the plan names.
    Apply {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long)]
        plan: std::path::PathBuf,
        /// The plan's `plan_sha256`.
        #[arg(long)]
        expect: String,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum UpgradeAction {
    /// Say which executable the project accepts now and which it would
    /// accept. Changes nothing.
    Plan {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long, hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// Bind the project to this executable, exactly as the plan says.
    Apply {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long)]
        plan: std::path::PathBuf,
        /// The plan's `plan_sha256`.
        #[arg(long)]
        expect: String,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long, hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum NamespaceAction {
    /// List every namespace, empty ones included, with the projects in it.
    List,
    /// Create an empty namespace.
    Create { name: String },
    /// Drop a namespace that holds no project. No project file is touched.
    Drop { name: String },
    /// Keep an installed project in a namespace, under this name.
    Place {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long = "as", value_name = "NAMESPACE::PROJECT")]
        served_as: String,
    },
    /// Take a project out of its namespace. The project is not changed.
    Release {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum AttachAction {
    /// Propose that the process serving another project also serve this one.
    /// Nothing is attached: the proposal waits in this project's folder for
    /// an approval. Anyone may propose, a person or an AI.
    Propose {
        /// The installed project to attach.
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// A project the serving process already serves.
        #[arg(long, value_name = "SERVED_PROJECT")]
        to: std::path::PathBuf,
        /// The name to serve the project under.
        #[arg(long = "as", value_name = "NAMESPACE::PROJECT")]
        served_as: String,
        /// Who is proposing, in their own words. It is shown to the operator
        /// and proves nothing.
        #[arg(long = "by", value_name = "WHO")]
        proposed_by: String,
    },
    /// Show the proposal waiting in this project's folder.
    Status {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
    },
    /// Remove the waiting proposal without attaching.
    Reject {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// The digest of the proposal being rejected.
        #[arg(long, value_name = "SHA256")]
        expect: String,
    },
    /// Approve the waiting proposal and wait until the serving process has
    /// attached the project or said why not. The operator approves; an
    /// approval names the proposal's digest, so what is attached is exactly
    /// what was read.
    Approve {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        /// The digest of the proposal being approved.
        #[arg(long, value_name = "SHA256")]
        expect: String,
        /// How long to wait for the serving process to answer.
        #[arg(long, value_name = "MS", default_value_t = rrd_engine::DEFAULT_STOP_WAIT_MS)]
        wait_ms: u64,
        /// How often to look at what the projects record while waiting.
        #[arg(
            long,
            value_name = "MS",
            default_value_t = rrd_engine::DEFAULT_STOP_POLL_INTERVAL_MS,
            value_parser = clap::value_parser!(u64).range(1..)
        )]
        poll_interval_ms: u64,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum InstallAction {
    /// Generate a new identity input without writing project or engine state.
    Identity,
    /// Emit the machine-readable attunement proposal shape without writes.
    AttunementSchema,
    /// Report present tracked Git submodule candidates without changing the project.
    Discover {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long, default_value = "default")]
        profile: String,
    },
    /// Emit an exact, deterministic preview and perform no project writes.
    Plan {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long, value_enum, default_value_t = InstallMode::Existing)]
        mode: InstallMode,
        /// Identity from `install identity`; retain it across previews for this installation.
        #[arg(long)]
        identity: String,
        #[arg(long, default_value = "default")]
        profile: String,
        /// Operator-authored engram ceilings sealed into the installation plan.
        #[arg(long)]
        configuration: Option<std::path::PathBuf>,
        /// Bounded JSON proposal for recognized attunement effects.
        #[arg(long)]
        attunement_proposal: Option<std::path::PathBuf>,
        /// Explicitly include the instance-scoped ProjectSourceRead grant in a new engram.
        #[arg(long, default_value_t = false)]
        allow_project_source_read: bool,
        /// Seal a policy under which `serve` keeps the project attuned: every
        /// interval it looks for changed files and, when it finds some, parses
        /// and indexes them as the installed operator.
        #[arg(long, value_name = "MS")]
        follow_interval_ms: Option<u64>,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
    /// Apply only the supplied plan after its SHA-256 is explicitly accepted.
    Apply {
        #[arg(long, default_value = ".")]
        project: std::path::PathBuf,
        #[arg(long, value_enum, default_value_t = InstallMode::Existing)]
        mode: InstallMode,
        #[arg(long)]
        plan: std::path::PathBuf,
        #[arg(long)]
        expect: String,
        /// Debug-test surrogate for the distribution executable.
        #[arg(long = "test-distribution-executable", hide = true)]
        test_distribution_executable: Option<std::path::PathBuf>,
    },
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMode {
    Fresh,
    Existing,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyLevel {
    /// Bounded and read-only: the installation's own records and files.
    Quick,
    /// The same, and every table counted again from its whole history.
    Full,
}
