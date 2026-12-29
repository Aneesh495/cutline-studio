import React, { useMemo, useState } from "react";
import type { Track } from "../types";

interface SubtitlesAndCaptionsPanelProps {
  tracks: Track[];
  currentFrame: number;
  fps: number;
  onJumpFrame: (f: number) => void;
}

export const SubtitlesAndCaptionsPanel: React.FC<SubtitlesAndCaptionsPanelProps> = ({
  tracks,
  currentFrame,
  fps,
  onJumpFrame,
}) => {
  const [fontScale, setFontScale] = useState<number>(2);
  const [bottomMarginPct, setBottomMarginPct] = useState<number>(8);
  const [previewLine, setPreviewLine] = useState<string>(
    "Color-managed caption burn-in preview with Safe Title margin"
  );

  const allCues = useMemo(() => {
    const out: Array<{
      id: string;
      startSec: number;
      endSec: number;
      text: string;
      track: string;
    }> = [];
    for (const tr of tracks) {
      for (const cue of tr.subtitle_cues) {
        out.push({
          id: cue.id,
          startSec: cue.start.num / (cue.start.den || 1),
          endSec: cue.end.num / (cue.end.den || 1),
          text: cue.text,
          track: tr.name,
        });
      }
    }
    return out;
  }, [tracks]);

  const currentSec = currentFrame / Math.max(1, fps);

  return (
    <section className="panel subtitles-panel" aria-label="Subtitles & Burn-In Typography">
      <div className="panel-header">
        <span>SUBTITLES & BURN-IN TYPOGRAPHY</span>
        <span className="muted-tag">{allCues.length} Cues in Timeline</span>
      </div>

      <div className="subtitle-controls">
        <label className="slider-row">
          <span>Glyph Scale ({fontScale}x)</span>
          <input
            type="range"
            min={1}
            max={4}
            step={1}
            value={fontScale}
            onChange={(e) => setFontScale(parseInt(e.target.value, 10))}
          />
        </label>
        <label className="slider-row">
          <span>Title-Safe Bottom Margin ({bottomMarginPct}%)</span>
          <input
            type="range"
            min={4}
            max={20}
            step={1}
            value={bottomMarginPct}
            onChange={(e) => setBottomMarginPct(parseInt(e.target.value, 10))}
          />
        </label>
      </div>

      <div className="subtitle-safe-preview">
        <div
          className="subtitle-pill"
          style={{
            fontSize: `${10 + fontScale * 2}px`,
            marginBottom: `${bottomMarginPct * 1.2}px`,
          }}
        >
          {previewLine}
        </div>
      </div>

      <input
        type="text"
        value={previewLine}
        onChange={(e) => setPreviewLine(e.target.value)}
        aria-label="Preview caption line"
      />

      <ul className="compact-list">
        {allCues.length === 0 ? (
          <li>No active subtitle cues parsed yet (import SRT/VTT/ASS via conform tools).</li>
        ) : (
          allCues.map((c) => {
            const active = currentSec >= c.startSec && currentSec <= c.endSec;
            return (
              <li
                key={c.id}
                className={active ? "active-cue" : ""}
                onClick={() => onJumpFrame(Math.round(c.startSec * fps))}
                style={{ cursor: "pointer" }}
              >
                <code>
                  {c.startSec.toFixed(2)}s - {c.endSec.toFixed(2)}s
                </code>{" "}
                [{c.track}] {c.text}
              </li>
            );
          })
        )}
      </ul>
    </section>
  );
};
