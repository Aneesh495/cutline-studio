import React from "react";
import { rationalToSec, type Clip, type Sequence } from "../types";

interface Props {
  sequence: Sequence;
  currentFrame: number;
  fps: number;
  selectedClipId: string | null;
  activeTool: "select" | "razor" | "ripple";
  onSelectTool: (tool: "select" | "razor" | "ripple") => void;
  onSelectClip: (trackId: string, clip: Clip) => void;
  onScrubFrame: (frame: number) => void;
  onRazorAtPlayhead: () => void;
  onAddMarker: () => void;
}

export const TimelinePanel: React.FC<Props> = ({
  sequence,
  currentFrame,
  fps,
  selectedClipId,
  activeTool,
  onSelectTool,
  onSelectClip,
  onScrubFrame,
  onRazorAtPlayhead,
  onAddMarker,
}) => {
  const pxPerSec = 95;
  const playheadSec = currentFrame / Math.max(1, fps);
  const maxDur = Math.max(
    8,
    ...sequence.tracks.flatMap((t) =>
      t.clips.map((c) => rationalToSec(c.timeline_start) + rationalToSec(c.timeline_duration))
    )
  );

  return (
    <section className="panel timeline-panel" aria-label="Multi-Track Editing Timeline">
      <div className="timeline-toolbar">
        <div className="tool-group" role="toolbar" aria-label="Timeline Tools">
          <button
            type="button"
            className={activeTool === "select" ? "active" : ""}
            onClick={() => onSelectTool("select")}
            title="Select Tool (V)"
          >
            Select (V)
          </button>
          <button
            type="button"
            className={activeTool === "razor" ? "active" : ""}
            onClick={() => onSelectTool("razor")}
            title="Razor Blade Tool (B)"
          >
            Razor (B)
          </button>
          <button
            type="button"
            className={activeTool === "ripple" ? "active" : ""}
            onClick={() => onSelectTool("ripple")}
            title="Ripple Trim Tool (R)"
          >
            Ripple (R)
          </button>
          <button type="button" onClick={onRazorAtPlayhead} title="Split Selected Clip at Playhead">
            Split @ Playhead
          </button>
          <button type="button" onClick={onAddMarker} title="Add Marker (M)">
            + Marker (M)
          </button>
        </div>
        <div className="timeline-scrub">
          <label htmlFor="playhead-range">Playhead Frame {currentFrame}</label>
          <input
            id="playhead-range"
            type="range"
            min={0}
            max={Math.round(maxDur * fps)}
            value={currentFrame}
            onChange={(e) => onScrubFrame(Number(e.target.value))}
          />
        </div>
      </div>

      <div className="timeline-scroll">
        <div className="timeline-ruler" style={{ width: `${maxDur * pxPerSec + 160}px` }}>
          {Array.from({ length: Math.ceil(maxDur) + 1 }).map((_, sec) => (
            <div key={sec} className="ruler-tick" style={{ left: `${sec * pxPerSec + 110}px` }}>
              <span>{sec}s</span>
            </div>
          ))}
          {sequence.markers.map((m) => (
            <div
              key={m.id}
              className="marker-pin"
              style={{ left: `${rationalToSec(m.time) * pxPerSec + 110}px` }}
              title={`${m.label}: ${m.note}`}
            >
              ◆ {m.label}
            </div>
          ))}
        </div>

        <div className="tracks-container" style={{ width: `${maxDur * pxPerSec + 160}px` }}>
          <div
            className="playhead-line"
            style={{ left: `${playheadSec * pxPerSec + 110}px` }}
            aria-hidden="true"
          />
          {sequence.tracks.map((track) => (
            <div key={track.id} className={`track-row track-${track.kind}`}>
              <div className="track-header">
                <strong>{track.name}</strong>
                <span className="track-kind">{track.kind.toUpperCase()}</span>
              </div>
              <div className="track-lane">
                {track.clips.map((clip) => {
                  const left = rationalToSec(clip.timeline_start) * pxPerSec;
                  const width = Math.max(24, rationalToSec(clip.timeline_duration) * pxPerSec);
                  const hasSpeedRamp = clip.speed_curve.keyframes.length > 1;
                  const hasJl = clip.jl_audio_offset.num !== 0;
                  return (
                    <button
                      type="button"
                      key={clip.id}
                      className={`clip-block ${selectedClipId === clip.id ? "selected" : ""}`}
                      style={{ left: `${left}px`, width: `${width}px` }}
                      onClick={() => onSelectClip(track.id, clip)}
                    >
                      <span className="clip-title">{clip.name}</span>
                      <span className="clip-badges">
                        {hasSpeedRamp && <span className="badge">RAMP</span>}
                        {hasJl && <span className="badge">J/L</span>}
                      </span>
                    </button>
                  );
                })}
                {track.subtitle_cues.map((cue) => {
                  const left = rationalToSec(cue.start) * pxPerSec;
                  const width = Math.max(
                    30,
                    (rationalToSec(cue.end) - rationalToSec(cue.start)) * pxPerSec
                  );
                  return (
                    <div
                      key={cue.id}
                      className="subtitle-block"
                      style={{ left: `${left}px`, width: `${width}px` }}
                    >
                      {cue.text}
                    </div>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
};
