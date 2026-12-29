import React from "react";
import { rationalToSec, type Clip } from "../types";

interface Props {
  clip: Clip | null;
}

export const KeyframesPanel: React.FC<Props> = ({ clip }) => {
  if (!clip) {
    return (
      <section className="panel" aria-label="Speed Curve and Keyframes">
        <div className="panel-header">SPEED RAMP &amp; KEYFRAMES</div>
        <p className="empty-hint">Select a clip to inspect its rational speed ramp and transform keyframes.</p>
      </section>
    );
  }

  const dur = Math.max(0.1, rationalToSec(clip.timeline_duration));
  const kfs = clip.speed_curve.keyframes;
  const pts = kfs
    .map((k) => {
      const x = Math.min(180, (rationalToSec(k.timeline_offset) / dur) * 165 + 8);
      const sp = Math.max(0.2, Math.min(3.0, rationalToSec(k.speed)));
      const y = 70 - (sp / 3.0) * 58;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  return (
    <section className="panel" aria-label="Speed Curve and Keyframes">
      <div className="panel-header">
        <span>SPEED RAMP &amp; KEYFRAMES</span>
        <span className="muted-tag">{kfs.length} speed nodes</span>
      </div>
      <div className="inspector-body">
        <svg viewBox="0 0 180 80" className="eq-svg" role="img" aria-label="Speed Ramp Graph">
          <rect x="0" y="0" width="180" height="80" fill="#0b0e14" stroke="#243044" />
          <line x1="0" y1="51" x2="180" y2="51" stroke="#334155" strokeDasharray="3 3" />
          <polyline fill="none" stroke="#facc15" strokeWidth="2" points={pts} />
          {kfs.map((k, idx) => {
            const x = Math.min(180, (rationalToSec(k.timeline_offset) / dur) * 165 + 8);
            const sp = Math.max(0.2, Math.min(3.0, rationalToSec(k.speed)));
            const y = 70 - (sp / 3.0) * 58;
            return <circle key={idx} cx={x} cy={y} r="3.5" fill="#f8fafc" stroke="#facc15" />;
          })}
        </svg>
        <div className="muted-tag">
          Transform: pos({clip.transform.pos_x.toFixed(2)}, {clip.transform.pos_y.toFixed(2)}) |
          scale({clip.transform.scale_x.toFixed(2)}x) | opacity({(clip.transform.opacity * 100).toFixed(0)}%)
        </div>
      </div>
    </section>
  );
};
