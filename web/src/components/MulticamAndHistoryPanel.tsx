import React, { useState } from "react";

interface MulticamAndHistoryPanelProps {
  undoLabels: string[];
  onSwitchAngle?: (angle: number) => void;
}

const ANGLES = [
  { idx: 0, label: "CAM A - Wide Master", offset: "0.00s", luma: "#294870" },
  { idx: 1, label: "CAM B - Close Up 50mm", offset: "+0.42s", luma: "#3b2f63" },
  { idx: 2, label: "CAM C - Side Profile", offset: "-0.18s", luma: "#1e564a" },
  { idx: 3, label: "CAM D - Overhead B-Roll", offset: "+1.05s", luma: "#594326" },
];

export const MulticamAndHistoryPanel: React.FC<MulticamAndHistoryPanelProps> = ({
  undoLabels,
  onSwitchAngle,
}) => {
  const [activeAngle, setActiveAngle] = useState<number>(0);

  return (
    <section className="panel multicam-history-panel" aria-label="Multicam Bank & Branching History">
      <div className="panel-header">
        <span>MULTICAM SWITCHER & BRANCH HISTORY</span>
        <span className="muted-tag">Active: CAM {String.fromCharCode(65 + activeAngle)}</span>
      </div>

      <div className="multicam-grid">
        {ANGLES.map((a) => {
          const active = a.idx === activeAngle;
          return (
            <button
              key={a.idx}
              type="button"
              className={`multicam-tile ${active ? "active" : ""}`}
              style={{ borderColor: active ? "#f2a65a" : "#2b3648", backgroundColor: a.luma }}
              onClick={() => {
                setActiveAngle(a.idx);
                onSwitchAngle?.(a.idx);
              }}
            >
              <div><strong>{a.label}</strong></div>
              <div className="muted-tag">Sync Offset: {a.offset}</div>
            </button>
          );
        })}
      </div>

      <div className="history-chain">
        <div className="preset-title">Transaction History Lineage ({undoLabels.length})</div>
        <ul className="compact-list">
          {undoLabels.length === 0 ? (
            <li>Initial pristine sequence loaded</li>
          ) : (
            undoLabels.map((lbl, i) => (
              <li key={`${lbl}-${i}`}>
                #{i + 1} {lbl}
              </li>
            ))
          )}
        </ul>
      </div>
    </section>
  );
};
