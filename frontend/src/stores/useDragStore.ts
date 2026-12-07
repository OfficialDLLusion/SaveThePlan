// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import type React from "react";
import { create } from "zustand";

/* Deterministic pointer event drag coordinator for Windows WebView2 */

export type PointerDragKind =
  | "project"
  | "group"
  | "channel"
  | "kanban_column"
  | "kanban_task";

export type DropEdge = "before" | "after" | "inside";

export interface PointerDropTarget {
  targetKind:
    | "project"
    | "group_header"
    | "group_zone"
    | "root_zone"
    | "channel"
    | "kanban_column"
    | "kanban_task";
  targetId: string;
  secondaryId: string | null;
  edge: DropEdge;
}

export interface ActivePointerDrag {
  kind: PointerDragKind;
  itemId: string;
  label: string;
  x: number;
  y: number;
}

interface DragStoreState {
  activeDrag: ActivePointerDrag | null;
  hoverTarget: PointerDropTarget | null;
  clearDrag: () => void;
}

export const useDragStore = create<DragStoreState>()((set) => ({
  activeDrag: null,
  hoverTarget: null,
  clearDrag: () => set({ activeDrag: null, hoverTarget: null }),
}));

function resolveDropTargetAtPoint(
  kind: PointerDragKind,
  draggedId: string,
  clientX: number,
  clientY: number,
): PointerDropTarget | null {
  const hit = document.elementFromPoint(clientX, clientY) as HTMLElement | null;
  if (!hit) {
    return null;
  }

  if (kind === "project") {
    const projEl = hit.closest<HTMLElement>("[data-drop-project-id]");
    const targetId = projEl?.dataset.dropProjectId ?? "";
    if (!projEl || !targetId || targetId === draggedId) {
      return null;
    }
    const rect = projEl.getBoundingClientRect();
    const edge: DropEdge =
      clientY < rect.top + rect.height / 2 ? "before" : "after";
    return {
      targetKind: "project",
      targetId,
      secondaryId: null,
      edge,
    };
  }

  if (kind === "group") {
    const grpHeader = hit.closest<HTMLElement>("[data-drop-group-header-id]");
    const targetId = grpHeader?.dataset.dropGroupHeaderId ?? "";
    if (grpHeader && targetId && targetId !== draggedId) {
      const rect = grpHeader.getBoundingClientRect();
      const edge: DropEdge =
        clientY < rect.top + rect.height / 2 ? "before" : "after";
      return {
        targetKind: "group_header",
        targetId,
        secondaryId: null,
        edge,
      };
    }
    const grpBlock = hit.closest<HTMLElement>("[data-drop-group-zone-id]");
    const blockId = grpBlock?.dataset.dropGroupZoneId ?? "";
    if (grpBlock && blockId && blockId !== draggedId) {
      const rect = grpBlock.getBoundingClientRect();
      const edge: DropEdge =
        clientY < rect.top + rect.height / 2 ? "before" : "after";
      return {
        targetKind: "group_header",
        targetId: blockId,
        secondaryId: null,
        edge,
      };
    }
    return null;
  }

  if (kind === "channel") {
    const chanEl = hit.closest<HTMLElement>("[data-drop-channel-id]");
    const chanId = chanEl?.dataset.dropChannelId ?? "";
    if (chanEl && chanId && chanId !== draggedId) {
      const rect = chanEl.getBoundingClientRect();
      const edge: DropEdge =
        clientY < rect.top + rect.height / 2 ? "before" : "after";
      const rawGrp = chanEl.dataset.dropChannelGroupId ?? "";
      return {
        targetKind: "channel",
        targetId: chanId,
        secondaryId: rawGrp.length > 0 ? rawGrp : null,
        edge,
      };
    }

    const grpZone = hit.closest<HTMLElement>("[data-drop-group-zone-id]");
    const grpId = grpZone?.dataset.dropGroupZoneId ?? "";
    if (grpZone && grpId) {
      return {
        targetKind: "group_zone",
        targetId: grpId,
        secondaryId: null,
        edge: "inside",
      };
    }

    const rootZone = hit.closest<HTMLElement>("[data-drop-root-zone]");
    if (rootZone) {
      return {
        targetKind: "root_zone",
        targetId: "__root__",
        secondaryId: null,
        edge: "inside",
      };
    }
    return null;
  }

  if (kind === "kanban_column") {
    const colEl = hit.closest<HTMLElement>("[data-drop-kanban-col-id]");
    const colId = colEl?.dataset.dropKanbanColId ?? "";
    if (!colEl || !colId || colId === draggedId) {
      return null;
    }
    const rect = colEl.getBoundingClientRect();
    const edge: DropEdge =
      clientX < rect.left + rect.width / 2 ? "before" : "after";
    return {
      targetKind: "kanban_column",
      targetId: colId,
      secondaryId: null,
      edge,
    };
  }

  if (kind === "kanban_task") {
    const taskEl = hit.closest<HTMLElement>("[data-drop-kanban-task-id]");
    const taskId = taskEl?.dataset.dropKanbanTaskId ?? "";
    if (taskEl && taskId && taskId !== draggedId) {
      const rect = taskEl.getBoundingClientRect();
      const edge: DropEdge =
        clientY < rect.top + rect.height / 2 ? "before" : "after";
      const colId = taskEl.dataset.dropKanbanTaskColId ?? null;
      return {
        targetKind: "kanban_task",
        targetId: taskId,
        secondaryId: colId,
        edge,
      };
    }

    const colEl = hit.closest<HTMLElement>("[data-drop-kanban-col-id]");
    const colId = colEl?.dataset.dropKanbanColId ?? "";
    if (colEl && colId) {
      return {
        targetKind: "kanban_column",
        targetId: colId,
        secondaryId: null,
        edge: "inside",
      };
    }
    return null;
  }

  return null;
}

export function startPointerDragSession(
  e: React.PointerEvent<HTMLElement>,
  config: {
    kind: PointerDragKind;
    itemId: string;
    label: string;
  },
  onCommitDrop: (target: PointerDropTarget) => void,
): void {
  if (e.button !== 0) {
    return;
  }
  const targetNode = e.target as HTMLElement | null;
  if (
    targetNode &&
    targetNode.closest("input, select, textarea, a, video, audio, [data-no-drag]")
  ) {
    return;
  }

  const startX = e.clientX;
  const startY = e.clientY;
  let activated = false;

  const cleanup = () => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onCancel);
    window.removeEventListener("keydown", onKeyDown, true);
    delete document.body.dataset.pointerDragging;
  };

  const onMove = (ev: PointerEvent) => {
    const dx = ev.clientX - startX;
    const dy = ev.clientY - startY;
    if (!activated) {
      if (Math.hypot(dx, dy) < 5) {
        return;
      }
      activated = true;
      document.body.dataset.pointerDragging = config.kind;
      window.getSelection()?.removeAllRanges();
    }

    const resolved = resolveDropTargetAtPoint(
      config.kind,
      config.itemId,
      ev.clientX,
      ev.clientY,
    );

    useDragStore.setState({
      activeDrag: {
        kind: config.kind,
        itemId: config.itemId,
        label: config.label,
        x: ev.clientX,
        y: ev.clientY,
      },
      hoverTarget: resolved,
    });
  };

  const onUp = (ev: PointerEvent) => {
    cleanup();
    if (!activated) {
      return;
    }

    const finalTarget =
      resolveDropTargetAtPoint(
        config.kind,
        config.itemId,
        ev.clientX,
        ev.clientY,
      ) ?? useDragStore.getState().hoverTarget;

    useDragStore.getState().clearDrag();

    /* Suppress the browser click synthesized immediately after a drag release */
    const blockClickOnce = (clickEv: MouseEvent) => {
      clickEv.stopPropagation();
      clickEv.preventDefault();
      window.removeEventListener("click", blockClickOnce, true);
    };
    window.addEventListener("click", blockClickOnce, true);
    window.setTimeout(() => {
      window.removeEventListener("click", blockClickOnce, true);
    }, 140);

    if (finalTarget) {
      onCommitDrop(finalTarget);
    }
  };

  const onCancel = () => {
    cleanup();
    if (activated) {
      useDragStore.getState().clearDrag();
    }
  };

  const onKeyDown = (ev: KeyboardEvent) => {
    if (ev.key === "Escape" && activated) {
      ev.preventDefault();
      ev.stopPropagation();
      onCancel();
    }
  };

  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
  window.addEventListener("pointercancel", onCancel);
  window.addEventListener("keydown", onKeyDown, true);
}
