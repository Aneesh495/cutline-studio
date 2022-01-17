export function dbToLinear(db: number): number {
  return Math.pow(10, db / 20);
}

export function linearToDb(lin: number): number {
  return lin <= 1e-6 ? -120 : 20 * Math.log10(lin);
}

export function loudnessMakeupDb(currentLufs: number, targetLufs: number, ceilingDbfs = -1.0): {
  gainDb: number;
  estimatedPeakSafe: boolean;
} {
  const delta = Math.max(-18, Math.min(18, targetLufs - currentLufs));
  return {
    gainDb: delta,
    estimatedPeakSafe: currentLufs + delta <= ceilingDbfs,
  };
}

export function computePanGains(pan: number): [number, number] {
  const clamped = Math.max(-1, Math.min(1, pan));
  const angle = ((clamped + 1) * Math.PI) / 4;
  return [Math.cos(angle), Math.sin(angle)];
}
