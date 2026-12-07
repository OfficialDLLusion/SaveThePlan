// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React from "react";
import { useDragStore } from "../../stores/useDragStore";

/* Floating pointer drag indicator pill rendered above workspace surfaces */

export const PointerDragGhost: React.FC = () => {
  const activeDrag = useDragStore((s) => s.activeDrag);

  if (!activeDrag) {
    return null;
  }

  return (
    <div
      className="pointer-drag-ghost"
      style={{
        transform: `translate3d(${activeDrag.x + 14}px, ${activeDrag.y + 10}px, 0)`,
      }}
      aria-hidden="true"
    >
      <span className="pointer-drag-dot" />
      <span className="pointer-drag-label">{activeDrag.label}</span>
    </div>
  );
};
