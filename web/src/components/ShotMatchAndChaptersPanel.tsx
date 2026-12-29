import React, { useCallback, useEffect, useState } from "react";
import { fetchChapters, fetchDeliveryLadder, fetchPaletteSwatches } from "../api";

interface Swatch {
  hex: string;
  weight: number;
}

interface ChapterItem {
  index: number;
  formatted_hms: string;
  label: string;
  timestamp_sec: number;
}

interface LadderRung {
  preset: string;
  width: number;
  height: number;
  target_video_kbps: number;
  estimated_bytes: number;
}

interface ShotMatchAndChaptersPanelProps {
  currentFrame: number;
  fps: number;
  onJumpFrame: (f: number) => void;
}

export const ShotMatchAndChaptersPanel: React.FC<ShotMatchAndChaptersPanelProps> = ({
  currentFrame,
  fps,
  onJumpFrame,
}) => {
  const [swatches, setSwatches] = useState<Swatch[]>([]);
  const [chapters, setChapters] = useState<ChapterItem[]>([]);
  const [youtubeText, setYoutubeText] = useState<string>("");
  const [ladder, setLadder] = useState<LadderRung[]>([]);

  const refreshAll = useCallback(async () => {
    try {
      const [ch, lad, pal] = await Promise.all([
        fetchChapters(),
        fetchDeliveryLadder(),
        fetchPaletteSwatches(currentFrame),
      ]);
      setChapters(ch.data.chapters);
      setYoutubeText(ch.data.youtube);
      setLadder(lad.data.ladder.rungs);
      setSwatches(pal.palette.swatches);
    } catch {
      // Ignore transient initial load errors
    }
  }, [currentFrame]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  return (
    <section className="panel chapters-palette-panel" aria-label="Chapters, Palette & Delivery">
      <div className="panel-header">
        <span>PALETTE SWATCHES, CHAPTERS & LADDER</span>
        <button type="button" onClick={() => void refreshAll()}>
          Refresh Analysis
        </button>
      </div>

      <div className="swatch-row">
        {swatches.map((sw) => (
          <div key={sw.hex} className="swatch-chip" title={`${sw.hex} (${Math.round(sw.weight * 100)}%)`}>
            <span className="swatch-color" style={{ backgroundColor: sw.hex }} />
            <span>{sw.hex}</span>
            <span className="muted-tag">{Math.round(sw.weight * 100)}%</span>
          </div>
        ))}
      </div>

      <div className="conform-columns">
        <div className="conform-box">
          <div className="preset-title">Timeline Chapters ({chapters.length})</div>
          <ul className="compact-list">
            {chapters.map((c) => (
              <li
                key={c.index}
                style={{ cursor: "pointer" }}
                onClick={() => onJumpFrame(Math.round(c.timestamp_sec * fps))}
              >
                <code>{c.formatted_hms}</code> {c.label}
              </li>
            ))}
          </ul>
          {youtubeText && <pre className="code-preview">{youtubeText}</pre>}
        </div>

        <div className="conform-box">
          <div className="preset-title">Delivery Bitrate Ladder</div>
          <ul className="compact-list">
            {ladder.map((r) => (
              <li key={r.preset}>
                <strong>{r.preset}</strong>: {r.width}x{r.height} @ {r.target_video_kbps} kbps (~
                {(r.estimated_bytes / 1024).toFixed(1)} KB)
              </li>
            ))}
          </ul>
        </div>
      </div>
    </section>
  );
};
