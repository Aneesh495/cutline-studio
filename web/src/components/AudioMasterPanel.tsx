import React, { useState } from "react";
import type { AudioMeterReport } from "../types";
import { computePanGains, loudnessMakeupDb } from "../utils/audioMath";

interface AudioMasterPanelProps {
  meters: AudioMeterReport | null;
}

export const AudioMasterPanel: React.FC<AudioMasterPanelProps> = ({ meters }) => {
  const [targetLufs, setTargetLufs] = useState<number>(-14);
  const [duckDb, setDuckDb] = useState<number>(-8);
  const [eqLowDb, setEqLowDb] = useState<number>(1.5);
  const [eqMidDb, setEqMidDb] = useState<number>(0.5);
  const [eqAirDb, setEqAirDb] = useState<number>(2.0);
  const [stereoPan, setStereoPan] = useState<number>(0.0);

  const curveY = (db: number) => 55 - db * 4.5;
  const eqPath = `M 15 ${curveY(0)} Q 70 ${curveY(eqLowDb)} 135 ${curveY(eqMidDb)} T 280 ${curveY(eqAirDb)}`;
  const makeup = loudnessMakeupDb(meters?.integrated_lufs ?? -18, targetLufs);
  const [gainL, gainR] = computePanGains(stereoPan);

  return (
    <section className="panel audio-master-panel" aria-label="Broadcast Mastering EQ & Sidechain">
      <div className="panel-header">
        <span>BROADCAST MASTERING EQ & STEM DUCKING</span>
        <span className="muted-tag">
          Current: {meters ? `${meters.integrated_lufs.toFixed(1)} LUFS` : "-- LUFS"} (Makeup:{" "}
          {makeup.gainDb >= 0 ? "+" : ""}
          {makeup.gainDb.toFixed(1)} dB | L/R {gainL.toFixed(2)}/{gainR.toFixed(2)})
        </span>
      </div>

      <svg viewBox="0 0 300 100" className="spline-svg" role="img" aria-label="Master EQ response">
        <rect x="0" y="0" width="300" height="100" fill="#090d13" />
        <line x1="0" y1="55" x2="300" y2="55" stroke="#243044" />
        <path d={eqPath} fill="none" stroke="#42d392" strokeWidth="2.4" />
      </svg>

      <div className="zone-eq-grid">
        <label className="slider-row">
          <span>Target Integrated Loudness ({targetLufs} LUFS)</span>
          <input
            type="range"
            min={-24}
            max={-9}
            step={1}
            value={targetLufs}
            onChange={(e) => setTargetLufs(parseInt(e.target.value, 10))}
          />
        </label>
        <label className="slider-row">
          <span>Dialogue Sidechain Duck ({duckDb} dB)</span>
          <input
            type="range"
            min={-18}
            max={0}
            step={1}
            value={duckDb}
            onChange={(e) => setDuckDb(parseInt(e.target.value, 10))}
          />
        </label>
        <label className="slider-row">
          <span>Low Shelf 120Hz ({eqLowDb >= 0 ? "+" : ""}{eqLowDb.toFixed(1)} dB)</span>
          <input
            type="range"
            min={-6}
            max={6}
            step={0.5}
            value={eqLowDb}
            onChange={(e) => setEqLowDb(parseFloat(e.target.value))}
          />
        </label>
        <label className="slider-row">
          <span>Air Shelf 9.5kHz ({eqAirDb >= 0 ? "+" : ""}{eqAirDb.toFixed(1)} dB)</span>
          <input
            type="range"
            min={-6}
            max={6}
            step={0.5}
            value={eqAirDb}
            onChange={(e) => setEqAirDb(parseFloat(e.target.value))}
          />
        </label>
        <label className="slider-row">
          <span>Presence 2.4kHz ({eqMidDb >= 0 ? "+" : ""}{eqMidDb.toFixed(1)} dB)</span>
          <input
            type="range"
            min={-6}
            max={6}
            step={0.5}
            value={eqMidDb}
            onChange={(e) => setEqMidDb(parseFloat(e.target.value))}
          />
        </label>
        <label className="slider-row">
          <span>Bus Stereo Pan ({stereoPan.toFixed(2)})</span>
          <input
            type="range"
            min={-1}
            max={1}
            step={0.05}
            value={stereoPan}
            onChange={(e) => setStereoPan(parseFloat(e.target.value))}
          />
        </label>
      </div>
    </section>
  );
};
