//! Signed SHA-256 export callback webhook payload signer for render-farm and pipeline integration.

use crate::qc::DeliveryQcReport;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportWebhookPayload {
    pub event: String,
    pub job_id: String,
    pub status: String,
    pub output_path: String,
    pub qc_passed: bool,
    pub frames_inspected: usize,
    pub audio_lufs: f32,
    pub signature_sha256: String,
}

/// Construct a deterministic tamper-evident webhook notification payload signed with `secret_key`.
pub fn build_signed_export_webhook(
    job_id: &str,
    status: &str,
    output_path: &str,
    qc: &DeliveryQcReport,
    secret_key: &str,
) -> ExportWebhookPayload {
    let canonical = format!(
        "cutline.export|{}|{}|{}|{}|{}",
        job_id, status, output_path, qc.qc_passed, qc.frames_inspected
    );
    let mut hasher = Sha256::new();
    hasher.update(secret_key.as_bytes());
    hasher.update(b":");
    hasher.update(canonical.as_bytes());
    let sig = hex::encode(hasher.finalize());

    ExportWebhookPayload {
        event: "cutline.export.completed".into(),
        job_id: job_id.into(),
        status: status.into(),
        output_path: output_path.into(),
        qc_passed: qc.qc_passed,
        frames_inspected: qc.frames_inspected,
        audio_lufs: qc.audio_lufs,
        signature_sha256: sig,
    }
}

/// Verify an incoming webhook payload against a shared secret key.
pub fn verify_webhook_signature(payload: &ExportWebhookPayload, secret_key: &str) -> bool {
    let canonical = format!(
        "cutline.export|{}|{}|{}|{}|{}",
        payload.job_id,
        payload.status,
        payload.output_path,
        payload.qc_passed,
        payload.frames_inspected
    );
    let mut hasher = Sha256::new();
    hasher.update(secret_key.as_bytes());
    hasher.update(b":");
    hasher.update(canonical.as_bytes());
    let expected = hex::encode(hasher.finalize());
    expected == payload.signature_sha256
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_webhook_verifies_valid_secret_and_rejects_tamper() {
        let qc = DeliveryQcReport {
            frames_inspected: 120,
            black_frame_indices: vec![],
            duplicate_freeze_frames: vec![],
            audio_clipped_samples: 0,
            audio_lufs: -14.1,
            qc_passed: true,
            warnings: vec![],
        };
        let mut hook = build_signed_export_webhook("j9", "completed", "master.mp4", &qc, "studio-secret");
        assert!(verify_webhook_signature(&hook, "studio-secret"));
        assert!(!verify_webhook_signature(&hook, "wrong-secret"));
        hook.frames_inspected = 999;
        assert!(!verify_webhook_signature(&hook, "studio-secret"));
    }
}
