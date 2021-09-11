import React, { useState } from "react";
import type { AudioMeterReport, Track } from "../types";

interface Props {
  tracks: Track[];
  meters: AudioMeterReport | null;
}

export const AudioMixerPanel: React.FC<Props> = ({ tracks, meters }) => {
  const audioTracks = tracks.filter((t) => t.kind === "audio");
  const [eqBands, setEqBands] = useState<[number, number, number, number]>([0, 1.5, -1.0, 2.0]);
  const [compThresh, setCompThresh] = useState<number>(-14);
  const [compRatio, setCompRatio] = useState<number>(3.0);

  const eqPoints = eqBands
    .map((db, idx) => {
      const x = 18 + idx * 45;
      const y = 40 - db * 2.5;
      return `${x},${y}`;
    })
    .join(" ");

  return (
    <section className="panel" aria-label="Audio Mixer and Parametric EQ">
      <div className="panel-header">
        <span>AUDIO MIXER &amp; BS.1770 LOUDNESS</span>
        {meters && (
          <span className="muted-tag">{meters.integrated_lufs.toFixed(1)} LUFS</span>
        )}
      </div>
      <div className="mixer-body">
        <div className="mixer-tracks">
          {audioTracks.map((tr) => (
            <div key={tr.id} className="mixer-strip">
              <strong>{tr.name}</strong>
              <span>Gain: {tr.gain_db.toFixed(1)} dB</span>
              <span>Pan: {tr.pan.toFixed(2)}</span>
              <span className="muted-tag">
                {tr.muted ? "MUTED" : tr.soloed ? "SOLO" : "ACTIVE"}
              </span>
            </div>
          ))}
        </div>

        <div className="eq-block">
          <div className="scope-label">4-Band Parametric EQ (Hz: 80 / 400 / 2k / 10k)</div>
          <svg viewBox="0 0 180 80" className="eq-svg" role="img" aria-label="Parametric EQ Curve">
            <rect x="0" y="0" width="180" height="80" fill="#0b0e14" stroke="#243044" />
            <line x1="0" y1="40" x2="180" y2="40" stroke="#2e3b52" strokeDasharray="3 3" />
            <polyline fill="none" stroke="#2dd4bf" strokeWidth="2" points={eqPoints} />
            {eqBands.map((db, idx) => (
              <circle key={idx} cx={18 + idx * 45} cy={40 - db * 2.5} r="3.5" fill="#f8fafc" />
            ))}
          </svg>
          <div className="eq-sliders">
            {["Low", "LMid", "HMid", "High"].map((lbl, idx) => (
              <label key={lbl} className="mini-slider">
                <span>{lbl}</span>
                <input
                  type="range"
                  min={-12}
                  max={12}
                  step={0.5}
                  value={eqBands[idx]}
                  onChange={(e) => {
                    const next = [...eqBands] as [number, number, number, number];
                    next[idx] = Number(e.target.value);
                    setEqBands(next);
                  }}
                />
              </label>
            ))}
          </div>
          <div className="comp-row">
            <label>
              Comp Thresh ({compThresh} dB)
              <input
                type="range"
                min={-36}
                max={0}
                step={1}
                value={compThresh}
                onChange={(e) => setCompThresh(Number(e.target.value))}
              />
            </label>
            <label>
              Ratio ({compRatio.toFixed(1)}:1)
              <input
                type="range"
                min={1}
                max={12}
                step={0.5}
                value={compRatio}
                onChange={(e) => setCompRatio(Number(e.target.value))}
              />
            </label>
          </div>
        </div>
      </div>
    </section>
  );
};
