import React, { useState } from "react";
import type { EffectRackState } from "../types";

const INITIAL_EFFECTS: EffectRackState = {
  bloomThreshold: 0.72,
  bloomRadiusPx: 6,
  bloomIntensity: 0.55,
  crtScanlines: 0.3,
  crtChromaBleed: 2.0,
  kaleidoscopeSectors: 6,
  kaleidoscopeZoom: 1.0,
  keyTolerance: 0.14,
  matteFeatherPx: 2,
  matteChokePx: -1,
  zoneEqEv: [0.2, 0.1, 0.0, 0.0, 0.0, -0.1, -0.2, 0.0],
};

const ZONE_LABELS = ["Z1 -4EV", "Z2 -3EV", "Z3 -2EV", "Z4 -1EV", "Z5 0EV", "Z6 +1EV", "Z7 +2EV", "Z8 +3EV"];

export const EffectsRackPanel: React.FC = () => {
  const [rack, setRack] = useState<EffectRackState>(INITIAL_EFFECTS);
  const [activeGroup, setActiveGroup] = useState<"optics" | "keying" | "zone_eq">("optics");

  const updateZone = (idx: number, val: number) => {
    setRack((prev) => {
      const next = [...prev.zoneEqEv];
      next[idx] = val;
      return { ...prev, zoneEqEv: next };
    });
  };

  return (
    <section className="panel effects-rack-panel" aria-label="FX & Matte Finishing Rack">
      <div className="panel-header">
        <span>FX & MATTE FINISHING RACK</span>
        <div className="tool-group">
          <button
            type="button"
            className={activeGroup === "optics" ? "active" : ""}
            onClick={() => setActiveGroup("optics")}
          >
            Bloom & CRT
          </button>
          <button
            type="button"
            className={activeGroup === "keying" ? "active" : ""}
            onClick={() => setActiveGroup("keying")}
          >
            Chroma Matte
          </button>
          <button
            type="button"
            className={activeGroup === "zone_eq" ? "active" : ""}
            onClick={() => setActiveGroup("zone_eq")}
          >
            8-Zone Tone EQ
          </button>
        </div>
      </div>

      {activeGroup === "optics" && (
        <div className="inspector-grid">
          <label className="slider-row">
            <span>Bloom Threshold ({rack.bloomThreshold.toFixed(2)})</span>
            <input
              type="range"
              min={0.1}
              max={1.5}
              step={0.02}
              value={rack.bloomThreshold}
              onChange={(e) => setRack({ ...rack, bloomThreshold: parseFloat(e.target.value) })}
            />
          </label>
          <label className="slider-row">
            <span>Bloom Intensity ({rack.bloomIntensity.toFixed(2)})</span>
            <input
              type="range"
              min={0}
              max={2.0}
              step={0.05}
              value={rack.bloomIntensity}
              onChange={(e) => setRack({ ...rack, bloomIntensity: parseFloat(e.target.value) })}
            />
          </label>
          <label className="slider-row">
            <span>CRT Scanlines ({Math.round(rack.crtScanlines * 100)}%)</span>
            <input
              type="range"
              min={0}
              max={0.85}
              step={0.05}
              value={rack.crtScanlines}
              onChange={(e) => setRack({ ...rack, crtScanlines: parseFloat(e.target.value) })}
            />
          </label>
          <label className="slider-row">
            <span>Chroma Bleed ({rack.crtChromaBleed.toFixed(1)} px)</span>
            <input
              type="range"
              min={0}
              max={8}
              step={0.5}
              value={rack.crtChromaBleed}
              onChange={(e) => setRack({ ...rack, crtChromaBleed: parseFloat(e.target.value) })}
            />
          </label>
          <label className="slider-row">
            <span>Kaleidoscope Sectors ({rack.kaleidoscopeSectors})</span>
            <input
              type="range"
              min={2}
              max={16}
              step={1}
              value={rack.kaleidoscopeSectors}
              onChange={(e) => setRack({ ...rack, kaleidoscopeSectors: parseInt(e.target.value, 10) })}
            />
          </label>
        </div>
      )}

      {activeGroup === "keying" && (
        <div className="inspector-grid">
          <label className="slider-row">
            <span>Chroma Key Tolerance ({rack.keyTolerance.toFixed(2)})</span>
            <input
              type="range"
              min={0.02}
              max={0.6}
              step={0.01}
              value={rack.keyTolerance}
              onChange={(e) => setRack({ ...rack, keyTolerance: parseFloat(e.target.value) })}
            />
          </label>
          <label className="slider-row">
            <span>Matte Choke ({rack.matteChokePx} px)</span>
            <input
              type="range"
              min={-6}
              max={6}
              step={1}
              value={rack.matteChokePx}
              onChange={(e) => setRack({ ...rack, matteChokePx: parseInt(e.target.value, 10) })}
            />
          </label>
          <label className="slider-row">
            <span>Edge Feather ({rack.matteFeatherPx} px)</span>
            <input
              type="range"
              min={0}
              max={12}
              step={1}
              value={rack.matteFeatherPx}
              onChange={(e) => setRack({ ...rack, matteFeatherPx: parseInt(e.target.value, 10) })}
            />
          </label>
        </div>
      )}

      {activeGroup === "zone_eq" && (
        <div className="zone-eq-grid">
          {rack.zoneEqEv.map((ev, idx) => (
            <label key={ZONE_LABELS[idx]} className="slider-row">
              <span>
                {ZONE_LABELS[idx]} ({ev >= 0 ? "+" : ""}
                {ev.toFixed(2)} EV)
              </span>
              <input
                type="range"
                min={-2.0}
                max={2.0}
                step={0.05}
                value={ev}
                onChange={(e) => updateZone(idx, parseFloat(e.target.value))}
              />
            </label>
          ))}
        </div>
      )}

      <div className="rack-footer">
        <button type="button" onClick={() => setRack(INITIAL_EFFECTS)}>
          Reset FX Defaults
        </button>
        <span className="muted-tag">WGSL Shader Parity Ready</span>
      </div>
    </section>
  );
};
