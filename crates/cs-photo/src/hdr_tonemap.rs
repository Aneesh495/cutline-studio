//! Durand-Dorsey edge-preserving local HDR tone mapping operator.

use crate::buffer::PhotoBuffer;
use crate::denoise::{apply_bilateral_denoise, DenoiseParams};
use cs_core::Result;

/// Compresses high dynamic range contrast globally while preserving local high-frequency detail
/// using bilateral base/detail layer decomposition.
pub fn durand_local_tonemap(
    src: &PhotoBuffer,
    contrast_compression: f32,
    detail_boost: f32,
) -> Result<PhotoBuffer> {
    let base = apply_bilateral_denoise(
        src,
        DenoiseParams {
            luma_strength: 0.85,
            chroma_strength: 0.2,
            spatial_sigma: 2.5,
            radius: 3,
        },
    );

    let comp = contrast_compression.clamp(0.2, 1.0);
    let boost = detail_boost.clamp(0.5, 2.5);
    let mut out = src.clone();

    for y in 0..src.height {
        for x in 0..src.width {
            let p = src.get_pixel(x, y);
            let b = base.get_pixel(x, y);
            let lum_p = (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]).max(1e-4);
            let lum_b = (0.2126 * b[0] + 0.7152 * b[1] + 0.0722 * b[2]).max(1e-4);

            let log_b = lum_b.log10();
            let log_detail = lum_p.log10() - log_b;
            let out_log = log_b * comp + log_detail * boost;
            let target_lum = 10.0f32.powf(out_log);
            let ratio = target_lum / lum_p;

            out.set_pixel(
                x,
                y,
                [
                    (p[0] * ratio).clamp(0.0, 1.0),
                    (p[1] * ratio).clamp(0.0, 1.0),
                    (p[2] * ratio).clamp(0.0, 1.0),
                    p[3],
                ],
            );
        }
    }
    Ok(out)
}
