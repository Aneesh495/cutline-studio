import React, { useCallback, useEffect, useState } from "react";
import {
  fetchAnalytics,
  fetchExchangeBundle,
  postCloseGaps,
  postRunMacro,
  postSearchClips,
} from "../api";
import type { AnalyticsResponse, ClipSearchMatch, ExchangeBundleResponse, Project } from "../types";

interface ConformAndMacroPanelProps {
  onProjectMutated: (proj: Project, msg: string) => void;
}

export const ConformAndMacroPanel: React.FC<ConformAndMacroPanelProps> = ({ onProjectMutated }) => {
  const [analytics, setAnalytics] = useState<AnalyticsResponse["analytics"] | null>(null);
  const [query, setQuery] = useState<string>("Bars");
  const [matches, setMatches] = useState<ClipSearchMatch[]>([]);
  const [macroText, setMacroText] = useState<string>(
    "ADD_MARKER 1.50 \"Director Note\" \"Review cut\"\n"
  );
  const [exchange, setExchange] = useState<ExchangeBundleResponse["bundle"] | null>(null);
  const [log, setLog] = useState<string>("Ready for sequence conform & automation");

  const refreshAnalytics = useCallback(async () => {
    try {
      const res = await fetchAnalytics();
      setAnalytics(res.analytics);
    } catch (e) {
      setLog((e as Error).message);
    }
  }, []);

  useEffect(() => {
    void refreshAnalytics();
  }, [refreshAnalytics]);

  return (
    <section className="panel conform-panel" aria-label="Conform, Search & Edit Macros">
      <div className="panel-header">
        <span>CONFORM, SEARCH & MACRO ENGINE</span>
        <div className="tool-group">
          <button type="button" onClick={() => void refreshAnalytics()}>
            Refresh Analytics
          </button>
          <button
            type="button"
            onClick={async () => {
              const res = await postCloseGaps();
              onProjectMutated(res.project, `Packed tracks (closed ${res.closed_duration.num}/${res.closed_duration.den}s)`);
              await refreshAnalytics();
            }}
          >
            Magnetic Close Gaps
          </button>
          <button
            type="button"
            onClick={async () => {
              const res = await fetchExchangeBundle();
              setExchange(res.bundle);
              setLog("Generated CMX 3600 EDL + FCPXML v1.10 exchange bundle");
            }}
          >
            Inspect EDL / FCPXML
          </button>
        </div>
      </div>

      {analytics && (
        <div className="analytics-strip">
          <span>Tracks: {analytics.sequence.track_count}</span>
          <span>Clips: {analytics.sequence.clip_count}</span>
          <span>Duration: {analytics.sequence.total_duration_sec.toFixed(2)}s</span>
          <span>Flattened Spans: {analytics.flattened_span_count}</span>
          <span>Track Gaps: {analytics.gaps.length}</span>
          <span>Unused Media: {analytics.unused_media_count}</span>
        </div>
      )}

      <div className="conform-columns">
        <div className="conform-box">
          <div className="inline-form">
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Find clips by name..."
              aria-label="Search sequence clips"
            />
            <button
              type="button"
              onClick={async () => {
                const res = await postSearchClips(query);
                setMatches(res.search.matches);
                setLog(`Found ${res.search.matches.length} matching clips`);
              }}
            >
              Find Clips
            </button>
          </div>
          <ul className="compact-list">
            {matches.map((m) => (
              <li key={m.clip_id}>
                <strong>{m.clip_name}</strong> ({m.track_name}) @{" "}
                {(m.start.num / (m.start.den || 1)).toFixed(2)}s
              </li>
            ))}
          </ul>
        </div>

        <div className="conform-box">
          <textarea
            rows={3}
            value={macroText}
            onChange={(e) => setMacroText(e.target.value)}
            aria-label="Edit macro commands"
          />
          <button
            type="button"
            className="primary-btn"
            onClick={async () => {
              const res = await postRunMacro(macroText);
              onProjectMutated(res.project, `Executed ${res.macro.executed_commands} macro commands`);
              await refreshAnalytics();
            }}
          >
            Execute Edit Macro
          </button>
        </div>
      </div>

      {exchange && (
        <pre className="code-preview">
          {exchange.edl.slice(0, 600)}
          {exchange.edl.length > 600 ? "\n..." : ""}
        </pre>
      )}
      <div className="muted-tag">{log}</div>
    </section>
  );
};
