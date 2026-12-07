// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { emit } from "@tauri-apps/api/event";
import { create } from "zustand";

/* Session-scoped delete confirmation store with optional session mute toggle */

export const DELETE_MUTE_SYNC_EVENT = "workspace:delete_mute_changed";
const SESSION_STORAGE_KEY = "savetheplan.suppressDeleteWarningsForSession";

export type DeleteSeverity = "critical" | "standard";

export interface DeleteConfirmRequest {
  title: string;
  targetName: string;
  description: string;
  confirmLabel?: string;
  severity?: DeleteSeverity;
  onConfirm: () => Promise<void> | void;
}

function readInitialSessionMute(): boolean {
  try {
    return window.sessionStorage.getItem(SESSION_STORAGE_KEY) === "1";
  } catch {
    return false;
  }
}

function persistSessionMute(muted: boolean): void {
  try {
    if (muted) {
      window.sessionStorage.setItem(SESSION_STORAGE_KEY, "1");
    } else {
      window.sessionStorage.removeItem(SESSION_STORAGE_KEY);
    }
  } catch {
    /* Safe fallback if sessionStorage is unavailable */
  }
}

interface DeleteConfirmStoreState {
  pendingRequest: DeleteConfirmRequest | null;
  suppressForSession: boolean;
  isExecuting: boolean;

  requestDeleteConfirm: (request: DeleteConfirmRequest) => void;
  cancelDeleteConfirm: () => void;
  confirmPendingDelete: (muteForRestOfSession: boolean) => Promise<void>;
  setSuppressForSession: (muted: boolean, broadcast?: boolean) => void;
}

export const useDeleteConfirmStore = create<DeleteConfirmStoreState>()(
  (set, get) => ({
    pendingRequest: null,
    suppressForSession: readInitialSessionMute(),
    isExecuting: false,

    requestDeleteConfirm: (request) => {
      if (get().suppressForSession) {
        void Promise.resolve(request.onConfirm());
        return;
      }
      set({ pendingRequest: request, isExecuting: false });
    },

    cancelDeleteConfirm: () => {
      if (get().isExecuting) {
        return;
      }
      set({ pendingRequest: null, isExecuting: false });
    },

    confirmPendingDelete: async (muteForRestOfSession: boolean) => {
      const current = get().pendingRequest;
      if (!current || get().isExecuting) {
        return;
      }

      if (muteForRestOfSession) {
        get().setSuppressForSession(true, true);
      }

      set({ isExecuting: true });
      try {
        await Promise.resolve(current.onConfirm());
      } finally {
        set({ pendingRequest: null, isExecuting: false });
      }
    },

    setSuppressForSession: (muted: boolean, broadcast = true) => {
      persistSessionMute(muted);
      set({ suppressForSession: muted });
      if (broadcast) {
        void emit(DELETE_MUTE_SYNC_EVENT, muted).catch(() => {
          /* Non-fatal outside Tauri shell */
        });
      }
    },
  }),
);
