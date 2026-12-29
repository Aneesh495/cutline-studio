//! Electro-optical (EOTF) and opto-electronic (OETF) transfer functions.

use cs_core::ColorSpace;

const PQ_M1: f32 = 2610.0 / 16384.0;
const PQ_M2: f32 = (2523.0 / 4096.0) * 128.0;
const PQ_C1: f32 = 3424.0 / 4096.0;
const PQ_C2: f32 = (2413.0 / 4096.0) * 32.0;
const PQ_C3: f32 = (2392.0 / 4096.0) * 32.0;
const PQ_PEAK_NITS: f32 = 10_000.0;
const SDR_REF_NITS: f32 = 100.0;

const HLG_A: f32 = 0.17883277;
const HLG_B: f32 = 1.0 - 4.0 * HLG_A;

#[inline]
const fn hlg_c() -> f32 {
    0.55991073
}

/// Converts a single encoded channel into scene/display linear light.
/// For PQ (`Rec2100Pq`), normalized `1.0` linear corresponds to 100 nits SDR reference
/// (so 10,000 nits maps to `100.0`).
#[inline]
pub fn eotf_channel(v: f32, space: ColorSpace) -> f32 {
    match space {
        ColorSpace::LinearSrgb | ColorSpace::LinearRec709 | ColorSpace::AcesCg => v,
        ColorSpace::Srgb | ColorSpace::DisplayP3 => {
            let sign = if v < 0.0 { -1.0 } else { 1.0 };
            let av = v.abs();
            let lin = if av <= 0.04045 {
                av / 12.92
            } else {
                ((av + 0.055) / 1.055).powf(2.4)
            };
            sign * lin
        }
        ColorSpace::Rec709 | ColorSpace::Rec2020 => {
            let sign = if v < 0.0 { -1.0 } else { 1.0 };
            let av = v.abs();
            let lin = if av < 0.081 {
                av / 4.5
            } else {
                ((av + 0.099) / 1.099).powf(1.0 / 0.45)
            };
            sign * lin
        }
        ColorSpace::Rec2100Pq => {
            let e = v.clamp(0.0, 1.0);
            if e == 0.0 {
                return 0.0;
            }
            let e_pow = e.powf(1.0 / PQ_M2);
            let num = (e_pow - PQ_C1).max(0.0);
            let den = (PQ_C2 - PQ_C3 * e_pow).max(1e-7);
            let y_norm = (num / den).powf(1.0 / PQ_M1);
            y_norm * (PQ_PEAK_NITS / SDR_REF_NITS)
        }
        ColorSpace::Rec2100Hlg => {
            let e = v.clamp(0.0, 1.0);
            if e <= 0.5 {
                (e * e) / 3.0
            } else {
                (((e - hlg_c()) / HLG_A).exp() + HLG_B) / 12.0
            }
        }
    }
}

/// Converts a single linear-light channel into encoded signal values.
#[inline]
pub fn oetf_channel(lin: f32, space: ColorSpace) -> f32 {
    match space {
        ColorSpace::LinearSrgb | ColorSpace::LinearRec709 | ColorSpace::AcesCg => lin,
        ColorSpace::Srgb | ColorSpace::DisplayP3 => {
            let sign = if lin < 0.0 { -1.0 } else { 1.0 };
            let al = lin.abs();
            let enc = if al <= 0.0031308 {
                al * 12.92
            } else {
                1.055 * al.powf(1.0 / 2.4) - 0.055
            };
            sign * enc
        }
        ColorSpace::Rec709 | ColorSpace::Rec2020 => {
            let sign = if lin < 0.0 { -1.0 } else { 1.0 };
            let al = lin.abs();
            let enc = if al < 0.018 {
                al * 4.5
            } else {
                1.099 * al.powf(0.45) - 0.099
            };
            sign * enc
        }
        ColorSpace::Rec2100Pq => {
            let y_norm = (lin * (SDR_REF_NITS / PQ_PEAK_NITS)).clamp(0.0, 1.0);
            if y_norm == 0.0 {
                return 0.0;
            }
            let y_pow = y_norm.powf(PQ_M1);
            ((PQ_C1 + PQ_C2 * y_pow) / (1.0 + PQ_C3 * y_pow)).powf(PQ_M2)
        }
        ColorSpace::Rec2100Hlg => {
            let e = lin.max(0.0);
            if e <= 1.0 / 12.0 {
                (3.0 * e).sqrt()
            } else {
                HLG_A * (12.0 * e - HLG_B).ln() + hlg_c()
            }
        }
    }
}

#[inline]
pub fn eotf_rgb(rgb: [f32; 3], space: ColorSpace) -> [f32; 3] {
    [
        eotf_channel(rgb[0], space),
        eotf_channel(rgb[1], space),
        eotf_channel(rgb[2], space),
    ]
}

#[inline]
pub fn oetf_rgb(rgb: [f32; 3], space: ColorSpace) -> [f32; 3] {
    [
        oetf_channel(rgb[0], space),
        oetf_channel(rgb[1], space),
        oetf_channel(rgb[2], space),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_roundtrips() {
        for space in [
            ColorSpace::Srgb,
            ColorSpace::Rec709,
            ColorSpace::DisplayP3,
            ColorSpace::Rec2020,
            ColorSpace::Rec2100Pq,
            ColorSpace::Rec2100Hlg,
        ] {
            for i in 1..10 {
                let x = (i as f32) / 10.0;
                let lin = eotf_channel(x, space);
                let back = oetf_channel(lin, space);
                assert!(
                    (back - x).abs() < 1e-4,
                    "roundtrip failed for {space:?} at {x}: {back}"
                );
            }
        }
    }
}
