import React from "react";

interface KeyboardShortcutsModalProps {
  open: boolean;
  onClose: () => void;
}

const SHORTCUTS: Array<[string, string, string]> = [
  ["Space", "Transport", "Play / Pause active sequence"],
  ["J / K / L", "Transport", "Shuttle reverse (-2x), pause (0x), fast-forward (+2x)"],
  ["Left / Right", "Playhead", "Step 1 frame (Shift for 5 frames)"],
  ["V", "Tool", "Select & Slip / Slide pointer tool"],
  ["C", "Tool", "Razor cut selected clip at playhead"],
  ["B", "Tool", "Ripple / Roll trim tool"],
  ["M", "Timeline", "Insert amber marker at current playhead"],
  ["Cmd/Ctrl + Z", "History", "Undo transaction (Shift to Redo)"],
  ["?", "Help", "Toggle keyboard shortcut reference overlay"],
];

export const KeyboardShortcutsModal: React.FC<KeyboardShortcutsModalProps> = ({ open, onClose }) => {
  if (!open) return null;
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Studio Hotkeys">
      <div className="modal-card">
        <div className="panel-header">
          <span>CUTLINE STUDIO KEYBOARD SHORTCUTS</span>
          <button type="button" onClick={onClose}>
            Close
          </button>
        </div>
        <table className="hotkey-table">
          <thead>
            <tr>
              <th>Key</th>
              <th>Scope</th>
              <th>Action</th>
            </tr>
          </thead>
          <tbody>
            {SHORTCUTS.map(([key, scope, desc]) => (
              <tr key={key}>
                <td>
                  <kbd className="kbd-badge">{key}</kbd>
                </td>
                <td>{scope}</td>
                <td>{desc}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};
