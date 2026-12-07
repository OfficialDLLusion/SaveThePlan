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
  AmbientSeedSummary,
  ContentLockKind,
  ContentLockState,
  ContentLockTarget,
  SecurityPreferencesInput,
  SecuritySettings,
  SentinelEndpointRecord,
} from "../types/security";

const EMPTY_CONTENT_LOCKS: ContentLockState = {
  lockedProjectIds: [],
  lockedCategoryIds: [],
  unlockedProjectIds: [],
  unlockedCategoryIds: [],
};

/* A project (server) that has a password which was not entered in this session */
export function isProjectClosed(
  locks: ContentLockState,
  projectId: string | null | undefined,
): boolean {
  return Boolean(
    projectId &&
      locks.lockedProjectIds.includes(projectId) &&
      !locks.unlockedProjectIds.includes(projectId),
  );
}

/* A channel that has its own password which was not entered in this session */
export function isCategoryClosed(
  locks: ContentLockState,
  categoryId: string | null | undefined,
): boolean {
  return Boolean(
    categoryId &&
      locks.lockedCategoryIds.includes(categoryId) &&
      !locks.unlockedCategoryIds.includes(categoryId),
  );
}

export function hasContentPassword(
  locks: ContentLockState,
  kind: ContentLockKind,
  targetId: string,
): boolean {
  return kind === "project"
    ? locks.lockedProjectIds.includes(targetId)
    : locks.lockedCategoryIds.includes(targetId);
}

interface SecurityStoreState {
  securitySettings: SecuritySettings | null;
  sentinelNodes: SentinelEndpointRecord[];
  lastSeedSummary: AmbientSeedSummary | null;
  isSecurityModalOpen: boolean;
  securityError: string | null;
  /* Mirrors the backend's lock rows and this session's opened items; refreshed on every
  security change event, the backend stays the source of truth and enforces the locks */
  contentLocks: ContentLockState;
  contentLockDialog: ContentLockTarget | null;

  initializeSecurity: () => Promise<SecuritySettings | null>;
  refreshSecuritySettings: () => Promise<SecuritySettings | null>;
  openSecurityModal: () => Promise<void>;
  closeSecurityModal: () => void;

  toggleScreenProtection: (enabled: boolean) => Promise<void>;
  updateSecurityPreferences: (patch: Partial<SecurityPreferencesInput>) => Promise<void>;
  lockForInactivity: () => Promise<void>;

  refreshContentLocks: () => Promise<void>;
  openContentLockDialog: (target: ContentLockTarget) => void;
  closeContentLockDialog: () => void;
  /* Reject with the backend text (wrong password, back-off wait, validation) */
  unlockContent: (kind: ContentLockKind, targetId: string, password: string) => Promise<void>;
  relockContent: (kind: ContentLockKind | null, targetId: string | null) => Promise<void>;
  setContentPassword: (
    kind: ContentLockKind,
    targetId: string,
    currentPassword: string | null,
    newPassword: string,
  ) => Promise<void>;
  removeContentPassword: (
    kind: ContentLockKind,
    targetId: string,
    currentPassword: string,
  ) => Promise<void>;
  /* The App Password Lock only hides the UI; files and the database on disk stay unencrypted */
  setAppPassword: (currentPassword: string | null, newPassword: string) => Promise<void>;
  removeAppPassword: (currentPassword: string) => Promise<void>;
  /* Rejects with the backend text, including the wait after repeated wrong passwords */
  unlockApp: (password: string) => Promise<SecuritySettings>;
  lockAppNow: () => Promise<void>;

  /* Synthetic decoy data: two fictional archived demo projects plus fake cache log files */
  applyAmbientSeed: () => Promise<AmbientSeedSummary>;
  removeAmbientSeed: () => Promise<void>;

  /* Decoy AI agent workspaces: fake files written into an empty folder; no agent or process runs */
  deploySentinelNode: (label: string, targetPath: string) => Promise<SentinelEndpointRecord>;
  refreshSentinelNode: (targetPath: string) => Promise<void>;
  /* Resolves to a notice when only the list entry could be removed, otherwise to null */
  removeSentinelNode: (targetPath: string) => Promise<string | null>;
}

export const useSecurityStore = create<SecurityStoreState>()((set, get) => ({
  securitySettings: null,
  sentinelNodes: [],
  lastSeedSummary: null,
  isSecurityModalOpen: false,
  securityError: null,
  contentLocks: EMPTY_CONTENT_LOCKS,
  contentLockDialog: null,

  initializeSecurity: async () => {
    try {
      const securitySettings = await tauriClient.getSecuritySettings();
      let sentinelNodes: SentinelEndpointRecord[] = [];
      let contentLocks = EMPTY_CONTENT_LOCKS;
      if (!securitySettings.isAppLocked) {
        sentinelNodes = await tauriClient.listSentinelNodes();
        contentLocks = await tauriClient.getContentLocks();
      }
      set({ securitySettings, sentinelNodes, contentLocks, securityError: null });
      return securitySettings;
    } catch (err) {
      set({ securityError: extractErrorMessage(err) });
      return null;
    }
  },

  refreshSecuritySettings: async () => {
    try {
      const securitySettings = await tauriClient.getSecuritySettings();
      const contentLocks = securitySettings.isAppLocked
        ? EMPTY_CONTENT_LOCKS
        : await tauriClient.getContentLocks();
      set({ securitySettings, contentLocks });
      return securitySettings;
    } catch {
      return null;
    }
  },

  openSecurityModal: async () => {
    set({ isSecurityModalOpen: true, securityError: null });
    try {
      const securitySettings = await tauriClient.getSecuritySettings();
      const sentinelNodes = securitySettings.isAppLocked
        ? []
        : await tauriClient.listSentinelNodes();
      set({ securitySettings, sentinelNodes });
    } catch (err) {
      set({ securityError: extractErrorMessage(err) });
    }
  },

  closeSecurityModal: () => set({ isSecurityModalOpen: false }),

  toggleScreenProtection: async (enabled: boolean) => {
    try {
      const securitySettings = await tauriClient.setScreenCaptureProtection(enabled);
      set({ securitySettings, securityError: null });
    } catch (err) {
      set({ securityError: extractErrorMessage(err) });
    }
  },

  updateSecurityPreferences: async (patch: Partial<SecurityPreferencesInput>) => {
    const current = get().securitySettings;
    if (!current) {
      return;
    }
    const input: SecurityPreferencesInput = {
      privacyVeilEnabled: current.privacyVeilEnabled,
      autoLockMinutes: current.autoLockMinutes,
      lockOnMinimize: current.lockOnMinimize,
      lockOnSessionLock: current.lockOnSessionLock,
      clipboardClearSeconds: current.clipboardClearSeconds,
      ...patch,
    };
    try {
      const securitySettings = await tauriClient.updateSecurityPreferences(input);
      set({ securitySettings, securityError: null });
    } catch (err) {
      set({ securityError: extractErrorMessage(err) });
    }
  },

  lockForInactivity: async () => {
    try {
      const securitySettings = await tauriClient.lockForInactivity();
      const contentLocks = securitySettings.isAppLocked
        ? EMPTY_CONTENT_LOCKS
        : await tauriClient.getContentLocks();
      set({ securitySettings, contentLocks });
    } catch {
      /* The next activity check retries */
    }
  },

  refreshContentLocks: async () => {
    try {
      const contentLocks = await tauriClient.getContentLocks();
      set({ contentLocks });
    } catch {
      /* Refused while the app itself is locked; the lock screen covers everything then */
    }
  },

  openContentLockDialog: (target: ContentLockTarget) =>
    set({ contentLockDialog: target }),
  closeContentLockDialog: () => set({ contentLockDialog: null }),

  unlockContent: async (kind: ContentLockKind, targetId: string, password: string) => {
    const contentLocks = await tauriClient.unlockContent(kind, targetId, password);
    set({ contentLocks });
  },

  relockContent: async (kind: ContentLockKind | null, targetId: string | null) => {
    try {
      const contentLocks = await tauriClient.relockContent(kind, targetId);
      set({ contentLocks, securityError: null });
    } catch (err) {
      set({ securityError: extractErrorMessage(err) });
    }
  },

  setContentPassword: async (
    kind: ContentLockKind,
    targetId: string,
    currentPassword: string | null,
    newPassword: string,
  ) => {
    const contentLocks = await tauriClient.setContentPassword(
      kind,
      targetId,
      currentPassword,
      newPassword,
    );
    set({ contentLocks });
  },

  removeContentPassword: async (
    kind: ContentLockKind,
    targetId: string,
    currentPassword: string,
  ) => {
    const contentLocks = await tauriClient.removeContentPassword(
      kind,
      targetId,
      currentPassword,
    );
    set({ contentLocks });
  },

  setAppPassword: async (currentPassword: string | null, newPassword: string) => {
    const securitySettings = await tauriClient.setAppPassword(
      currentPassword,
      newPassword,
    );
    set({ securitySettings, securityError: null });
  },

  removeAppPassword: async (currentPassword: string) => {
    const securitySettings = await tauriClient.removeAppPassword(currentPassword);
    set({ securitySettings, securityError: null });
  },

  unlockApp: async (password: string) => {
    const securitySettings = await tauriClient.unlockApp(password);
    const sentinelNodes = await tauriClient.listSentinelNodes();
    const contentLocks = await tauriClient.getContentLocks();
    set({ securitySettings, sentinelNodes, contentLocks, securityError: null });
    return securitySettings;
  },

  lockAppNow: async () => {
    try {
      const securitySettings = await tauriClient.lockAppNow();
      set({
        securitySettings,
        contentLocks: EMPTY_CONTENT_LOCKS,
        contentLockDialog: null,
        isSecurityModalOpen: false,
        securityError: null,
      });
    } catch (err) {
      set({ securityError: extractErrorMessage(err) });
    }
  },

  applyAmbientSeed: async () => {
    const summary = await tauriClient.applyAmbientWorkspaceSeed();
    const securitySettings = await tauriClient.getSecuritySettings();
    set({
      lastSeedSummary: summary,
      securitySettings,
      securityError: null,
    });
    return summary;
  },

  removeAmbientSeed: async () => {
    const securitySettings = await tauriClient.removeAmbientWorkspaceSeed();
    set({
      lastSeedSummary: null,
      securitySettings,
      securityError: null,
    });
  },

  deploySentinelNode: async (label: string, targetPath: string) => {
    const created = await tauriClient.deploySentinelNode(label, targetPath);
    const sentinelNodes = await tauriClient.listSentinelNodes();
    set({ sentinelNodes, securityError: null });
    return created;
  },

  refreshSentinelNode: async (targetPath: string) => {
    await tauriClient.refreshSentinelNode(targetPath);
    const sentinelNodes = await tauriClient.listSentinelNodes();
    set({ sentinelNodes, securityError: null });
  },

  removeSentinelNode: async (targetPath: string) => {
    const notice = await tauriClient.removeSentinelNode(targetPath);
    const sentinelNodes = await tauriClient.listSentinelNodes();
    set({ sentinelNodes, securityError: null });
    return notice ?? null;
  },
}));
