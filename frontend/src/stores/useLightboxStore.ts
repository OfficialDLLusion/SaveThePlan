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

/* Local media lightbox state for full resolution image and video inspection */

export interface LightboxMediaItem {
  id: string;
  kind: "image" | "video";
  url: string;
  fileName: string;
  byteSize: number | null;
  vaultPath: string | null;
}

interface LightboxState {
  isOpen: boolean;
  items: LightboxMediaItem[];
  activeIndex: number;
  openLightbox: (items: LightboxMediaItem[], startIndex?: number) => void;
  closeLightbox: () => void;
  stepLightbox: (delta: -1 | 1) => void;
  selectLightboxIndex: (index: number) => void;
}

export const useLightboxStore = create<LightboxState>()((set, get) => ({
  isOpen: false,
  items: [],
  activeIndex: 0,

  openLightbox: (items, startIndex = 0) => {
    if (items.length === 0) {
      return;
    }
    const clamped = Math.max(0, Math.min(startIndex, items.length - 1));
    set({
      isOpen: true,
      items,
      activeIndex: clamped,
    });
  },

  closeLightbox: () => {
    set({
      isOpen: false,
      items: [],
      activeIndex: 0,
    });
  },

  stepLightbox: (delta) => {
    const { items, activeIndex } = get();
    if (items.length <= 1) {
      return;
    }
    const next = (activeIndex + delta + items.length) % items.length;
    set({ activeIndex: next });
  },

  selectLightboxIndex: (index) => {
    const { items } = get();
    if (index < 0 || index >= items.length) {
      return;
    }
    set({ activeIndex: index });
  },
}));
