//! CIE 1931 2-degree spectral color matching, Planckian blackbody illuminants,
//! and spectral-to-XYZ/sRGB evaluation.

use crate::matrices::xyz_to_rgb_matrix;
use crate::transfer::oetf_rgb;
use cs_core::ColorSpace;

/// Analytical Gaussian fit to CIE 1931 2-degree color matching functions (Wyman, Sloan, Shirley 2013)
/// over visible wavelength `lambda_nm in [380.0, 780.0]`.
#[inline]
pub fn cie_1931_cmf(lambda_nm: f32) -> [f32; 3] {
    let t1 = (lambda_nm - 442.0) * if lambda_nm < 442.0 { 0.0624 } else { 0.0374 };
    let t2 = (lambda_nm - 599.8) * if lambda_nm < 599.8 { 0.0264 } else { 0.0323 };
    let t3 = (lambda_nm - 501.1) * if lambda_nm < 501.1 { 0.0490 } else { 0.0382 };
    let x = 0.362 * (-0.5 * t1 * t1).exp()
        + 1.056 * (-0.5 * t2 * t2).exp()
        - 0.065 * (-0.5 * t3 * t3).exp();

    let u1 = (lambda_nm - 568.8) * if lambda_nm < 568.8 { 0.0213 } else { 0.0247 };
    let u2 = (lambda_nm - 530.9) * if lambda_nm < 530.9 { 0.0613 } else { 0.0322 };
    let y = 0.821 * (-0.5 * u1 * u1).exp() + 0.286 * (-0.5 * u2 * u2).exp();

    let v1 = (lambda_nm - 437.0) * if lambda_nm < 437.0 { 0.0845 } else { 0.0278 };
    let v2 = (lambda_nm - 459.0) * if lambda_nm < 459.0 { 0.0385 } else { 0.0725 };
    let z = 1.217 * (-0.5 * v1 * v1).exp() + 0.681 * (-0.5 * v2 * v2).exp();

    [x.max(0.0), y.max(0.0), z.max(0.0)]
}

/// Planck's blackbody spectral radiance normalized at 560 nm for temperature `kelvin`.
#[inline]
pub fn planckian_spd(lambda_nm: f32, kelvin: f32) -> f32 {
    let t = kelvin.clamp(1000.0, 25_000.0) as f64;
    let c2 = 1.438777e7_f64; // hc/k in nm*K
    let l = lambda_nm as f64;
    let raw = (1.0 / l.powi(5)) / ((c2 / (l * t)).exp() - 1.0);
    let ref560 = (1.0 / 560.0_f64.powi(5)) / ((c2 / (560.0 * t)).exp() - 1.0);
    (raw / ref560.max(1e-30)) as f32
}

/// Integrates a spectral reflectance/illuminant curve `(380..780nm)` into CIE XYZ normalized to `Y = 1.0`.
pub fn integrate_blackbody_xyz(kelvin: f32) -> [f32; 3] {
    let mut xyz = [0.0f32; 3];
    let step = 5.0f32;
    let mut l = 380.0f32;
    while l <= 780.0 {
        let spd = planckian_spd(l, kelvin);
        let cmf = cie_1931_cmf(l);
        xyz[0] += spd * cmf[0] * step;
        xyz[1] += spd * cmf[1] * step;
        xyz[2] += spd * cmf[2] * step;
        l += step;
    }
    let y = xyz[1].max(1e-6);
    [xyz[0] / y, 1.0, xyz[2] / y]
}

/// Converts a blackbody color temperature in Kelvin to encoded sRGB swatch color.
pub fn blackbody_to_srgb(kelvin: f32) -> [f32; 3] {
    let xyz = integrate_blackbody_xyz(kelvin);
    let lin = xyz_to_rgb_matrix(ColorSpace::LinearRec709).mul_vec(xyz);
    let max_c = lin[0].max(lin[1]).max(lin[2]).max(1.0);
    let norm = [
        (lin[0] / max_c).clamp(0.0, 1.0),
        (lin[1] / max_c).clamp(0.0, 1.0),
        (lin[2] / max_c).clamp(0.0, 1.0),
    ];
    oetf_rgb(norm, ColorSpace::Srgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tungsten_warmer_than_daylight_in_srgb() {
        let warm = blackbody_to_srgb(3200.0);
        let cool = blackbody_to_srgb(9500.0);
        assert!(warm[0] > warm[2]);
        assert!(cool[2] > cool[0]);
    }
}
