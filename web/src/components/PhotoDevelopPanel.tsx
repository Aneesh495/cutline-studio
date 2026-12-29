import React, { useState } from "react";

interface Props {
  onApplyLocalMask?: (mask: {
    centerX: number;
    centerY: number;
    radius: number;
    exposure: number;
    denoise: number;
    lensVignette: number;
  }) => void;
}

export const PhotoDevelopPanel: React.FC<Props> = ({ onApplyLocalMask }) => {
  const [centerX, setCenterX] = useState(0.5);
  const [centerY, setCenterY] = useState(0.5);
  const [radius, setRadius] = useState(0.35);
  const [exposure, setExposure] = useState(0.25);
  const [denoise, setDenoise] = useState(0.2);
  const [lensVignette, setLensVignette] = useState(0.15);

  const triggerUpdate = (patch: Partial<{
    centerX: number;
    centerY: number;
    radius: number;
    exposure: number;
    denoise: number;
    lensVignette: number;
  }>) => {
    const next = {
      centerX,
      centerY,
      radius,
      exposure,
      denoise,
      lensVignette,
      ...patch,
    };
    setCenterX(next.centerX);
    setCenterY(next.centerY);
    setRadius(next.radius);
    setExposure(next.exposure);
    setDenoise(next.denoise);
    setLensVignette(next.lensVignette);
    onApplyLocalMask?.(next);
  };

  return (
    <section className="panel" aria-label="Photo Develop Optics and Local Masks">
      <div className="panel-header">
        <span>PHOTO DEVELOP, OPTICS &amp; LOCAL MASK</span>
        <span className="muted-tag">Radial / Heal / Denoise</span>
      </div>
      <div className="inspector-body">
        <label className="slider-row">
          <span>Bilateral Luma Denoise: {(denoise * 100).toFixed(0)}%</span>
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={denoise}
            onChange={(e) => triggerUpdate({ denoise: Number(e.target.value) })}
          />
        </label>
        <label className="slider-row">
          <span>Lens Vignette Compensation: {lensVignette.toFixed(2)}</span>
          <input
            type="range"
            min={-0.6}
            max={0.8}
            step={0.05}
            value={lensVignette}
            onChange={(e) => triggerUpdate({ lensVignette: Number(e.target.value) })}
          />
        </label>
        <label className="slider-row">
          <span>Local Radial Mask Radius: {(radius * 100).toFixed(0)}%</span>
          <input
            type="range"
            min={0.05}
            max={0.85}
            step={0.05}
            value={radius}
            onChange={(e) => triggerUpdate({ radius: Number(e.target.value) })}
          />
        </label>
        <label className="slider-row">
          <span>Local Mask Exposure (EV): {exposure.toFixed(2)}</span>
          <input
            type="range"
            min={-2}
            max={2}
            step={0.1}
            value={exposure}
            onChange={(e) => triggerUpdate({ exposure: Number(e.target.value) })}
          />
        </label>
      </div>
    </section>
  );
};
