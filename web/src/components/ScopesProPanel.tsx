import React, { useEffect, useRef, useState } from "react";
import type { ScopesReport } from "../types";

interface ScopesProPanelProps {
  scopes: ScopesReport | null;
}

type ProScopeMode = "parade" | "cie_gamut" | "zone_hist";

export const ScopesProPanel: React.FC<ScopesProPanelProps> = ({ scopes }) => {
  const [mode, setMode] = useState<ProScopeMode>("parade");
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !scopes) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    ctx.fillStyle = "#0a0d12";
    ctx.fillRect(0, 0, w, h);

    // Background graticule
    ctx.strokeStyle = "rgba(120, 148, 178, 0.2)";
    ctx.lineWidth = 1;
    for (let i = 1; i <= 4; i++) {
      const y = (h * i) / 5;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    }

    if (mode === "parade") {
      const channels: Array<{ data: number[]; color: string; offset: number }> = [
        { data: scopes.hist_r, color: "rgba(255, 86, 86, 0.85)", offset: 0 },
        { data: scopes.hist_g, color: "rgba(86, 224, 136, 0.85)", offset: w / 3 },
        { data: scopes.hist_b, color: "rgba(88, 166, 255, 0.85)", offset: (2 * w) / 3 },
      ];
      const panelW = w / 3;
      for (const ch of channels) {
        const bins = ch.data.length || 1;
        const maxVal = Math.max(...ch.data, 1);
        ctx.strokeStyle = "#1e2633";
        ctx.strokeRect(ch.offset, 0, panelW, h);
        ctx.fillStyle = ch.color;
        const barW = Math.max(1, panelW / bins);
        for (let b = 0; b < bins; b++) {
          const norm = ch.data[b] / maxVal;
          const barH = norm * (h - 16);
          ctx.fillRect(ch.offset + (b / bins) * panelW, h - 8 - barH, barW, barH);
        }
      }
    } else if (mode === "cie_gamut") {
      const pad = 18;
      const toPx = (cx: number, cy: number): [number, number] => [
        pad + (cx / 0.85) * (w - pad * 2),
        h - pad - (cy / 0.9) * (h - pad * 2),
      ];
      const drawTriangle = (pts: [number, number][], stroke: string, label: string) => {
        ctx.strokeStyle = stroke;
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        pts.forEach(([px, py], idx) => {
          const [x, y] = toPx(px, py);
          if (idx === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        });
        ctx.closePath();
        ctx.stroke();
        const [lx, ly] = toPx(pts[0][0], pts[0][1]);
        ctx.fillStyle = stroke;
        ctx.font = "11px ui-monospace, monospace";
        ctx.fillText(label, lx - 28, ly + 12);
      };
      drawTriangle(
        [
          [0.708, 0.292],
          [0.17, 0.797],
          [0.131, 0.046],
        ],
        "rgba(245, 178, 72, 0.75)",
        "Rec.2020"
      );
      drawTriangle(
        [
          [0.68, 0.32],
          [0.265, 0.69],
          [0.15, 0.06],
        ],
        "rgba(98, 210, 255, 0.75)",
        "DCI-P3"
      );
      drawTriangle(
        [
          [0.64, 0.33],
          [0.3, 0.6],
          [0.15, 0.06],
        ],
        "rgba(225, 232, 240, 0.9)",
        "Rec.709"
      );
      const [wx, wy] = toPx(0.3127, 0.329);
      ctx.fillStyle = "#ffffff";
      ctx.beginPath();
      ctx.arc(wx, wy, 3.5, 0, Math.PI * 2);
      ctx.fill();
    } else {
      // 8-zone Exposure Distribution from hist_luma
      const bins = scopes.hist_luma.length || 1;
      const zones = new Array(8).fill(0);
      scopes.hist_luma.forEach((cnt, idx) => {
        const z = Math.min(7, Math.floor((idx / bins) * 8));
        zones[z] += cnt;
      });
      const maxZone = Math.max(...zones, 1);
      const labels = ["Blk", "Shd", "Low", "L-M", "U-M", "Bri", "Hlt", "Wht"];
      const colW = w / 8;
      zones.forEach((val, idx) => {
        const bh = (val / maxZone) * (h - 32);
        const lum = Math.round(35 + idx * 28);
        ctx.fillStyle = `rgb(${lum}, ${Math.min(255, lum + 15)}, ${Math.min(255, lum + 28)})`;
        ctx.fillRect(idx * colW + 6, h - 20 - bh, colW - 12, bh);
        ctx.fillStyle = "#9aa7b8";
        ctx.font = "10px ui-monospace, monospace";
        ctx.fillText(labels[idx], idx * colW + 10, h - 6);
      });
    }
  }, [scopes, mode]);

  return (
    <section className="panel scopes-pro-panel" aria-label="Colorimetry & Pro Scopes">
      <div className="panel-header">
        <span>PRO COLORIMETRY SCOPES</span>
        <div className="tool-group">
          {(
            [
              ["parade", "RGB Parade"],
              ["cie_gamut", "CIE xy Gamut"],
              ["zone_hist", "8-Zone IRE"],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              className={mode === key ? "active" : ""}
              onClick={() => setMode(key)}
            >
              {label}
            </button>
          ))}
        </div>
      </div>
      <canvas ref={canvasRef} width={384} height={180} className="scope-canvas" />
      {scopes && (
        <div className="scope-stats-row">
          <span>Mean: {(scopes.mean_luma * 100).toFixed(1)}%</span>
          <span>Peak: {(scopes.peak_luma * 100).toFixed(1)}%</span>
          <span>Clip Hi: {scopes.clipped_highlights_pct.toFixed(2)}%</span>
          <span>Crush Blk: {scopes.crushed_blacks_pct.toFixed(2)}%</span>
        </div>
      )}
    </section>
  );
};
