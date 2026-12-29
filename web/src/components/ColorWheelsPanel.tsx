import React, { useState } from "react";

interface WheelState {
  lift: [number, number, number];
  gamma: [number, number, number];
  gain: [number, number, number];
  cdlSlope: [number, number, number];
  cdlSat: number;
  logProfile: string;
}

interface Props {
  onApplyColorGrade?: (grade: WheelState) => void;
}

export const ColorWheelsPanel: React.FC<Props> = ({ onApplyColorGrade }) => {
  const [state, setState] = useState<WheelState>({
    lift: [0, 0, 0],
    gamma: [0, 0, 0],
    gain: [1, 1, 1],
    cdlSlope: [1, 1, 1],
    cdlSat: 1,
    logProfile: "linear",
  });

  const updateWheel = (
    wheel: "lift" | "gamma" | "gain",
    idx: number,
    val: number
  ) => {
    const nextVec = [...state[wheel]] as [number, number, number];
    nextVec[idx] = val;
    const next = { ...state, [wheel]: nextVec };
    setState(next);
    onApplyColorGrade?.(next);
  };

  const renderWheelSvg = (
    label: string,
    rgb: [number, number, number],
    neutral: number
  ) => {
    const dx = (rgb[0] - rgb[2]) * 26;
    const dy = ((rgb[0] + rgb[2]) * 0.5 - rgb[1]) * 26;
    const cx = 44 + Math.max(-28, Math.min(28, dx));
    const cy = 44 + Math.max(-28, Math.min(28, dy));
    return (
      <div className="wheel-card" key={label}>
        <div className="scope-label">{label}</div>
        <svg viewBox="0 0 88 88" className="wheel-svg" role="img" aria-label={`${label} Color Wheel`}>
          <defs>
            <radialGradient id={`wg-${label}`}>
              <stop offset="0%" stopColor="#1e293b" />
              <stop offset="100%" stopColor="#0b0e14" />
            </radialGradient>
          </defs>
          <circle cx="44" cy="44" r="38" fill={`url(#wg-${label})`} stroke="#334155" strokeWidth="1.5" />
          <line x1="44" y1="6" x2="44" y2="82" stroke="#1e293b" />
          <line x1="6" y1="44" x2="82" y2="44" stroke="#1e293b" />
          <circle cx={cx} cy={cy} r="5" fill="#38bdf8" stroke="#f8fafc" strokeWidth="1.2" />
        </svg>
        <div className="wheel-sliders">
          {["R", "G", "B"].map((ch, idx) => (
            <label key={ch} className="mini-slider">
              <span>{ch}</span>
              <input
                type="range"
                min={neutral - 0.5}
                max={neutral + 0.5}
                step={0.02}
                value={rgb[idx]}
                onChange={(e) =>
                  updateWheel(
                    label.toLowerCase() as "lift" | "gamma" | "gain",
                    idx,
                    Number(e.target.value)
                  )
                }
              />
            </label>
          ))}
        </div>
      </div>
    );
  };

  return (
    <section className="panel" aria-label="Color Wheels and Camera Log IDT">
      <div className="panel-header">
        <span>3-WAY WHEELS &amp; ASC CDL</span>
        <select
          value={state.logProfile}
          aria-label="Camera Log IDT"
          onChange={(e) => setState({ ...state, logProfile: e.target.value })}
        >
          <option value="linear">IDT: Linear / Rec.709</option>
          <option value="aces_cct">IDT: ACEScct</option>
          <option value="arri_log_c3">IDT: ARRI LogC3</option>
          <option value="sony_s_log3">IDT: Sony S-Log3</option>
          <option value="red_log3g10">IDT: RED Log3G10</option>
        </select>
      </div>
      <div className="wheels-grid">
        {renderWheelSvg("Lift", state.lift, 0)}
        {renderWheelSvg("Gamma", state.gamma, 0)}
        {renderWheelSvg("Gain", state.gain, 1)}
      </div>
      <div className="cdl-bar">
        <span>CDL Sat: {state.cdlSat.toFixed(2)}</span>
        <input
          type="range"
          min={0}
          max={2}
          step={0.05}
          value={state.cdlSat}
          onChange={(e) => setState({ ...state, cdlSat: Number(e.target.value) })}
        />
        <button
          type="button"
          onClick={() =>
            setState({
              lift: [0, 0, 0],
              gamma: [0, 0, 0],
              gain: [1, 1, 1],
              cdlSlope: [1, 1, 1],
              cdlSat: 1,
              logProfile: "linear",
            })
          }
        >
          Reset Wheels
        </button>
      </div>
    </section>
  );
};
