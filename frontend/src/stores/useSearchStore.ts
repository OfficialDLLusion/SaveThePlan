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
import { extractErrorMessage, tauriClient } from "../ipc/tauriClient";
import type { GlobalSearchHit, GlobalSearchResults } from "../types/kanban";

interface SearchStoreState {
  isOpen: boolean;
  mode: "search" | "history";
  scopeCurrentProjectOnly: boolean;
  query: string;
  results: GlobalSearchResults | null;
  historyItems: GlobalSearchHit[];
  searchError: string | null;

  openSearchModal: (mode?: "search" | "history") => void;
  setMode: (mode: "search" | "history") => void;
  setScopeCurrentProjectOnly: (onlyCurrent: boolean) => void;
  closeSearchModal: () => void;
  runQuery: (query: string, projectId?: string | null) => Promise<void>;
  loadHistory: (projectId?: string | null) => Promise<void>;
}

export const useSearchStore = create<SearchStoreState>()((set) => ({
  isOpen: false,
  mode: "search",
  scopeCurrentProjectOnly: false,
  query: "",
  results: null,
  historyItems: [],
  searchError: null,

  openSearchModal: (mode = "search") =>
    set({ isOpen: true, mode, searchError: null }),

  setMode: (mode) => set({ mode, searchError: null }),

  setScopeCurrentProjectOnly: (onlyCurrent) =>
    set({ scopeCurrentProjectOnly: onlyCurrent }),

  closeSearchModal: () =>
    set({
      isOpen: false,
      query: "",
      results: null,
      searchError: null,
    }),

  runQuery: async (query, projectId = null) => {
    set({ query });
    if (!query.trim()) {
      set({ results: null, searchError: null });
      return;
    }
    try {
      const results = await tauriClient.searchWorkspace(query, projectId, 30);
      set({ results, searchError: null });
    } catch (err) {
      set({ searchError: extractErrorMessage(err) });
    }
  },

  loadHistory: async (projectId = null) => {
    try {
      const historyItems = await tauriClient.listRecentActivity(projectId, 50);
      set({ historyItems, searchError: null });
    } catch (err) {
      set({ searchError: extractErrorMessage(err) });
    }
  },
}));
