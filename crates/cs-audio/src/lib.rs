//! Audio workstation DSP: sample-accurate gain/pan/fade automation envelopes,
//! Schroeder reverb, stereo delay, de-esser, noise gate, Kaiser-sinc resampler,
//! WSOLA pitch-preserving time stretch, and EBU R128 loudness normalization.

pub mod envelope;
pub mod fx;
pub mod loudness;
pub mod resampler;

pub use envelope::{apply_clip_fades, AudioEnvelope, EnvelopePoint, FadeCurve};
pub use fx::{
    apply_deesser, apply_noise_gate, apply_schroeder_reverb, apply_stereo_delay,
    apply_stereo_width, ReverbParams, StereoDelayParams,
};
pub use loudness::{
    measure_true_peak_4x, normalize_to_lufs, LoudnessNormalizationReport,
};
pub use resampler::{resample_sinc_kaiser, wsola_time_stretch};
