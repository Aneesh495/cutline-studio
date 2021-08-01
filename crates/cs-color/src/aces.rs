//! Camera log transfer functions (ARRI LogC3/LogC4, Sony S-Log3, RED Log3G10, ACEScct)
//! and ACES RRT/ODT analytical tone curves.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraLogProfile {
    Linear,
    AcesCct,
    ArriLogC3,
    ArriLogC4,
    SonySLog3,
    RedLog3G10,
}

impl CameraLogProfile {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Linear => "Scene Linear",
            Self::AcesCct => "ACEScct",
            Self::ArriLogC3 => "ARRI LogC3 (EI 800)",
            Self::ArriLogC4 => "ARRI LogC4",
            Self::SonySLog3 => "Sony S-Log3",
            Self::RedLog3G10 => "RED Log3G10",
        }
    }
}

/// Converts a camera-log encoded channel `[0, 1]` to scene-referred linear light.
pub fn log_to_linear(v: f32, profile: CameraLogProfile) -> f32 {
    match profile {
        CameraLogProfile::Linear => v,
        CameraLogProfile::AcesCct => {
            const CUT: f32 = 0.155251141552511;
            if v <= CUT {
                (v - 0.0729055341958355) / 10.5402377416545
            } else {
                2.0f32.powf(v * 17.52 - 9.72)
            }
        }
        CameraLogProfile::ArriLogC3 => {
            // EI 800 nominal parameters
            const CUT: f32 = 0.1496582;
            const A: f32 = 5.555556;
            const B: f32 = 0.052272;
            const C: f32 = 0.247190;
            const D: f32 = 0.385537;
            const E: f32 = 5.367655;
            const F: f32 = 0.092809;
            if v > CUT {
                (10.0f32.powf((v - D) / C) - B) / A
            } else {
                (v - F) / E
            }
        }
        CameraLogProfile::ArriLogC4 => {
            const A: f32 = 2231.826309067688;
            const B: f32 = 0.9071358748778104;
            const C: f32 = 0.09286412512218964;
            const S: f32 = 0.1135972086105891;
            const T: f32 = -0.01805699611991131;
            if v >= 0.0 {
                let p = (v * 14.0 - 6.0) * (1.0 / B) + 0.0;
                let _ = p;
                (2.0f32.powf(14.0 * ((v - C) / B) + 6.0) - 64.0) / A
            } else {
                v * S + T
            }
        }
        CameraLogProfile::SonySLog3 => {
            const CUT: f32 = 171.2102946929 / 1023.0;
            if v >= CUT {
                10.0f32.powf((v * 1023.0 - 420.0) / 261.5) * (0.18 + 0.01) - 0.01
            } else {
                (v * 1023.0 - 95.0) * 0.01125 / (171.2102946929 - 95.0)
            }
        }
        CameraLogProfile::RedLog3G10 => {
            const A: f32 = 0.224282;
            const B: f32 = 155.975327;
            const C: f32 = 0.01;
            const G: f32 = 15.1927;
            if v < 0.0 {
                (v / G) - C
            } else {
                ((10.0f32.powf(v / A) - 1.0) / B) - C
            }
        }
    }
}

/// Converts scene-referred linear light to a camera-log encoded channel.
pub fn linear_to_log(lin: f32, profile: CameraLogProfile) -> f32 {
    match profile {
        CameraLogProfile::Linear => lin,
        CameraLogProfile::AcesCct => {
            const CUT: f32 = 0.0078125;
            if lin <= CUT {
                10.5402377416545 * lin + 0.0729055341958355
            } else {
                (lin.log2() + 9.72) / 17.52
            }
        }
        CameraLogProfile::ArriLogC3 => {
            const CUT: f32 = 0.010591;
            const A: f32 = 5.555556;
            const B: f32 = 0.052272;
            const C: f32 = 0.247190;
            const D: f32 = 0.385537;
            const E: f32 = 5.367655;
            const F: f32 = 0.092809;
            if lin > CUT {
                C * (A * lin + B).log10() + D
            } else {
                E * lin + F
            }
        }
        CameraLogProfile::ArriLogC4 => {
            const A: f32 = 2231.826309067688;
            const B: f32 = 0.9071358748778104;
            const C: f32 = 0.09286412512218964;
            const S: f32 = 0.1135972086105891;
            const T: f32 = -0.01805699611991131;
            if lin >= T {
                ((A * lin + 64.0).log2() - 6.0) / 14.0 * B + C
            } else {
                (lin - T) / S
            }
        }
        CameraLogProfile::SonySLog3 => {
            const CUT: f32 = 0.01125;
            if lin >= CUT {
                (420.0 + ((lin + 0.01) / (0.18 + 0.01)).log10() * 261.5) / 1023.0
            } else {
                (lin * (171.2102946929 - 95.0) / 0.01125 + 95.0) / 1023.0
            }
        }
        CameraLogProfile::RedLog3G10 => {
            const A: f32 = 0.224282;
            const B: f32 = 155.975327;
            const C: f32 = 0.01;
            const G: f32 = 15.1927;
            let x = lin + C;
            if x < 0.0 {
                x * G
            } else {
                A * (x * B + 1.0).log10()
            }
        }
    }
}

pub fn log_to_linear_rgb(rgb: [f32; 3], profile: CameraLogProfile) -> [f32; 3] {
    [
        log_to_linear(rgb[0], profile),
        log_to_linear(rgb[1], profile),
        log_to_linear(rgb[2], profile),
    ]
}

pub fn linear_to_log_rgb(rgb: [f32; 3], profile: CameraLogProfile) -> [f32; 3] {
    [
        linear_to_log(rgb[0], profile),
        linear_to_log(rgb[1], profile),
        linear_to_log(rgb[2], profile),
    ]
}

/// Analytical ACES RRT+ODT fit (Stephen Hill's AP1/sRGB approximation) for scene-linear RGB.
pub fn aces_rrt_odt_srgb(rgb: [f32; 3]) -> [f32; 3] {
    let m1 = [
        [0.59719f32, 0.35458, 0.04823],
        [0.07600, 0.90834, 0.01566],
        [0.02840, 0.13383, 0.83777],
    ];
    let m2 = [
        [1.60475f32, -0.53108, -0.07367],
        [-0.10208, 1.10813, -0.00605],
        [-0.00327, -0.07276, 1.07602],
    ];
    let v = [
        m1[0][0] * rgb[0] + m1[0][1] * rgb[1] + m1[0][2] * rgb[2],
        m1[1][0] * rgb[0] + m1[1][1] * rgb[1] + m1[1][2] * rgb[2],
        m1[2][0] * rgb[0] + m1[2][1] * rgb[1] + m1[2][2] * rgb[2],
    ];
    let rrt = [
        (v[0] * (v[0] + 0.0245786) - 0.000090537) / (v[0] * (0.983729 * v[0] + 0.4329510) + 0.238081),
        (v[1] * (v[1] + 0.0245786) - 0.000090537) / (v[1] * (0.983729 * v[1] + 0.4329510) + 0.238081),
        (v[2] * (v[2] + 0.0245786) - 0.000090537) / (v[2] * (0.983729 * v[2] + 0.4329510) + 0.238081),
    ];
    [
        (m2[0][0] * rrt[0] + m2[0][1] * rrt[1] + m2[0][2] * rrt[2]).clamp(0.0, 1.0),
        (m2[1][0] * rrt[0] + m2[1][1] * rrt[1] + m2[1][2] * rrt[2]).clamp(0.0, 1.0),
        (m2[2][0] * rrt[0] + m2[2][1] * rrt[1] + m2[2][2] * rrt[2]).clamp(0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_log_roundtrips() {
        for prof in [
            CameraLogProfile::AcesCct,
            CameraLogProfile::ArriLogC3,
            CameraLogProfile::ArriLogC4,
            CameraLogProfile::SonySLog3,
            CameraLogProfile::RedLog3G10,
        ] {
            for &lin in &[0.02f32, 0.18, 0.9, 2.5] {
                let enc = linear_to_log(lin, prof);
                let back = log_to_linear(enc, prof);
                assert!(
                    (back - lin).abs() < 1e-3,
                    "roundtrip failed for {prof:?} at {lin}: got {back}"
                );
            }
        }
    }
}
