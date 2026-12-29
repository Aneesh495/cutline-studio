//! Radix-2 Cooley-Tukey FFT spectrum analyzer and spectral magnitude profiling.

use cs_media::AudioBuffer;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    #[inline]
    pub fn mag(self) -> f64 {
        self.re.hypot(self.im)
    }
}

/// In-place iterative radix-2 Cooley-Tukey FFT (`len` must be a power of 2).
pub fn fft_radix2(buf: &mut [Complex64], inverse: bool) {
    let n = buf.len();
    if n <= 1 || !n.is_power_of_two() {
        return;
    }

    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let ang = sign * 2.0 * std::f64::consts::PI / (len as f64);
        let wlen = Complex64 {
            re: ang.cos(),
            im: ang.sin(),
        };
        let half = len / 2;
        for start in (0..n).step_by(len) {
            let mut w = Complex64 { re: 1.0, im: 0.0 };
            for k in 0..half {
                let u = buf[start + k];
                let t_raw = buf[start + k + half];
                let v = Complex64 {
                    re: t_raw.re * w.re - t_raw.im * w.im,
                    im: t_raw.re * w.im + t_raw.im * w.re,
                };
                buf[start + k] = Complex64 {
                    re: u.re + v.re,
                    im: u.im + v.im,
                };
                buf[start + k + half] = Complex64 {
                    re: u.re - v.re,
                    im: u.im - v.im,
                };
                w = Complex64 {
                    re: w.re * wlen.re - w.im * wlen.im,
                    im: w.re * wlen.im + w.im * wlen.re,
                };
            }
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for c in buf.iter_mut() {
            c.re *= inv_n;
            c.im *= inv_n;
        }
    }
}

/// Computes the dominant frequency bin in Hz across a Hann-windowed FFT segment.
pub fn dominant_frequency_hz(buf: &AudioBuffer, start_frame: usize, fft_size: usize) -> f64 {
    let n = fft_size.next_power_of_two().clamp(64, 8192);
    let ch = buf.layout.channel_count().max(1);
    let frames = buf.frame_count();
    let mut fft_in = vec![Complex64 { re: 0.0, im: 0.0 }; n];

    for i in 0..n {
        let idx = start_frame + i;
        if idx < frames {
            let win = 0.5 * (1.0 - (2.0 * std::f64::consts::PI * (i as f64) / (n as f64)).cos());
            fft_in[i].re = (buf.samples[idx * ch] as f64) * win;
        }
    }

    fft_radix2(&mut fft_in, false);
    let mut best_bin = 1usize;
    let mut best_mag = 0.0f64;
    for k in 1..(n / 2) {
        let m = fft_in[k].mag();
        if m > best_mag {
            best_mag = m;
            best_bin = k;
        }
    }
    (best_bin as f64) * (buf.sample_rate.hz() as f64) / (n as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AudioChannelLayout, SampleRate};

    #[test]
    fn fft_detects_1000hz_tone_accurately() {
        let sr = SampleRate::HZ_48000;
        let samples: Vec<f32> = (0..4096)
            .map(|i| (2.0 * std::f32::consts::PI * 1000.0 * (i as f32) / 48_000.0).sin())
            .collect();
        let buf = AudioBuffer {
            sample_rate: sr,
            layout: AudioChannelLayout::Mono,
            samples,
        };
        let freq = dominant_frequency_hz(&buf, 0, 2048);
        assert!((freq - 1000.0).abs() < 30.0, "detected {freq} Hz");
    }
}
