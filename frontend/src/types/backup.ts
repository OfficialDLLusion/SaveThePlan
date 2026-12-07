// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Multi Path Incremental Backup Target and Snapshot interfaces */

export type BackupTargetStatus = "idle" | "running" | "verified" | "failed";

export interface BackupTarget {
  id: string;
  label: string;
  targetPath: string;
  isEnabled: boolean;
  intervalMinutes: number;
  maxSnapshots: number;
  lastBackupAt: number | null;
  lastVerifiedAt: number | null;
  lastStatus: BackupTargetStatus;
  lastError: string;
  createdAt: number;
  updatedAt: number;
}

export interface NewBackupTargetInput {
  label: string;
  targetPath: string;
  intervalMinutes: number | null;
  maxSnapshots: number | null;
}

export interface UpdateBackupTargetInput {
  id: string;
  label: string;
  targetPath: string;
  isEnabled: boolean;
  intervalMinutes: number;
  maxSnapshots: number;
}

export interface BackupSnapshot {
  id: string;
  targetId: string;
  snapshotFolderName: string;
  manifestBlake3Hash: string;
  filesCopiedCount: number;
  filesReusedCount: number;
  totalBytes: number;
  isHashVerified: boolean;
  status: string;
  errorMessage: string;
  createdAt: number;
  verifiedAt: number | null;
}
