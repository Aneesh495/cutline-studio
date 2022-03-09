//! Resumable export job coordinator, export presets, disk headroom checks,
//! cancellation/resume checkpoints, and repeat export verification.

pub mod asset_fingerprint;
pub mod batch;
pub mod checkpoint;
pub mod crash_recovery;
pub mod delivery_manifest;
pub mod disk_monitor;
pub mod exporter;
pub mod preflight;
pub mod presets;
pub mod qc;
pub mod render_farm_ledger;
pub mod render_queue;
pub mod transcode_batch;
pub mod watch_folder;
pub mod webhook_notify;

pub use asset_fingerprint::{
    verify_project_media_digests, AssetFingerprintAuditEntry, ProjectMediaIntegrityReport,
};
pub use batch::{run_batch_export, BatchExportSummary, PhotoBatchExportItem};
pub use checkpoint::{ExportJobCheckpoint, JobStatus};
pub use crash_recovery::{audit_export_staging_dir, RecoveryAuditReport};
pub use delivery_manifest::{write_delivery_manifest, DeliveryAssetRecord, DeliveryPackageManifest};
pub use disk_monitor::{
    check_disk_headroom, collect_project_bundle, CollectBundleSummary, DiskHeadroomReport,
};
pub use exporter::{
    run_or_resume_video_export, verify_repeat_export_determinism, ExportJobRequest,
    ExportJobResult,
};
pub use preflight::{run_export_preflight, PreflightCheckResult};
pub use presets::{ExportPreset, ExportPresetKind};
pub use qc::{run_delivery_qc, DeliveryQcReport};
pub use render_farm_ledger::{
    compute_shard_completion_ratio, partition_export_frame_shards, ExportFrameShard,
};
pub use render_queue::{QueuePriority, QueuedRenderJob, RenderQueueState};
pub use transcode_batch::{plan_delivery_ladder, BatchTranscodePlan, TranscodeLadderRung};
pub use watch_folder::{scan_watch_folder, WatchFolderCandidate};
pub use webhook_notify::{
    build_signed_export_webhook, verify_webhook_signature, ExportWebhookPayload,
};
