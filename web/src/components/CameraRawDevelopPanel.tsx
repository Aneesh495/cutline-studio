import React, { useState } from "react";

interface CameraRawDevelopPanelProps {
  onStatus?: (msg: string) => void;
}

export const CameraRawDevelopPanel: React.FC<CameraRawDevelopPanelProps> = ({ onStatus }) => {
  const [logProfile, setLogProfile] = useState<string>("Sony S-Log3");
  const [printerR, setPrinterR] = useState<number>(0);
  const [printerG, setPrinterG] = useState<number>(0);
  const [printerB, setPrinterB] = useState<number>(0);
  const [clarity, setClarity] = useState<number>(0.25);
  const [halation, setHalation] = useState<number>(0.2);
  const [vignette, setVignette] = useState<number>(-0.25);
  const [grain, setGrain] = useState<number>(0.04);

  return (
    <section className="panel raw-develop-panel" aria-label="Camera Log, Printer Lights & Grain">
      <div className="panel-header">
        <span>CAMERA LOG, PRINTER LIGHTS & FILM TEXTURE</span>
        <button
          type="button"
          onClick={() => {
            setPrinterR(0);
            setPrinterG(0);
            setPrinterB(0);
            setClarity(0);
            setHalation(0);
            setVignette(0);
            setGrain(0);
            onStatus?.("Reset camera raw & film density parameters");
          }}
        >
          Reset Neutral
        </button>
      </div>

      <div className="conform-columns">
        <label className="slider-row">
          <span>Input Camera Log Profile</span>
          <select value={logProfile} onChange={(e) => setLogProfile(e.target.value)}>
            <option>Sony S-Log3</option>
            <option>ARRI LogC3</option>
            <option>Panasonic V-Log</option>
            <option>RED Log3G10</option>
          </select>
        </label>
        <label className="slider-row">
          <span>Red Printer Points ({printerR >= 0 ? "+" : ""}{printerR})</span>
          <input
            type="range"
            min={-12}
            max={12}
            step={1}
            value={printerR}
            onChange={(e) => setPrinterR(parseInt(e.target.value, 10))}
          />
        </label>
        <label className="slider-row">
          <span>Green Printer Points ({printerG >= 0 ? "+" : ""}{printerG})</span>
          <input
            type="range"
            min={-12}
            max={12}
            step={1}
            value={printerG}
            onChange={(e) => setPrinterG(parseInt(e.target.value, 10))}
          />
        </label>
        <label className="slider-row">
          <span>Blue Printer Points ({printerB >= 0 ? "+" : ""}{printerB})</span>
          <input
            type="range"
            min={-12}
            max={12}
            step={1}
            value={printerB}
            onChange={(e) => setPrinterB(parseInt(e.target.value, 10))}
          />
        </label>
        <label className="slider-row">
          <span>Midtone Clarity ({clarity.toFixed(2)})</span>
          <input
            type="range"
            min={-1}
            max={1}
            step={0.05}
            value={clarity}
            onChange={(e) => setClarity(parseFloat(e.target.value))}
          />
        </label>
        <label className="slider-row">
          <span>Film Red Halation ({Math.round(halation * 100)}%)</span>
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={halation}
            onChange={(e) => setHalation(parseFloat(e.target.value))}
          />
        </label>
        <label className="slider-row">
          <span>Optical Vignette ({vignette.toFixed(2)})</span>
          <input
            type="range"
            min={-0.9}
            max={0.5}
            step={0.05}
            value={vignette}
            onChange={(e) => setVignette(parseFloat(e.target.value))}
          />
        </label>
        <label className="slider-row">
          <span>ISO Film Grain ({(grain * 100).toFixed(1)}%)</span>
          <input
            type="range"
            min={0}
            max={0.2}
            step={0.01}
            value={grain}
            onChange={(e) => setGrain(parseFloat(e.target.value))}
          />
        </label>
      </div>
    </section>
  );
};
