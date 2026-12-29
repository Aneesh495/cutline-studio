import React from "react";
import { CurveEditor } from "./CurveEditor";
import type { Clip, PhotoEditStack, PhotoPreset, SplineCurve } from "../types";

interface Props {
  selectedClip: Clip | null;
  presets: PhotoPreset[];
  onUpdatePhotoStack: (stack: PhotoEditStack) => void;
  onApplyPreset: (idx: number) => void;
}

export const InspectorPanel: React.FC<Props> = ({
  selectedClip,
  presets,
  onUpdatePhotoStack,
  onApplyPreset,
}) => {
  if (!selectedClip) {
    return (
      <aside className="panel inspector-panel" aria-label="Color and Photo Inspector">
        <div className="panel-header">COLOR &amp; PHOTO INSPECTOR</div>
        <p className="empty-hint">Select a clip on the timeline to adjust exposure, white balance, curves, and crop.</p>
      </aside>
    );
  }

  const stack = selectedClip.photo_stack;
  const update = (patch: Partial<PhotoEditStack>) => {
    onUpdatePhotoStack({ ...stack, ...patch });
  };

  return (
    <aside className="panel inspector-panel" aria-label="Color and Photo Inspector">
      <div className="panel-header">
        <span>INSPECTOR</span>
        <span className="muted-tag">{selectedClip.name}</span>
      </div>

      <div className="inspector-body">
        <label className="slider-row">
          <span>Exposure (EV): {stack.exposure_ev.toFixed(2)}</span>
          <input
            type="range"
            min={-3}
            max={3}
            step={0.05}
            value={stack.exposure_ev}
            onChange={(e) => update({ exposure_ev: Number(e.target.value) })}
          />
        </label>

        <label className="slider-row">
          <span>Temp (K): {Math.round(stack.temperature_kelvin)}</span>
          <input
            type="range"
            min={2500}
            max={11000}
            step={100}
            value={stack.temperature_kelvin}
            onChange={(e) => update({ temperature_kelvin: Number(e.target.value) })}
          />
        </label>

        <label className="slider-row">
          <span>Contrast: {stack.contrast.toFixed(2)}</span>
          <input
            type="range"
            min={-0.8}
            max={1.2}
            step={0.05}
            value={stack.contrast}
            onChange={(e) => update({ contrast: Number(e.target.value) })}
          />
        </label>

        <label className="slider-row">
          <span>Saturation: {stack.saturation.toFixed(2)}</span>
          <input
            type="range"
            min={0}
            max={2}
            step={0.05}
            value={stack.saturation}
            onChange={(e) => update({ saturation: Number(e.target.value) })}
          />
        </label>

        <label className="slider-row">
          <span>Crop Width: {(stack.crop.width * 100).toFixed(0)}%</span>
          <input
            type="range"
            min={0.25}
            max={1.0}
            step={0.05}
            value={stack.crop.width}
            onChange={(e) =>
              update({
                crop: { ...stack.crop, width: Number(e.target.value) },
              })
            }
          />
        </label>

        <div className="sub-section">
          <div className="sub-title">Tone Curve (Master)</div>
          <CurveEditor
            curve={stack.curves.master}
            onChange={(next: SplineCurve) =>
              update({ curves: { ...stack.curves, master: next } })
            }
          />
        </div>

        {presets.length > 0 && (
          <div className="sub-section">
            <div className="sub-title">Batch Presets</div>
            {presets.map((p, idx) => (
              <button
                type="button"
                key={p.name}
                className="preset-btn"
                onClick={() => onApplyPreset(idx)}
              >
                Apply &ldquo;{p.name}&rdquo; to Batch
              </button>
            ))}
          </div>
        )}

        <div className="sub-section shortcuts-box">
          <div className="sub-title">Keyboard Shortcuts</div>
          <div><code>Space</code> Play/Pause | <code>J/K/L</code> Shuttle</div>
          <div><code>Left/Right</code> Frame Step | <code>B</code> Razor | <code>M</code> Marker</div>
          <div><code>Ctrl/Cmd+Z</code> Undo | <code>Ctrl/Cmd+Shift+Z</code> Redo</div>
        </div>
      </div>
    </aside>
  );
};
