export interface Rational64 {
  num: number;
  den: number;
}

export interface CurvePoint {
  x: number;
  y: number;
}

export interface SplineCurve {
  points: CurvePoint[];
}

export interface ChannelCurves {
  master: SplineCurve;
  red: SplineCurve;
  green: SplineCurve;
  blue: SplineCurve;
}

export interface CropRect {
  x: number;
  y: number;
  width: number;
  height: number;
  straighten_deg: number;
}

export interface PhotoEditStack {
  exposure_ev: number;
  contrast: number;
  highlights: number;
  shadows: number;
  whites: number;
  blacks: number;
  temperature_kelvin: number;
  tint: number;
  saturation: number;
  vibrance: number;
  sharpen_amount: number;
  curves: ChannelCurves;
  crop: CropRect;
  perspective: Record<string, [number, number]>;
  local_adjustments: unknown[];
  heal_strokes: unknown[];
  lut: unknown | null;
}

export interface SpeedKeyframe {
  timeline_offset: Rational64;
  speed: Rational64;
  mode: "step" | "linear";
}

export interface SpeedCurve {
  keyframes: SpeedKeyframe[];
}

export interface ClipTransform {
  pos_x: number;
  pos_y: number;
  scale_x: number;
  scale_y: number;
  rotation_deg: number;
  opacity: number;
}

export interface Clip {
  id: string;
  name: string;
  kind: {
    kind: "media" | "nested_sequence" | "generator";
    media_id?: string;
    is_still?: boolean;
    sequence_id?: string;
  };
  timeline_start: Rational64;
  timeline_duration: Rational64;
  source_in: Rational64;
  source_out: Rational64;
  jl_audio_offset: Rational64;
  speed_curve: SpeedCurve;
  transform: ClipTransform;
  photo_stack: PhotoEditStack;
  masks: unknown[];
  blend_mode: string;
  alpha_mode: string;
  gain_db: number;
  pan: number;
  enabled: boolean;
}

export interface SubtitleCue {
  id: string;
  start: Rational64;
  end: Rational64;
  text: string;
  font_family: string;
  font_size: number;
  position_y: number;
}

export interface Track {
  id: string;
  name: string;
  kind: "video" | "audio" | "subtitle" | "adjustment";
  locked: boolean;
  muted: boolean;
  soloed: boolean;
  gain_db: number;
  pan: number;
  clips: Clip[];
  subtitle_cues: SubtitleCue[];
}

export interface Marker {
  id: string;
  time: Rational64;
  duration: Rational64;
  label: string;
  note: string;
  color: string;
}

export interface Sequence {
  id: string;
  name: string;
  timebase: { kind: string; drop_frame?: boolean };
  dimensions: { width: number; height: number };
  sample_rate: number;
  working_space: string;
  tracks: Track[];
  markers: Marker[];
}

export interface MediaEntry {
  id: string;
  name: string;
  master_path: string;
  proxy_path: string | null;
  sha256: string;
  is_still: boolean;
  has_video: boolean;
  has_audio: boolean;
  dimensions: { width: number; height: number };
  duration: Rational64;
  color_space: string;
  is_online: boolean;
  use_proxy: boolean;
  photo_stack: PhotoEditStack;
}

export interface PhotoPreset {
  name: string;
  description: string;
  preserve_crop: boolean;
  stack: PhotoEditStack;
}

export interface Project {
  name: string;
  media: Record<string, MediaEntry>;
  sequences: Record<string, Sequence>;
  root_sequence_id: string;
  photo_presets: PhotoPreset[];
}

export interface ScopesReport {
  width: number;
  height: number;
  waveform_cols: number;
  waveform_rows: number;
  luma_waveform: number[];
  hist_r: number[];
  hist_g: number[];
  hist_b: number[];
  hist_luma: number[];
  vectorscope_size: number;
  vectorscope: number[];
  mean_luma: number;
  peak_luma: number;
  min_luma: number;
  clipped_highlights_pct: number;
  crushed_blacks_pct: number;
}

export interface AudioMeterReport {
  sample_rate_hz: number;
  channels: number;
  channel_order: string[];
  total_frames: number;
  duration_sec: number;
  peak_dbfs: number[];
  rms_dbfs: number[];
  integrated_lufs: number;
  clipped_samples: number;
}

export interface Diagnostic {
  code: string;
  severity: string;
  message: string;
  recovery_hint: string | null;
}

export interface ScopesResponse {
  ok: boolean;
  frame: number;
  timecode: string;
  backend_used: string;
  proxy_mode: boolean;
  render_time_ms: number;
  tiles_rendered: number;
  tiles_cached: number;
  diagnostics: Diagnostic[];
  scopes: ScopesReport;
  audio_meters: AudioMeterReport;
}

export interface ProjectResponse {
  ok: boolean;
  project: Project;
  undo_depth: number;
  redo_depth: number;
  undo_labels: string[];
  proxy_preview: boolean;
  last_render_ms: number;
  last_affected_tiles: number;
}

export function rationalToSec(r: Rational64): number {
  return r.den === 0 ? 0 : r.num / r.den;
}
export interface AnalyticsGap {
  track_id: string;
  track_name: string;
  start: Rational64;
  end: Rational64;
  duration: Rational64;
}

export interface SequenceAnalytics {
  track_count: number;
  clip_count: number;
  marker_count: number;
  subtitle_cue_count: number;
  total_duration_sec: number;
}

export interface AnalyticsResponse {
  ok: boolean;
  analytics: {
    sequence: SequenceAnalytics;
    footprint: Record<string, unknown>;
    gaps: AnalyticsGap[];
    unused_media_count: number;
    flattened_span_count: number;
  };
}

export interface PresetCatalogItem {
  name: string;
  description: string;
  exposure_ev: number;
  contrast: number;
  temperature_kelvin: number;
}

export interface ClipSearchMatch {
  track_id: string;
  track_name: string;
  clip_id: string;
  clip_name: string;
  start: Rational64;
  duration: Rational64;
}

export interface ExchangeBundleResponse {
  ok: boolean;
  bundle: {
    edl: string;
    fcpxml: string;
  };
}

export interface GradeNodeSpec {
  id: string;
  label: string;
  kind: "cdl" | "curves" | "lut3d" | "halation" | "chroma_key" | "odt";
  enabled: boolean;
  mix: number;
  params: Record<string, number | string>;
}

export interface EffectRackState {
  bloomThreshold: number;
  bloomRadiusPx: number;
  bloomIntensity: number;
  crtScanlines: number;
  crtChromaBleed: number;
  kaleidoscopeSectors: number;
  kaleidoscopeZoom: number;
  keyTolerance: number;
  matteFeatherPx: number;
  matteChokePx: number;
  zoneEqEv: number[];
}
