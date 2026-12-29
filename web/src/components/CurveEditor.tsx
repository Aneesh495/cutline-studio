import React from "react";
import type { SplineCurve } from "../types";

interface Props {
  curve: SplineCurve;
  onChange: (next: SplineCurve) => void;
}

export const CurveEditor: React.FC<Props> = ({ curve, onChange }) => {
  const sorted = [...curve.points].sort((a, b) => a.x - b.x);
  const pathD = sorted
    .map((pt, idx) => {
      const x = pt.x * 160;
      const y = (1 - pt.y) * 120;
      return `${idx === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  const liftMidtone = (delta: number) => {
    const mid = sorted.find((p) => Math.abs(p.x - 0.5) < 0.15);
    const curY = mid ? mid.y : 0.5;
    const nextY = Math.max(0.05, Math.min(0.95, curY + delta));
    onChange({
      points: [
        { x: 0, y: 0 },
        { x: 0.5, y: nextY },
        { x: 1, y: 1 },
      ],
    });
  };

  return (
    <div className="curve-editor">
      <svg viewBox="0 0 160 120" className="curve-svg" role="img" aria-label="Master Tone Curve">
        <rect x="0" y="0" width="160" height="120" fill="#0b0e14" stroke="#243044" />
        <line x1="0" y1="120" x2="160" y2="0" stroke="#2e3b52" strokeDasharray="3 3" />
        <path d={pathD} fill="none" stroke="#38bdf8" strokeWidth="2" />
        {sorted.map((p, i) => (
          <circle
            key={i}
            cx={p.x * 160}
            cy={(1 - p.y) * 120}
            r="3.5"
            fill="#f8fafc"
            stroke="#38bdf8"
          />
        ))}
      </svg>
      <div className="curve-controls">
        <button type="button" onClick={() => liftMidtone(-0.08)}>Mid -</button>
        <button type="button" onClick={() => onChange({ points: [{ x: 0, y: 0 }, { x: 1, y: 1 }] })}>
          Reset
        </button>
        <button type="button" onClick={() => liftMidtone(0.08)}>Mid +</button>
      </div>
    </div>
  );
};
