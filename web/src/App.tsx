import React, { useCallback, useEffect, useState } from "react";
import {
  dispatchEdit,
  fetchProject,
  fetchScopes,
  frameImageUrl,
  postApplyPreset,
  postRedo,
  postSave,
  postToggleProxy,
  postUndo,
} from "./api";
import { AudioMasterPanel } from "./components/AudioMasterPanel";
import { AudioMixerPanel } from "./components/AudioMixerPanel";
import { BatchQueuePanel } from "./components/BatchQueuePanel";
import { BroadcastQcAndExportChecklist } from "./components/BroadcastQcAndExportChecklist";
import { CameraRawDevelopPanel } from "./components/CameraRawDevelopPanel";
import { ColorWheelsPanel } from "./components/ColorWheelsPanel";
import { ConformAndMacroPanel } from "./components/ConformAndMacroPanel";
import { ConformDiffAndExportModal } from "./components/ConformDiffAndExportModal";
import { DiagnosticsModal } from "./components/DiagnosticsModal";
import { EffectsRackPanel } from "./components/EffectsRackPanel";
import { ExportModal } from "./components/ExportModal";
import { InspectorPanel } from "./components/InspectorPanel";
import { KeyframeCurveEditorPanel } from "./components/KeyframeCurveEditorPanel";
import { KeyframesPanel } from "./components/KeyframesPanel";
import { KeyboardShortcutsModal } from "./components/KeyboardShortcutsModal";
import { MediaBrowserPanel } from "./components/MediaBrowserPanel";
import { MulticamAndHistoryPanel } from "./components/MulticamAndHistoryPanel";
import { NodeGraphEditorPanel } from "./components/NodeGraphEditorPanel";
import { PhotoDevelopPanel } from "./components/PhotoDevelopPanel";
import { ProxyAndRelinkPanel } from "./components/ProxyAndRelinkPanel";
import { ScopesPanel } from "./components/ScopesPanel";
import { ScopesProPanel } from "./components/ScopesProPanel";
import { ShotMatchAndChaptersPanel } from "./components/ShotMatchAndChaptersPanel";
import { SubtitlesAndCaptionsPanel } from "./components/SubtitlesAndCaptionsPanel";
import { TimelinePanel } from "./components/TimelinePanel";
import { useStudioHotkeys } from "./hooks/useStudioHotkeys";
import { formatSmpteTimecode } from "./utils/timecode";
import type { Clip, PhotoEditStack, ProjectResponse, ScopesResponse } from "./types";

export const App: React.FC = () => {
  const [projState, setProjState] = useState<ProjectResponse | null>(null);
  const [scopesState, setScopesState] = useState<ScopesResponse | null>(null);
  const [currentFrame, setCurrentFrame] = useState<number>(0);
  const [playing, setPlaying] = useState<boolean>(false);
  const [shuttleRate, setShuttleRate] = useState<number>(1);
  const [selectedClipRef, setSelectedClipRef] = useState<{ trackId: string; clipId: string } | null>(
    null
  );
  const [activeTool, setActiveTool] = useState<"select" | "razor" | "ripple">("select");
  const [workspaceTab, setWorkspaceTab] = useState<
    "edit" | "color" | "photo" | "effects" | "audio" | "conform"
  >("edit");
  const [exportOpen, setExportOpen] = useState<boolean>(false);
  const [diagOpen, setDiagOpen] = useState<boolean>(false);
  const [hotkeysOpen, setHotkeysOpen] = useState<boolean>(false);
  const [statusMsg, setStatusMsg] = useState<string>("Ready");
  const [cacheBust, setCacheBust] = useState<number>(1);

  const loadAll = useCallback(async () => {
    const p = await fetchProject();
    setProjState(p);
    if (!selectedClipRef) {
      const rootSeq = p.project.sequences[p.project.root_sequence_id];
      const firstTrack = rootSeq?.tracks[0];
      const firstClip = firstTrack?.clips[0];
      if (firstTrack && firstClip) {
        setSelectedClipRef({ trackId: firstTrack.id, clipId: firstClip.id });
      }
    }
  }, [selectedClipRef]);

  useEffect(() => {
    loadAll().catch((e) => setStatusMsg((e as Error).message));
  }, [loadAll]);

  const proxyPreview = projState?.proxy_preview ?? true;
  const rootSeq = projState
    ? projState.project.sequences[projState.project.root_sequence_id]
    : null;
  const fps = 30;

  const refreshScopes = useCallback(async () => {
    if (!projState) return;
    try {
      const s = await fetchScopes(currentFrame, proxyPreview);
      setScopesState(s);
    } catch (e) {
      setStatusMsg((e as Error).message);
    }
  }, [projState, currentFrame, proxyPreview]);

  useEffect(() => {
    refreshScopes();
  }, [refreshScopes, cacheBust]);

  useEffect(() => {
    if (!playing) return;
    const id = window.setInterval(() => {
      setCurrentFrame((f) => Math.max(0, (f + shuttleRate) % 165));
    }, 100);
    return () => window.clearInterval(id);
  }, [playing, shuttleRate]);

  const selectedClip: Clip | null = (() => {
    if (!rootSeq || !selectedClipRef) return null;
    const tr = rootSeq.tracks.find((t) => t.id === selectedClipRef.trackId);
    return tr?.clips.find((c) => c.id === selectedClipRef.clipId) ?? null;
  })();

  const handleUpdatePhotoStack = async (stack: PhotoEditStack) => {
    if (!rootSeq || !selectedClipRef) return;
    try {
      const updated = await dispatchEdit({
        action: "set_clip_photo_stack",
        sequence_id: rootSeq.id,
        track_id: selectedClipRef.trackId,
        clip_id: selectedClipRef.clipId,
        stack,
      });
      setProjState(updated);
      setCacheBust((b) => b + 1);
      setStatusMsg(`Updated color stack (${updated.last_affected_tiles} tiles invalidated)`);
    } catch (e) {
      setStatusMsg((e as Error).message);
    }
  };

  const handleRazorAtPlayhead = async () => {
    if (!rootSeq || !selectedClipRef) return;
    try {
      const updated = await dispatchEdit({
        action: "razor_split",
        sequence_id: rootSeq.id,
        track_id: selectedClipRef.trackId,
        clip_id: selectedClipRef.clipId,
        split_at: { num: currentFrame, den: fps },
      });
      setProjState(updated);
      setCacheBust((b) => b + 1);
      setStatusMsg("Split clip at playhead");
    } catch (e) {
      setStatusMsg((e as Error).message);
    }
  };

  const handleAddMarker = async () => {
    if (!rootSeq) return;
    try {
      const updated = await dispatchEdit({
        action: "add_marker",
        sequence_id: rootSeq.id,
        marker: {
          id: crypto.randomUUID(),
          time: { num: currentFrame, den: fps },
          duration: { num: 0, den: 1 },
          label: `M@${currentFrame}`,
          note: "User marker",
          color: "AMBER",
        },
      });
      setProjState(updated);
      setStatusMsg(`Added marker at frame ${currentFrame}`);
    } catch (e) {
      setStatusMsg((e as Error).message);
    }
  };

  const handleUndo = async () => {
    try {
      const updated = await postUndo();
      setProjState(updated);
      setCacheBust((b) => b + 1);
      setStatusMsg("Undid last action");
    } catch (e) {
      setStatusMsg((e as Error).message);
    }
  };

  const handleRedo = async () => {
    try {
      const updated = await postRedo();
      setProjState(updated);
      setCacheBust((b) => b + 1);
      setStatusMsg("Redid action");
    } catch (e) {
      setStatusMsg((e as Error).message);
    }
  };

  useStudioHotkeys({
    onTogglePlay: () => setPlaying((p) => !p),
    onStepFrame: (delta) => {
      setPlaying(false);
      setCurrentFrame((f) => Math.max(0, f + delta));
    },
    onShuttle: (rate) => {
      if (rate === 0) {
        setPlaying(false);
        setShuttleRate(1);
      } else {
        setShuttleRate(rate);
        setPlaying(true);
      }
    },
    onSelectTool: setActiveTool,
    onRazor: () => void handleRazorAtPlayhead(),
    onAddMarker: () => void handleAddMarker(),
    onUndo: () => void handleUndo(),
    onRedo: () => void handleRedo(),
    onToggleHelp: () => setHotkeysOpen((o) => !o),
  });

  if (!projState || !rootSeq) {
    return <div className="loading-shell">Loading Cutline Studio workspace...</div>;
  }

  const mediaList = Object.values(projState.project.media);

  return (
    <div className="studio-shell">
      <header className="top-bar">
        <div className="brand">
          <span className="brand-dot" />
          <strong>CUTLINE STUDIO</strong>
          <span className="project-title">{projState.project.name}</span>
        </div>

        <div className="top-controls">
          <div className="tool-group" role="tablist" aria-label="Workspace Tabs">
            {(["edit", "color", "photo", "effects", "audio", "conform"] as const).map((tab) => (
              <button
                key={tab}
                type="button"
                role="tab"
                aria-selected={workspaceTab === tab}
                className={workspaceTab === tab ? "active" : ""}
                onClick={() => setWorkspaceTab(tab)}
              >
                {tab.toUpperCase()}
              </button>
            ))}
          </div>
          <span className={`quality-pill ${proxyPreview ? "proxy" : "master"}`}>
            {proxyPreview ? "PREVIEW: PROXY" : "PREVIEW: MASTER"}
          </span>
          <button
            type="button"
            onClick={async () => {
              const next = await postToggleProxy(!proxyPreview);
              setProjState(next);
              setCacheBust((b) => b + 1);
            }}
          >
            Switch to {proxyPreview ? "Master" : "Proxy"}
          </button>
          <button type="button" disabled={projState.undo_depth === 0} onClick={handleUndo}>
            Undo ({projState.undo_depth})
          </button>
          <button type="button" disabled={projState.redo_depth === 0} onClick={handleRedo}>
            Redo ({projState.redo_depth})
          </button>
          <button
            type="button"
            onClick={async () => {
              await postSave();
              setStatusMsg("Project saved atomically");
            }}
          >
            Save
          </button>
          <button type="button" onClick={() => setDiagOpen(true)}>
            Diagnostics
          </button>
          <button type="button" onClick={() => setHotkeysOpen(true)}>
            Shortcuts (?)
          </button>
          <button type="button" className="primary-btn" onClick={() => setExportOpen(true)}>
            Export / OTIO
          </button>
        </div>
      </header>

      <main className="workspace-grid">
        <aside className="panel media-bin" aria-label="Media Bin">
          <div className="panel-header">
            <span>MEDIA BIN</span>
            <span className="muted-tag">{mediaList.length} assets</span>
          </div>
          <ul className="media-list">
            {mediaList.map((m) => (
              <li key={m.id} className="media-item">
                <div className="media-name">{m.name}</div>
                <div className="media-meta">
                  <span>{m.dimensions.width}x{m.dimensions.height}</span>
                  <span>{m.color_space}</span>
                  <span className={`status-badge ${m.is_online ? "online" : "offline"}`}>
                    {m.is_online ? "ONLINE" : "OFFLINE"}
                  </span>
                  {m.proxy_path && <span className="status-badge proxy">PROXY</span>}
                </div>
              </li>
            ))}
          </ul>
          <div className="status-box" role="status" aria-live="polite">
            <div><strong>Status:</strong> {statusMsg}</div>
            {scopesState && (
              <div>
                <strong>Backend:</strong> {scopesState.backend_used} ({scopesState.render_time_ms.toFixed(1)} ms,{" "}
                {scopesState.tiles_cached} cached / {scopesState.tiles_rendered} rendered tiles)
              </div>
            )}
          </div>
        </aside>

        <section className="center-column">
          <section className="panel monitor-panel" aria-label="Program Monitor">
            <div className="panel-header">
              <span>PROGRAM MONITOR ({rootSeq.name})</span>
              <span className="timecode-readout">
                {scopesState?.timecode ?? formatSmpteTimecode(currentFrame, rootSeq.timebase)} | Frame {currentFrame}
              </span>
            </div>
            <div className="monitor-viewport">
              <img
                src={frameImageUrl(currentFrame, proxyPreview, cacheBust)}
                alt={`Program monitor frame ${currentFrame}`}
              />
            </div>
            <div className="transport-bar">
              <button type="button" onClick={() => setCurrentFrame(0)}>|&lt;</button>
              <button type="button" onClick={() => setCurrentFrame((f) => Math.max(0, f - 1))}>
                &lt; Frame
              </button>
              <button type="button" className="primary-btn" onClick={() => setPlaying((p) => !p)}>
                {playing ? "Pause (Space)" : "Play (Space)"}
              </button>
              <button type="button" onClick={() => setCurrentFrame((f) => f + 1)}>
                Frame &gt;
              </button>
              <span className="muted-tag">
                {rootSeq.dimensions.width}x{rootSeq.dimensions.height} @ {rootSeq.working_space}
              </span>
            </div>
          </section>

          {workspaceTab === "edit" && (
            <>
              <ScopesPanel
                scopes={scopesState?.scopes ?? null}
                meters={scopesState?.audio_meters ?? null}
              />
              <KeyframesPanel clip={selectedClip} />
              <KeyframeCurveEditorPanel clip={selectedClip} />
              <SubtitlesAndCaptionsPanel
                tracks={rootSeq.tracks}
                currentFrame={currentFrame}
                fps={fps}
                onJumpFrame={(f) => {
                  setPlaying(false);
                  setCurrentFrame(f);
                }}
              />
            </>
          )}
          {workspaceTab === "color" && (
            <>
              <NodeGraphEditorPanel />
              <ColorWheelsPanel />
              <ScopesProPanel scopes={scopesState?.scopes ?? null} />
            </>
          )}
          {workspaceTab === "photo" && (
            <>
              <PhotoDevelopPanel />
              <CameraRawDevelopPanel onStatus={setStatusMsg} />
              <BatchQueuePanel />
              <MediaBrowserPanel media={mediaList} onRelinked={() => void loadAll()} />
            </>
          )}
          {workspaceTab === "effects" && (
            <>
              <EffectsRackPanel />
              <MulticamAndHistoryPanel undoLabels={projState.undo_labels} />
              <ScopesProPanel scopes={scopesState?.scopes ?? null} />
            </>
          )}
          {workspaceTab === "audio" && (
            <>
              <AudioMixerPanel
                tracks={rootSeq.tracks}
                meters={scopesState?.audio_meters ?? null}
              />
              <AudioMasterPanel meters={scopesState?.audio_meters ?? null} />
            </>
          )}
          {workspaceTab === "conform" && (
            <>
              <ConformAndMacroPanel
                onProjectMutated={(nextProj, msg) => {
                  setProjState((prev) => (prev ? { ...prev, project: nextProj } : prev));
                  setCacheBust((b) => b + 1);
                  setStatusMsg(msg);
                }}
              />
              <ShotMatchAndChaptersPanel
                currentFrame={currentFrame}
                fps={fps}
                onJumpFrame={(f) => {
                  setPlaying(false);
                  setCurrentFrame(f);
                }}
              />
              <ProxyAndRelinkPanel media={mediaList} />
              <ConformDiffAndExportModal />
              <BroadcastQcAndExportChecklist
                project={projState.project}
                scopes={scopesState?.scopes ?? null}
                meters={scopesState?.audio_meters ?? null}
                media={mediaList}
              />
              <BatchQueuePanel />
            </>
          )}
        </section>

        <InspectorPanel
          selectedClip={selectedClip}
          presets={projState.project.photo_presets}
          onUpdatePhotoStack={handleUpdatePhotoStack}
          onApplyPreset={async (idx) => {
            const next = await postApplyPreset(idx);
            setProjState(next);
            setCacheBust((b) => b + 1);
            setStatusMsg("Applied batch photo preset");
          }}
        />
      </main>

      <TimelinePanel
        sequence={rootSeq}
        currentFrame={currentFrame}
        fps={fps}
        selectedClipId={selectedClipRef?.clipId ?? null}
        activeTool={activeTool}
        onSelectTool={setActiveTool}
        onSelectClip={(trackId, clip) => setSelectedClipRef({ trackId, clipId: clip.id })}
        onScrubFrame={(f) => {
          setPlaying(false);
          setCurrentFrame(f);
        }}
        onRazorAtPlayhead={handleRazorAtPlayhead}
        onAddMarker={handleAddMarker}
      />

      <ExportModal
        open={exportOpen}
        proxyPreview={proxyPreview}
        onClose={() => setExportOpen(false)}
      />
      <DiagnosticsModal open={diagOpen} onClose={() => setDiagOpen(false)} />
      <KeyboardShortcutsModal open={hotkeysOpen} onClose={() => setHotkeysOpen(false)} />
    </div>
  );
};
