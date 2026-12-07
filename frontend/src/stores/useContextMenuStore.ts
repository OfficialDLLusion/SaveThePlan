// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { create } from "zustand";

export type ContextMenuPlacement = "down" | "up";
export type ContextMenuVariant = "default" | "compact-picker";

export interface ContextMenuOptions {
  placement?: ContextMenuPlacement;
  variant?: ContextMenuVariant;
}

export interface ContextMenuEntry {
  id: string;
  label: string;
  shortcut?: string;
  danger?: boolean;
  checked?: boolean;
  disabled?: boolean;
  separatorBefore?: boolean;
  sectionLabel?: string;
  dotColor?: string;
  badgeSymbol?: string;
  secondaryAction?: {
    title: string;
    onClick: () => void;
  };
  onSelect: () => void;
}

interface ContextMenuState {
  isOpen: boolean;
  x: number;
  y: number;
  title: string | null;
  items: ContextMenuEntry[];
  placement: ContextMenuPlacement;
  variant: ContextMenuVariant;
  openContextMenu: (
    x: number,
    y: number,
    items: ContextMenuEntry[],
    title?: string | null,
    options?: ContextMenuOptions,
  ) => void;
  closeContextMenu: () => void;
}

export const useContextMenuStore = create<ContextMenuState>()((set) => ({
  isOpen: false,
  x: 0,
  y: 0,
  title: null,
  items: [],
  placement: "down",
  variant: "default",

  openContextMenu: (x, y, items, title = null, options) => {
    set({
      isOpen: true,
      x,
      y,
      title,
      items,
      placement: options?.placement ?? "down",
      variant: options?.variant ?? "default",
    });
  },

  closeContextMenu: () => {
    set({
      isOpen: false,
      items: [],
      title: null,
      placement: "down",
      variant: "default",
    });
  },
}));
