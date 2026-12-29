import React, { useState } from "react";
import { fetchNotices, fetchOtioExport, postExportJob } from "../api";

interface Props {
  open: boolean;
  proxyPreview: boolean;
  onClose: () => void;
}

export const ExportModal: React.FC<Props> = ({ open, proxyPreview, onClose }) => {
  const [preset, setPreset] = useState("you_tube1080p_rec709");
  const [status, setStatus] = useState<string>("");
  const [otioText, setOtioText] = useState<string>("");
  const [noticesText, setNoticesText] = useState<string>("");

  if (!open) return null;

  const runExport = async () => {
    setStatus("Running color-managed export...");
    try {
      const res = await postExportJob(preset, false);
      setStatus(`Export complete:\n${JSON.stringify(res.result, null, 2)}`);
    } catch (e) {
      setStatus(`Export failed: ${(e as Error).message}`);
    }
  };

  const loadOtio = async () => {
    try {
      const res = await fetchOtioExport();
      setOtioText(JSON.stringify({ report: res.report, otio: res.otio }, null, 2));
    } catch (e) {
      setOtioText((e as Error).message);
    }
  };

  const loadNotices = async () => {
    try {
      const res = await fetchNotices();
      setNoticesText(res.notices_markdown);
    } catch (e) {
      setNoticesText((e as Error).message);
    }
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Export and Exchange">
      <div className="modal-card">
        <div className="modal-header">
          <h2>Export, OTIO Exchange &amp; Notices</h2>
          <button type="button" onClick={onClose}>Close</button>
        </div>
        <p className="modal-note">
          Preview quality is currently <strong>{proxyPreview ? "PROXY" : "MASTER"}</strong>. Final export
          automatically resolves master assets and enforces privacy EXIF scrubbing.
        </p>
        <div className="export-row">
          <select value={preset} onChange={(e) => setPreset(e.target.value)} aria-label="Export Preset">
            <option value="you_tube1080p_rec709">YouTube 1080p (Rec.709 H.264 + WAV)</option>
            <option value="master4k_rec709">Master 4K UHD (Rec.709)</option>
            <option value="hdr10_rec2100_pq">HDR10 Master (Rec.2100 PQ)</option>
            <option value="web_preview540p">Web Preview 540p</option>
          </select>
          <button type="button" className="primary-btn" onClick={runExport}>
            Export Master MP4 + WAV
          </button>
          <button type="button" onClick={loadOtio}>Inspect OTIO Export</button>
          <button type="button" onClick={loadNotices}>Third-Party Notices</button>
        </div>
        {status && <pre className="modal-pre">{status}</pre>}
        {otioText && <pre className="modal-pre">{otioText}</pre>}
        {noticesText && <pre className="modal-pre">{noticesText}</pre>}
      </div>
    </div>
  );
};
