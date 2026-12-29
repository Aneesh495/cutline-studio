import React, { useState } from "react";
import { postRelinkMedia } from "../api";
import type { MediaEntry } from "../types";

interface Props {
  media: MediaEntry[];
  onRelinked: () => void;
}

export const MediaBrowserPanel: React.FC<Props> = ({ media, onRelinked }) => {
  const [selectedId, setSelectedId] = useState<string>("");
  const [relinkPath, setRelinkPath] = useState<string>("");
  const [msg, setMsg] = useState<string>("");

  const active = media.find((m) => m.id === selectedId) ?? media[0] ?? null;

  const handleRelink = async () => {
    if (!active || !relinkPath.trim()) return;
    try {
      await postRelinkMedia(active.id, relinkPath.trim());
      setMsg(`Relinked ${active.name}`);
      onRelinked();
    } catch (e) {
      setMsg((e as Error).message);
    }
  };

  return (
    <section className="panel" aria-label="Media Metadata and Relinker">
      <div className="panel-header">
        <span>ASSET METADATA &amp; RELINK</span>
        <span className="muted-tag">{media.length} assets</span>
      </div>
      {active && (
        <div className="inspector-body">
          <select
            value={active.id}
            onChange={(e) => setSelectedId(e.target.value)}
            aria-label="Inspect Media Asset"
          >
            {media.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name} ({m.is_online ? "ONLINE" : "OFFLINE"})
              </option>
            ))}
          </select>
          <div className="muted-tag">
            SHA-256: <code>{active.sha256.slice(0, 16)}...</code>
          </div>
          <div className="muted-tag">
            Path: <code>{active.master_path}</code>
          </div>
          <div className="relink-row">
            <input
              type="text"
              placeholder="New master file path..."
              value={relinkPath}
              onChange={(e) => setRelinkPath(e.target.value)}
              aria-label="New Master Path"
            />
            <button type="button" onClick={handleRelink}>
              Relink
            </button>
          </div>
          {msg && <div className="muted-tag">{msg}</div>}
        </div>
      )}
    </section>
  );
};
