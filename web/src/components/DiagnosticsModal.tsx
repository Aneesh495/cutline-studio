import React, { useState } from "react";

interface Props {
  open: boolean;
  onClose: () => void;
}

export const DiagnosticsModal: React.FC<Props> = ({ open, onClose }) => {
  const [output, setOutput] = useState<string>("");

  if (!open) return null;

  const loadExchange = async () => {
    const resp = await fetch("/api/exchange/bundle");
    const json = await resp.json();
    setOutput(JSON.stringify(json, null, 2));
  };

  const loadMediaDiag = async () => {
    const resp = await fetch("/api/media/diagnostics");
    const json = await resp.json();
    setOutput(JSON.stringify(json, null, 2));
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Exchange and Container Diagnostics">
      <div className="modal-card">
        <div className="modal-header">
          <h2>EDL / FCPXML Conform &amp; MP4 Atom Diagnostics</h2>
          <button type="button" onClick={onClose}>Close</button>
        </div>
        <div className="export-row">
          <button type="button" onClick={loadExchange}>Load CMX 3600 EDL + FCPXML</button>
          <button type="button" onClick={loadMediaDiag}>Probe MP4 Atoms &amp; Audio Waveform</button>
        </div>
        {output && <pre className="modal-pre">{output}</pre>}
      </div>
    </div>
  );
};
