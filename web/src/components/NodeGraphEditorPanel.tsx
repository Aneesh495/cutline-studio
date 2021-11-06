import React, { useState } from "react";
import type { GradeNodeSpec } from "../types";

const DEFAULT_NODES: GradeNodeSpec[] = [
  { id: "n1", label: "01 Linear Balance", kind: "cdl", enabled: true, mix: 1.0, params: { slope: 1.02 } },
  { id: "n2", label: "02 Filmic Curve", kind: "curves", enabled: true, mix: 0.85, params: { contrast: 0.14 } },
  { id: "n3", label: "03 Kodak 2383 3D LUT", kind: "lut3d", enabled: true, mix: 0.65, params: { size: 33 } },
  { id: "n4", label: "04 Halation & Bloom", kind: "halation", enabled: true, mix: 0.4, params: { radius: 6 } },
  { id: "n5", label: "05 Rec.709 ODT", kind: "odt", enabled: true, mix: 1.0, params: { gamma: "2.4" } },
];

export const NodeGraphEditorPanel: React.FC = () => {
  const [nodes, setNodes] = useState<GradeNodeSpec[]>(DEFAULT_NODES);
  const [selectedId, setSelectedId] = useState<string>("n3");

  const selected = nodes.find((n) => n.id === selectedId) ?? nodes[0];

  const toggleNode = (id: string) => {
    setNodes((prev) =>
      prev.map((n) => (n.id === id ? { ...n, enabled: !n.enabled } : n))
    );
  };

  const setNodeMix = (id: string, mix: number) => {
    setNodes((prev) => prev.map((n) => (n.id === id ? { ...n, mix } : n)));
  };

  return (
    <section className="panel node-graph-panel" aria-label="Color Pipeline Node Graph">
      <div className="panel-header">
        <span>SERIAL GRADE NODE GRAPH</span>
        <span className="muted-tag">
          {nodes.filter((n) => n.enabled).length}/{nodes.length} Active Nodes
        </span>
      </div>

      <svg viewBox="0 0 640 96" className="node-svg" role="img" aria-label="Serial color grade DAG">
        {nodes.map((node, i) => {
          const x = 18 + i * 124;
          const isSel = node.id === selected.id;
          return (
            <g key={node.id} onClick={() => setSelectedId(node.id)} style={{ cursor: "pointer" }}>
              {i < nodes.length - 1 && (
                <line
                  x1={x + 104}
                  y1={48}
                  x2={x + 124}
                  y2={48}
                  stroke={node.enabled ? "#58a6ff" : "#3a4556"}
                  strokeWidth={2}
                />
              )}
              <rect
                x={x}
                y={18}
                width={104}
                height={60}
                rx={6}
                fill={node.enabled ? "#17202e" : "#11151d"}
                stroke={isSel ? "#f2a65a" : node.enabled ? "#4c8bf5" : "#3b4454"}
                strokeWidth={isSel ? 2.2 : 1.2}
              />
              <text x={x + 8} y={40} fill="#e6edf5" fontSize="10" fontWeight="600">
                {node.label.slice(0, 15)}
              </text>
              <text x={x + 8} y={58} fill="#8ea1b8" fontSize="9">
                {node.kind.toUpperCase()} ({Math.round(node.mix * 100)}%)
              </text>
            </g>
          );
        })}
      </svg>

      <div className="node-inspector-bar">
        <span>
          Selected: <strong>{selected.label}</strong>
        </span>
        <button type="button" onClick={() => toggleNode(selected.id)}>
          {selected.enabled ? "Bypass Node" : "Enable Node"}
        </button>
        <label className="inline-slider">
          <span>Mix {Math.round(selected.mix * 100)}%</span>
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={selected.mix}
            onChange={(e) => setNodeMix(selected.id, parseFloat(e.target.value))}
          />
        </label>
      </div>
    </section>
  );
};
