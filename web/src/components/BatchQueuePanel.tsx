import React, { useEffect, useState } from "react";
import { fetchPresetCatalog } from "../api";
import type { PresetCatalogItem } from "../types";

export const BatchQueuePanel: React.FC = () => {
  const [presets, setPresets] = useState<PresetCatalogItem[]>([]);
  const [targetBitrateMbps, setTargetBitrateMbps] = useState<number>(18);
  const [durationSec, setDurationSec] = useState<number>(600);

  useEffect(() => {
    fetchPresetCatalog()
      .then((res) => setPresets(res.catalog.presets))
      .catch(() => {});
  }, []);

  const estMegabytes = ((targetBitrateMbps * durationSec) / 8).toFixed(1);

  return (
    <section className="panel batch-queue-panel" aria-label="Render Queue & Look Catalog">
      <div className="panel-header">
        <span>BUILT-IN LOOK CATALOG & EXPORT BUDGETER</span>
        <span className="muted-tag">Est. Output: {estMegabytes} MB</span>
      </div>

      <div className="preset-cards">
        {presets.map((p) => (
          <div key={p.name} className="preset-card">
            <div className="preset-title">{p.name}</div>
            <div className="preset-desc">{p.description}</div>
            <div className="preset-meta">
              EV {p.exposure_ev >= 0 ? "+" : ""}
              {p.exposure_ev.toFixed(2)} | Contrast {p.contrast.toFixed(2)} | {Math.round(p.temperature_kelvin)}K
            </div>
          </div>
        ))}
      </div>

      <div className="budget-sliders">
        <label className="slider-row">
          <span>Target Video Bitrate ({targetBitrateMbps} Mbps)</span>
          <input
            type="range"
            min={4}
            max={80}
            step={2}
            value={targetBitrateMbps}
            onChange={(e) => setTargetBitrateMbps(parseInt(e.target.value, 10))}
          />
        </label>
        <label className="slider-row">
          <span>Sequence Duration ({durationSec}s)</span>
          <input
            type="range"
            min={10}
            max={1800}
            step={10}
            value={durationSec}
            onChange={(e) => setDurationSec(parseInt(e.target.value, 10))}
          />
        </label>
      </div>
    </section>
  );
};
