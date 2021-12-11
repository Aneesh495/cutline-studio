//! Multi-camera slate/timecode bank alignment and round-robin assembly builder.

use crate::multicam::{MulticamAngle, MulticamBank};
use cs_core::{MediaId, Rational64, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraSlateSpec {
    pub label: String,
    pub media_id: MediaId,
    pub slate_clap_offset_sec: f64,
}

/// Align raw multi-camera streams around Cam A (`index 0`) slate clap timestamp
/// and generate regular cadence cuts for fast rough-cut assembly.
pub fn build_synced_multicam_bank(
    name: impl Into<String>,
    slates: &[CameraSlateSpec],
    cut_interval_sec: i64,
    total_duration_sec: i64,
) -> Result<MulticamBank> {
    let base_clap = slates.first().map(|s| s.slate_clap_offset_sec).unwrap_or(0.0);
    let mut angles = Vec::with_capacity(slates.len());
    for (idx, s) in slates.iter().enumerate() {
        let rel_ms = ((s.slate_clap_offset_sec - base_clap) * 1000.0).round() as i64;
        angles.push(MulticamAngle {
            angle_index: idx,
            label: s.label.clone(),
            media_id: s.media_id,
            sync_offset: Rational64::new(rel_ms, 1000)?,
        });
    }
    let mut bank = MulticamBank::new(name, angles)?;
    let step = cut_interval_sec.max(1);
    let mut t = step;
    let mut angle_cursor = 1usize % slates.len().max(1);
    while t < total_duration_sec {
        bank.add_angle_switch(Rational64::from_int(t), angle_cursor)?;
        t += step;
        angle_cursor = (angle_cursor + 1) % slates.len().max(1);
    }
    Ok(bank)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multicam_sync_aligns_slates_and_places_angle_cuts() {
        let slates = vec![
            CameraSlateSpec { label: "Cam A".into(), media_id: MediaId::new(), slate_clap_offset_sec: 1.5 },
            CameraSlateSpec { label: "Cam B".into(), media_id: MediaId::new(), slate_clap_offset_sec: 2.0 },
        ];
        let bank = build_synced_multicam_bank("Interview", &slates, 4, 12).unwrap();
        assert_eq!(bank.angles[1].sync_offset, Rational64::new(1, 2).unwrap());
        assert_eq!(bank.cuts.len(), 3);
    }
}
