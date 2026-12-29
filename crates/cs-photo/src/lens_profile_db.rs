//! Parametric cinema and stills lens optical calibration database
//! yielding Brown-Conrady distortion, vignette falloff, and chromatic magnification coefficients.

use crate::optics::LensCorrectionParams;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CinemaLensProfile {
    pub id: String,
    pub model_name: String,
    pub focal_length_mm: f32,
    pub max_t_stop: f32,
    pub is_anamorphic: bool,
    pub params: LensCorrectionParams,
}

/// Return Cutline Studio's built-in calibration profiles for spherical and anamorphic lenses.
pub fn builtin_lens_profiles() -> Vec<CinemaLensProfile> {
    vec![
        CinemaLensProfile {
            id: "cine_wide_24".into(),
            model_name: "Cutline Reference Prime 24mm T1.8".into(),
            focal_length_mm: 24.0,
            max_t_stop: 1.8,
            is_anamorphic: false,
            params: LensCorrectionParams {
                k1: -0.065,
                k2: 0.014,
                p1: 0.0,
                p2: 0.0,
                ca_red_scale: 1.0018,
                ca_blue_scale: 0.9984,
                vignette_amount: 0.28,
                vignette_midpoint: 0.55,
            },
        },
        CinemaLensProfile {
            id: "cine_std_50".into(),
            model_name: "Cutline Reference Prime 50mm T1.4".into(),
            focal_length_mm: 50.0,
            max_t_stop: 1.4,
            is_anamorphic: false,
            params: LensCorrectionParams {
                k1: -0.012,
                k2: 0.002,
                p1: 0.0,
                p2: 0.0,
                ca_red_scale: 1.0004,
                ca_blue_scale: 0.9997,
                vignette_amount: 0.14,
                vignette_midpoint: 0.60,
            },
        },
        CinemaLensProfile {
            id: "cine_portrait_85".into(),
            model_name: "Cutline Portrait Tele 85mm T1.4".into(),
            focal_length_mm: 85.0,
            max_t_stop: 1.4,
            is_anamorphic: false,
            params: LensCorrectionParams {
                k1: 0.018,
                k2: -0.004,
                p1: 0.0,
                p2: 0.0,
                ca_red_scale: 0.9996,
                ca_blue_scale: 1.0005,
                vignette_amount: 0.18,
                vignette_midpoint: 0.58,
            },
        },
        CinemaLensProfile {
            id: "anamorphic_40_2x".into(),
            model_name: "Cutline Scope Anamorphic 40mm 2x".into(),
            focal_length_mm: 40.0,
            max_t_stop: 2.0,
            is_anamorphic: true,
            params: LensCorrectionParams {
                k1: -0.092,
                k2: 0.025,
                p1: 0.0,
                p2: 0.0,
                ca_red_scale: 1.0026,
                ca_blue_scale: 0.9978,
                vignette_amount: 0.36,
                vignette_midpoint: 0.50,
            },
        },
    ]
}

/// Find the closest calibrated lens profile matching focal length (mm) and anamorphic flag.
pub fn find_closest_lens_profile(
    focal_length_mm: f32,
    prefer_anamorphic: bool,
) -> CinemaLensProfile {
    let all = builtin_lens_profiles();
    all.into_iter()
        .min_by(|a, b| {
            let penalty_a = if a.is_anamorphic == prefer_anamorphic { 0.0 } else { 200.0 };
            let penalty_b = if b.is_anamorphic == prefer_anamorphic { 0.0 } else { 200.0 };
            let da = (a.focal_length_mm - focal_length_mm).abs() + penalty_a;
            let db = (b.focal_length_mm - focal_length_mm).abs() + penalty_b;
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lens_profile_lookup_matches_focal_and_anamorphic_mode() {
        let p50 = find_closest_lens_profile(48.0, false);
        assert_eq!(p50.id, "cine_std_50");
        let p_ana = find_closest_lens_profile(40.0, true);
        assert!(p_ana.is_anamorphic);
    }
}
