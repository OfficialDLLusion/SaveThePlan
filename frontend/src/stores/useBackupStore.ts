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
import type {
  BackupSnapshot,
  BackupTarget,
  NewBackupTargetInput,
  UpdateBackupTargetInput,
} from "../types/backup";

interface BackupStoreState {
  targets: BackupTarget[];
  snapshotsByTarget: Record<string, BackupSnapshot[]>;
  isBackupModalOpen: boolean;
  isRunningBackup: boolean;
  backupError: string | null;

  openBackupModal: () => Promise<void>;
  closeBackupModal: () => void;
  loadTargets: () => Promise<void>;
  loadSnapshots: (targetId: string) => Promise<void>;
  createTarget: (input: NewBackupTargetInput) => Promise<BackupTarget>;
  updateTarget: (input: UpdateBackupTargetInput) => Promise<BackupTarget>;
  deleteTarget: (targetId: string) => Promise<void>;
  runTargetNow: (targetId: string) => Promise<void>;
  runAllNow: () => Promise<void>;
}

export const useBackupStore = create<BackupStoreState>()((set, get) => ({
  targets: [],
  snapshotsByTarget: {},
  isBackupModalOpen: false,
  isRunningBackup: false,
  backupError: null,

  openBackupModal: async () => {
    set({ isBackupModalOpen: true, backupError: null });
    await get().loadTargets();
  },

  closeBackupModal: () => set({ isBackupModalOpen: false }),

  loadTargets: async () => {
    try {
      const targets = await tauriClient.listBackupTargets();
      set({ targets, backupError: null });
    } catch (err) {
      set({ backupError: extractErrorMessage(err) });
    }
  },

  loadSnapshots: async (targetId: string) => {
    try {
      const snapshots = await tauriClient.listBackupSnapshots(targetId, 30);
      set({
        snapshotsByTarget: {
          ...get().snapshotsByTarget,
          [targetId]: snapshots,
        },
      });
    } catch (err) {
      set({ backupError: extractErrorMessage(err) });
    }
  },

  createTarget: async (input) => {
    const created = await tauriClient.createBackupTarget(input);
    await get().loadTargets();
    return created;
  },

  updateTarget: async (input) => {
    const updated = await tauriClient.updateBackupTarget(input);
    await get().loadTargets();
    return updated;
  },

  deleteTarget: async (targetId) => {
    await tauriClient.deleteBackupTarget(targetId);
    await get().loadTargets();
  },

  runTargetNow: async (targetId) => {
    set({ isRunningBackup: true, backupError: null });
    try {
      await tauriClient.runBackupNow(targetId);
      await Promise.all([get().loadTargets(), get().loadSnapshots(targetId)]);
    } catch (err) {
      const message = extractErrorMessage(err);
      /* The card shows the failed status; loading the targets clears the error, so set it after */
      await get().loadTargets();
      set({ backupError: message });
    } finally {
      set({ isRunningBackup: false });
    }
  },

  runAllNow: async () => {
    set({ isRunningBackup: true, backupError: null });
    try {
      await tauriClient.runAllEnabledBackups();
      await get().loadTargets();
    } catch (err) {
      const message = extractErrorMessage(err);
      /* Every enabled target ran: reload so each card shows its new status, then name the failed
      ones (loading the targets clears the error, so it is set after) */
      await get().loadTargets();
      set({ backupError: message });
    } finally {
      set({ isRunningBackup: false });
    }
  },
}));
