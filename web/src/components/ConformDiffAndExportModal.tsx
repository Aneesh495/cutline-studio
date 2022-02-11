import React, { useState } from "react";

export const ConformDiffAndExportModal: React.FC = () => {
  const [otioReport, setOtioReport] = useState<string>("");
  const [lensList, setLensList] = useState<Array<{ id: string; model_name: string; focal_length_mm: number }>>([]);
  const [cadenceInfo, setCadenceInfo] = useState<string>("");

  const runDeepAudit = async () => {
    try {
      const [ov, lp, ac] = await Promise.all([
        fetch("/api/otio/validate").then((r) => r.json()),
        fetch("/api/lens/profiles").then((r) => r.json()),
        fetch("/api/audio/cadence").then((r) => r.json()),
      ]);
      setOtioReport(JSON.stringify(ov.data?.validation ?? ov, null, 2));
      setLensList(lp.data?.profiles ?? []);
      setCadenceInfo(
        `${ac.data?.sample_rate_hz ?? 48000} Hz cycle samples/frame: [${(ac.data?.cadence?.cycle_frames ?? []).join(", ")}]`
      );
    } catch (e) {
      setOtioReport((e as Error).message);
    }
  };

  return (
    <section className="panel conform-audit-panel" aria-label="OTIO Validator, Lens DB & Cadence">
      <div className="panel-header">
        <span>CONFORM AUDIT, LENS PROFILES & A/V CADENCE</span>
        <button type="button" onClick={() => void runDeepAudit()}>
          Run Sequence Audit
        </button>
      </div>

      {cadenceInfo && <div className="status-box">{cadenceInfo}</div>}

      {lensList.length > 0 && (
        <ul className="compact-list">
          {lensList.map((l) => (
            <li key={l.id}>
              <strong>{l.model_name}</strong> ({l.focal_length_mm}mm)
            </li>
          ))}
        </ul>
      )}

      {otioReport && <pre className="code-preview">{otioReport}</pre>}
    </section>
  );
};
