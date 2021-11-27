import React, { useState } from "react";
import type { Clip } from "../types";

interface KeyframeCurveEditorPanelProps {
  clip: Clip | null;
}

type SplinePreset = "ease_in_out" | "linear" | "snap_out" | "overshoot";

const SPLINE_POINTS: Record<SplinePreset, Array<[number, number]>> = {
  linear: [
    [0, 100],
    [100, 75],
    [200, 50],
    [300, 25],
    [400, 0],
  ],
  ease_in_out: [
    [0, 100],
    [90, 96],
    [200, 50],
    [310, 4],
    [400, 0],
  ],
  snap_out: [
    [0, 100],
    [45, 22],
    [160, 8],
    [280, 2],
    [400, 0],
  ],
  overshoot: [
    [0, 100],
    [120, 40],
    [250, -6],
    [330, 4],
    [400, 0],
  ],
};

export const KeyframeCurveEditorPanel: React.FC<KeyframeCurveEditorPanelProps> = ({ clip }) => {
  const [preset, setPreset] = useState<SplinePreset>("ease_in_out");
  const [autoOrient, setAutoOrient] = useState<boolean>(true);
  const pts = SPLINE_POINTS[preset];
  const poly = pts.map(([x, y]) => `${x + 20},${y + 15}`).join(" ");

  return (
    <section className="panel keyframe-curve-panel" aria-label="Motion & Speed Spline Editor">
      <div className="panel-header">
        <span>MOTION & SPEED SPLINE CURVE</span>
        <span className="muted-tag">{clip ? clip.name : "No clip selected"}</span>
      </div>

      <div className="tool-group">
        {(["linear", "ease_in_out", "snap_out", "overshoot"] as const).map((p) => (
          <button
            key={p}
            type="button"
            className={preset === p ? "active" : ""}
            onClick={() => setPreset(p)}
          >
            {p.replace(/_/g, " ").toUpperCase()}
          </button>
        ))}
        <button type="button" onClick={() => setAutoOrient((v) => !v)}>
          Auto-Orient: {autoOrient ? "ON" : "OFF"}
        </button>
      </div>

      <svg viewBox="0 0 440 130" className="spline-svg" role="img" aria-label="Bezier easing curve">
        <rect x="20" y="15" width="400" height="100" fill="#090d13" stroke="#223044" />
        <line x1="20" y1="65" x2="420" y2="65" stroke="#1e2a3b" strokeDasharray="4 4" />
        <polyline fill="none" stroke="#58a6ff" strokeWidth="2.4" points={poly} />
        {pts.map(([x, y], idx) => (
          <circle key={idx} cx={x + 20} cy={y + 15} r={4} fill="#f2a65a" />
        ))}
      </svg>

      {clip && (
        <div className="scope-stats-row">
          <span>Pos: ({clip.transform.pos_x.toFixed(2)}, {clip.transform.pos_y.toFixed(2)})</span>
          <span>Scale: {clip.transform.scale_x.toFixed(2)}x</span>
          <span>Rot: {clip.transform.rotation_deg.toFixed(1)} deg</span>
          <span>Speed Keyframes: {clip.speed_curve.keyframes.length}</span>
        </div>
      )}
    </section>
  );
};
