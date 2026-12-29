import React, { useState } from "react";
import { fetchMediaDiagnostics } from "../api";
import type { MediaEntry } from "../types";

interface ProxyAndRelinkPanelProps {
  media: MediaEntry[];
}

export const ProxyAndRelinkPanel: React.FC<ProxyAndRelinkPanelProps> = ({ media }) => {
  const [scaleTier, setScaleTier] = useState<"Quarter" | "Half" | "Fixed720p">("Half");
  const [quotaMb, setQuotaMb] = useState<number>(2048);
  const [probeSummary, setProbeSummary] = useState<string>("");

  return (
    <section className="panel proxy-relink-panel" aria-label="Proxy Cache & Hash Diagnostics">
      <div className="panel-header">
        <span>PROXY QUOTA & INTEGRITY INSPECTOR</span>
        <button
          type="button"
          onClick={async () => {
            const res = await fetchMediaDiagnostics();
            setProbeSummary(JSON.stringify(res.diagnostics, null, 2).slice(0, 700));
          }}
        >
          Run Container Probe
        </button>
      </div>

      <div className="conform-columns">
        <label className="slider-row">
          <span>Proxy Resolution Tier</span>
          <select
            value={scaleTier}
            onChange={(e) => setScaleTier(e.target.value as "Quarter" | "Half" | "Fixed720p")}
          >
            <option value="Quarter">Quarter Resolution (1/4x)</option>
            <option value="Half">Half Resolution (1/2x)</option>
            <option value="Fixed720p">720p Uniform Mezanine</option>
          </select>
        </label>
        <label className="slider-row">
          <span>LRU Cache Quota ({quotaMb} MB)</span>
          <input
            type="range"
            min={256}
            max={8192}
            step={256}
            value={quotaMb}
            onChange={(e) => setQuotaMb(parseInt(e.target.value, 10))}
          />
        </label>
      </div>

      <ul className="compact-list">
        {media.map((m) => (
          <li key={m.id}>
            <strong>{m.name}</strong> | {m.is_online ? "ONLINE" : "OFFLINE"} | SHA256{" "}
            <code>{m.sha256.slice(0, 12)}...</code>
          </li>
        ))}
      </ul>

      {probeSummary && <pre className="code-preview">{probeSummary}</pre>}
    </section>
  );
};
