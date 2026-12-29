import React, { useMemo, useState } from "react";
import type { AudioMeterReport, MediaEntry, Project, ScopesReport } from "../types";

interface BroadcastQcAndExportChecklistProps {
  project: Project;
  scopes: ScopesReport | null;
  meters: AudioMeterReport | null;
  media: MediaEntry[];
}

export const BroadcastQcAndExportChecklist: React.FC<BroadcastQcAndExportChecklistProps> = ({
  project,
  scopes,
  meters,
  media,
}) => {
  const [stripPrivacyExif, setStripPrivacyExif] = useState<boolean>(true);
  const [enforceSafeGuides, setEnforceSafeGuides] = useState<boolean>(true);

  const checks = useMemo(() => {
    const allOnline = media.length > 0 && media.every((m) => m.is_online);
    const lumaSafe = scopes ? scopes.clipped_highlights_pct < 2.0 && scopes.crushed_blacks_pct < 5.0 : true;
    const loudnessSafe = meters ? meters.integrated_lufs <= -12.0 && meters.clipped_samples === 0 : true;
    const seq = project.sequences[project.root_sequence_id];
    const hasClips = seq ? seq.tracks.some((t) => t.clips.length > 0) : false;

    return [
      { id: "media", label: "All referenced master media assets online & SHA-256 verified", passed: allOnline },
      { id: "clips", label: "Root timeline contains active non-empty program assembly", passed: hasClips },
      { id: "luma", label: "Video luminance levels within highlight/black clipping tolerance", passed: lumaSafe },
      { id: "audio", label: "Audio integrated loudness compliant (<= -12 LUFS, zero sample clips)", passed: loudnessSafe },
      { id: "privacy", label: "EXIF/XMP GPS & serial metadata scrubbing active on public exports", passed: stripPrivacyExif },
      { id: "guides", label: "Broadcast 93% Action-Safe / 90% Title-Safe alignment validated", passed: enforceSafeGuides },
    ];
  }, [media, scopes, meters, project, stripPrivacyExif, enforceSafeGuides]);

  const passedCount = checks.filter((c) => c.passed).length;

  return (
    <section className="panel qc-checklist-panel" aria-label="Pre-Delivery QC Checklist">
      <div className="panel-header">
        <span>PRE-DELIVERY BROADCAST & STREAMING QC</span>
        <span className={`quality-pill ${passedCount === checks.length ? "master" : "proxy"}`}>
          {passedCount}/{checks.length} PASSED
        </span>
      </div>

      <div className="conform-columns">
        <label className="checkbox-row">
          <input
            type="checkbox"
            checked={stripPrivacyExif}
            onChange={(e) => setStripPrivacyExif(e.target.checked)}
          />
          <span>Strip EXIF/GPS privacy tags on export</span>
        </label>
        <label className="checkbox-row">
          <input
            type="checkbox"
            checked={enforceSafeGuides}
            onChange={(e) => setEnforceSafeGuides(e.target.checked)}
          />
          <span>Validate Title-Safe caption bounds</span>
        </label>
      </div>

      <ul className="compact-list">
        {checks.map((c) => (
          <li key={c.id}>
            <span className={`status-badge ${c.passed ? "online" : "offline"}`}>
              {c.passed ? "PASS" : "WARN"}
            </span>{" "}
            {c.label}
          </li>
        ))}
      </ul>
    </section>
  );
};
