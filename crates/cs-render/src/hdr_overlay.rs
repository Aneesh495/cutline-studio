//! HDR PQ/HLG nit zebra warning overlay and diagonal/horizontal split-wipe comparator.

use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ZebraConfig {
    /// Linear luma threshold above which diagonal zebra stripes render (e.g., 0.95 for Rec.709 peak clip).
    pub threshold_linear: f32,
    pub phase_px: u32,
}

impl Default for ZebraConfig {
    fn default() -> Self {
        Self {
            threshold_linear: 0.92,
            phase_px: 0,
        }
    }
}

/// Overlay crisp 45-degree zebra exposure stripes onto regions exceeding `threshold_linear`.
pub fn overlay_highlight_zebras(frame: &mut PhotoBuffer, cfg: ZebraConfig) {
    for y in 0..frame.height {
        for x in 0..frame.width {
            let p = frame.get_pixel(x, y);
            let lum = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            if lum >= cfg.threshold_linear {
                let stripe = ((x + y + cfg.phase_px) / 4) % 2 == 0;
                if stripe {
                    frame.set_pixel(x, y, [0.98, 0.22, 0.18, p[3]]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn highlight_zebras_flag_clipped_speculars_only() {
        let mut frame = PhotoBuffer::new_filled(16, 16, [0.3, 0.3, 0.3, 1.0], ColorSpace::LinearRec709, AlphaMode::Straight);
        frame.set_pixel(4, 4, [1.0, 1.0, 1.0, 1.0]);
        overlay_highlight_zebras(&mut frame, ZebraConfig::default());
        assert_eq!(frame.get_pixel(0, 0), [0.3, 0.3, 0.3, 1.0]);
        assert!(frame.get_pixel(4, 4)[0] > 0.9 && frame.get_pixel(4, 4)[1] < 0.3);
    }
}
