//! Audio workstation DSP: sample-accurate gain/pan/fade automation envelopes,
//! Schroeder reverb, stereo delay, de-esser, noise gate, Kaiser-sinc resampler,
//! WSOLA pitch-preserving time stretch, and EBU R128 loudness normalization.

pub mod envelope;
pub mod fx;
pub mod loudness;
pub mod multiband_comp;
pub mod pitch_shifter;
pub mod resampler;
pub mod room_ir_convolve;
pub mod spatial;
pub mod spectral_eq;
pub mod stem_router;
pub mod synth_bed;

pub use envelope::{apply_clip_fades, AudioEnvelope, EnvelopePoint, FadeCurve};
pub use fx::{
    apply_deesser, apply_noise_gate, apply_schroeder_reverb, apply_stereo_delay,
    apply_stereo_width, ReverbParams, StereoDelayParams,
};
pub use loudness::{
    measure_true_peak_4x, normalize_to_lufs, LoudnessNormalizationReport,
};
pub use multiband_comp::{apply_multiband_compressor, measure_stereo_correlation, MultibandCompConfig};
pub use pitch_shifter::{apply_mastering_eq, shift_pitch_semitones, MasteringEqParams};
pub use resampler::{resample_sinc_kaiser, wsola_time_stretch};
pub use room_ir_convolve::{convolve_room_reverb, synthesize_room_impulse_response, RoomIrConfig};
pub use spatial::{apply_haas_widener, pan_mono_to_surround_51};
pub use spectral_eq::{dominant_frequency_hz, fft_radix2, Complex64};
pub use stem_router::{mix_dialogue_ducked_music, SidechainDuckConfig, StemRole};
pub use synth_bed::{encode_smpte_ltc_frame, generate_pink_noise};
