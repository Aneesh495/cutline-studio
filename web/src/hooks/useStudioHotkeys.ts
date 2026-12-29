import { useEffect } from "react";

interface StudioHotkeyHandlers {
  onTogglePlay: () => void;
  onStepFrame: (delta: number) => void;
  onShuttle: (rate: number) => void;
  onSelectTool: (tool: "select" | "razor" | "ripple") => void;
  onRazor: () => void;
  onAddMarker: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onToggleHelp: () => void;
}

export function useStudioHotkeys(handlers: StudioHotkeyHandlers): void {
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }

      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) handlers.onRedo();
        else handlers.onUndo();
        return;
      }

      switch (e.key.toLowerCase()) {
        case " ":
          e.preventDefault();
          handlers.onTogglePlay();
          break;
        case "arrowleft":
          e.preventDefault();
          handlers.onStepFrame(e.shiftKey ? -5 : -1);
          break;
        case "arrowright":
          e.preventDefault();
          handlers.onStepFrame(e.shiftKey ? 5 : 1);
          break;
        case "j":
          handlers.onShuttle(-2);
          break;
        case "k":
          handlers.onShuttle(0);
          break;
        case "l":
          handlers.onShuttle(2);
          break;
        case "v":
          handlers.onSelectTool("select");
          break;
        case "c":
          handlers.onSelectTool("razor");
          handlers.onRazor();
          break;
        case "b":
          handlers.onSelectTool("ripple");
          break;
        case "m":
          handlers.onAddMarker();
          break;
        case "?":
          handlers.onToggleHelp();
          break;
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handlers]);
}
