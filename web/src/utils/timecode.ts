export interface TimebaseConfig {
  kind: string;
  drop_frame?: boolean;
}

export function nominalFps(tb: TimebaseConfig): number {
  switch (tb.kind) {
    case "fps23_976":
    case "fps24":
      return 24;
    case "fps25":
      return 25;
    case "fps29_97":
    case "fps30":
      return 30;
    case "fps50":
      return 50;
    case "fps59_94":
    case "fps60":
      return 60;
    default:
      return 30;
  }
}

export function isDropFrameTimebase(tb: TimebaseConfig): boolean {
  return Boolean(tb.drop_frame && (tb.kind === "fps29_97" || tb.kind === "fps59_94"));
}

/**
 * Exact SMPTE drop-frame timecode formatter matching Cutline Rust `cs-core`.
 */
export function formatSmpteTimecode(frameIndex: number, tb: TimebaseConfig): string {
  const nominal = nominalFps(tb);
  const dropFrame = isDropFrameTimebase(tb);
  let frame = Math.max(0, Math.floor(frameIndex));

  if (dropFrame && (nominal === 30 || nominal === 60)) {
    const dropFrames = nominal === 30 ? 2 : 4;
    const framesPer10Min = nominal * 600 - dropFrames * 9;
    const framesPerMin = nominal * 60 - dropFrames;
    const d = Math.floor(frame / framesPer10Min);
    const m = frame % framesPer10Min;
    let adjustment = dropFrames * 9 * d;
    if (m >= nominal * 60) {
      const extraMinutes = Math.floor((m - dropFrames) / framesPerMin);
      adjustment += dropFrames * extraMinutes;
    }
    frame += adjustment;
  }

  const framesPerHour = nominal * 3600;
  const hh = Math.floor(frame / framesPerHour) % 24;
  const mm = Math.floor((frame % framesPerHour) / (nominal * 60));
  const ss = Math.floor((frame % (nominal * 60)) / nominal);
  const ff = frame % nominal;
  const sep = dropFrame ? ";" : ":";
  const pad = (v: number) => String(v).padStart(2, "0");
  return `${pad(hh)}:${pad(mm)}:${pad(ss)}${sep}${pad(ff)}`;
}
