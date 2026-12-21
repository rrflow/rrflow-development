//! rrflowDB: the coordinator over the stores.
//!
//! What needs more than one store to be right belongs here: a record and the
//! immutable objects it names made visible by one commit, a logical archive of
//! a project, and its backups. The stores themselves are rrflowKV's.

mod archive;
mod backup;
mod coordinator;
mod fold;

pub use archive::{
    control_family_covers, control_family_of, export_logical_archive,
    export_logical_archive_with_progress, inspect_control_archive, inspect_logical_archive,
    read_control_archive, restore_logical_archive_to_new_root,
    restore_logical_archive_to_new_root_with, restore_logical_archive_to_new_root_with_options,
    restore_logical_archive_to_new_root_with_progress, validate_control_families,
    ControlArchiveInventory, LogicalArchiveCheckpoint, LogicalArchiveInventory,
    LogicalArchiveOperation, LogicalArchiveProgress, LogicalRestoreReport, CONTROL_ARCHIVE_VERSION,
    LOGICAL_ARCHIVE_VERSION,
};
pub use backup::{
    control_restore_progress, create_application_backup, create_logical_backup,
    load_backup_catalogue, prune_backup_catalogue, restore_catalogued_backup,
    restore_catalogued_backup_with_options, verify_backup_catalogue,
    verify_restored_backup_objects, verify_restored_backup_objects_with_options, BackupCatalogue,
    BackupCoverage, BackupEntry, BackupPruneOutcome, BackupPrunePlan, BackupPruneReceipt,
    CatalogueManifestInventory, ControlRestoreProgress, ObjectPayloadManifestInventory,
    BACKUP_CATALOGUE_VERSION, CONTROL_RESTORE_PROGRESS_FORMAT, MAX_BACKUP_PRUNE_RECEIPTS,
};
pub use coordinator::{DataRuntime, DataRuntimeAccess, DataRuntimeRef, DataRuntimeStep};
pub use fold::{
    check_fold, fold, fold_progress, fork_of, record_fork, FoldProgress, FoldRefusal, FoldReport,
    ForkRecord, FOLD_FORMAT_VERSION, FORK_KEY,
};
