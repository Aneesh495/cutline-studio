import React, { useEffect, useRef } from "react";
import type { AudioMeterReport, ScopesReport } from "../types";

interface Props {
  scopes: ScopesReport | null;
  meters: AudioMeterReport | null;
}

export const ScopesPanel: React.FC<Props> = ({ scopes, meters }) => {
  const wfRef = useRef<HTMLCanvasElement | null>(null);
  const histRef = useRef<HTMLCanvasElement | null>(null);
  const vecRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    if (!scopes) return;

    // 1. Luma Waveform
    const wfCanvas = wfRef.current;
    if (wfCanvas) {
      const ctx = wfCanvas.getContext("2d");
      if (ctx) {
        const w = wfCanvas.width;
        const h = wfCanvas.height;
        ctx.fillStyle = "#0b0e14";
        ctx.fillRect(0, 0, w, h);
        const cols = scopes.waveform_cols;
        const rows = scopes.waveform_rows;
        const cw = w / cols;
        const ch = h / rows;
        for (let r = 0; r < rows; r++) {
          for (let c = 0; c < cols; c++) {
            const v = scopes.luma_waveform[r * cols + c] ?? 0;
            if (v > 0.01) {
              const alpha = Math.min(1, Math.sqrt(v));
              ctx.fillStyle = `rgba(94, 234, 212, ${alpha})`;
              ctx.fillRect(c * cw, r * ch, Math.ceil(cw), Math.ceil(ch));
            }
          }
        }
      }
    }

    // 2. RGB Histogram
    const hCanvas = histRef.current;
    if (hCanvas) {
      const ctx = hCanvas.getContext("2d");
      if (ctx) {
        const w = hCanvas.width;
        const h = hCanvas.height;
        ctx.fillStyle = "#0b0e14";
        ctx.fillRect(0, 0, w, h);
        const maxBin = Math.max(
          1,
          ...scopes.hist_r,
          ...scopes.hist_g,
          ...scopes.hist_b
        );
        const drawChan = (bins: number[], color: string) => {
          ctx.strokeStyle = color;
          ctx.lineWidth = 1.25;
          ctx.beginPath();
          for (let i = 0; i < 256; i++) {
            const x = (i / 255) * w;
            const y = h - (bins[i] / maxBin) * (h - 6);
            if (i === 0) ctx.moveTo(x, y);
            else ctx.lineTo(x, y);
          }
          ctx.stroke();
        };
        drawChan(scopes.hist_r, "rgba(248, 113, 113, 0.85)");
        drawChan(scopes.hist_g, "rgba(74, 222, 128, 0.85)");
        drawChan(scopes.hist_b, "rgba(96, 165, 250, 0.85)");
      }
    }

    // 3. Vectorscope
    const vCanvas = vecRef.current;
    if (vCanvas) {
      const ctx = vCanvas.getContext("2d");
      if (ctx) {
        const w = vCanvas.width;
        const h = vCanvas.height;
        ctx.fillStyle = "#0b0e14";
        ctx.fillRect(0, 0, w, h);
        ctx.strokeStyle = "#263042";
        ctx.beginPath();
        ctx.arc(w / 2, h / 2, w * 0.42, 0, Math.PI * 2);
        ctx.stroke();
        const sz = scopes.vectorscope_size;
        const cw = w / sz;
        const ch = h / sz;
        for (let r = 0; r < sz; r++) {
          for (let c = 0; c < sz; c++) {
            const v = scopes.vectorscope[r * sz + c] ?? 0;
            if (v > 0.01) {
              ctx.fillStyle = `rgba(250, 204, 21, ${Math.min(1, Math.sqrt(v))})`;
              ctx.fillRect(c * cw, r * ch, Math.ceil(cw), Math.ceil(ch));
            }
          }
        }
      }
    }
  }, [scopes]);

  return (
    <section className="panel scopes-panel" aria-label="Video Scopes and Audio Meters">
      <div className="panel-header">
        <span>SCOPES &amp; METERS</span>
        {scopes && (
          <span className="muted-tag">
            Mean {(scopes.mean_luma * 100).toFixed(1)}% / Peak {(scopes.peak_luma * 100).toFixed(1)}%
          </span>
        )}
      </div>
      <div className="scopes-grid">
        <div className="scope-card">
          <div className="scope-label">Luma Waveform</div>
          <canvas ref={wfRef} width={180} height={110} aria-label="Luma Waveform" />
        </div>
        <div className="scope-card">
          <div className="scope-label">RGB Histogram</div>
          <canvas ref={histRef} width={180} height={110} aria-label="RGB Histogram" />
        </div>
        <div className="scope-card">
          <div className="scope-label">Cb/Cr Vectorscope</div>
          <canvas ref={vecRef} width={110} height={110} aria-label="Vectorscope" />
        </div>
      </div>
      {meters && (
        <div className="audio-meters">
          <div className="meter-row">
            <span>Integrated: {meters.integrated_lufs.toFixed(1)} LUFS</span>
            <span>{meters.sample_rate_hz} Hz ({meters.channel_order.join("/")})</span>
          </div>
          {meters.channel_order.map((ch, idx) => {
            const db = meters.peak_dbfs[idx] ?? -120;
            const pct = Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
            return (
              <div className="meter-bar-wrap" key={ch}>
                <span className="meter-ch">{ch}</span>
                <div className="meter-track" role="meter" aria-valuenow={db} aria-valuemin={-60} aria-valuemax={0}>
                  <div className="meter-fill" style={{ width: `${pct}%` }} />
                </div>
                <span className="meter-db">{db.toFixed(1)} dB</span>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
};
