// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useState } from "react";
import { useI18n } from "../../i18n";
import { extractErrorMessage, tauriClient } from "../../ipc/tauriClient";
import { useBackupStore } from "../../stores/useBackupStore";
import { useDeleteConfirmStore } from "../../stores/useDeleteConfirmStore";
import { useProjectStore } from "../../stores/useProjectStore";
import type { BackupTarget } from "../../types/backup";
import {
  CheckIcon,
  CloseIcon,
  EditIcon,
  FolderVaultIcon,
  PlayIcon,
  PlusIcon,
  RefreshIcon,
  TrashIcon,
} from "../icons/LocalIcons";

export const BackupManagerModal: React.FC = () => {
  const { t, formatDateTime } = useI18n();

  const isOpen = useBackupStore((s) => s.isBackupModalOpen);
  const targets = useBackupStore((s) => s.targets);
  const snapshotsByTarget = useBackupStore((s) => s.snapshotsByTarget);
  const isRunningBackup = useBackupStore((s) => s.isRunningBackup);
  const backupError = useBackupStore((s) => s.backupError);

  const closeBackupModal = useBackupStore((s) => s.closeBackupModal);
  const loadSnapshots = useBackupStore((s) => s.loadSnapshots);
  const createTarget = useBackupStore((s) => s.createTarget);
  const updateTarget = useBackupStore((s) => s.updateTarget);
  const deleteTarget = useBackupStore((s) => s.deleteTarget);
  const runTargetNow = useBackupStore((s) => s.runTargetNow);
  const runAllNow = useBackupStore((s) => s.runAllNow);
  const requestDeleteConfirm = useDeleteConfirmStore((s) => s.requestDeleteConfirm);

  const vaultStatus = useProjectStore((s) => s.vaultStatus);
  const openVaultInExplorer = useProjectStore((s) => s.openVaultInExplorer);
  const relocateVaultRoot = useProjectStore((s) => s.relocateVaultRoot);

  const [relocateCandidatePath, setRelocateCandidatePath] = useState("");
  const [relocateBusy, setRelocateBusy] = useState(false);
  const [vaultNotice, setVaultNotice] = useState<string | null>(null);
  const [localError, setLocalError] = useState<string | null>(null);

  const [isFormOpen, setIsFormOpen] = useState(false);
  const [editingTarget, setEditingTarget] = useState<BackupTarget | null>(null);
  const [label, setLabel] = useState("");
  const [targetPath, setTargetPath] = useState("");
  const [intervalMinutes, setIntervalMinutes] = useState("30");
  const [maxSnapshots, setMaxSnapshots] = useState("20");
  const [expandedTargetId, setExpandedTargetId] = useState<string | null>(null);

  if (!isOpen) {
    return null;
  }

  const openNewTargetForm = () => {
    setEditingTarget(null);
    setLabel("");
    setTargetPath("");
    setIntervalMinutes("30");
    setMaxSnapshots("20");
    setLocalError(null);
    setIsFormOpen(true);
  };

  const openEditTargetForm = (target: BackupTarget) => {
    setEditingTarget(target);
    setLabel(target.label);
    setTargetPath(target.targetPath);
    setIntervalMinutes(String(target.intervalMinutes));
    setMaxSnapshots(String(target.maxSnapshots));
    setLocalError(null);
    setIsFormOpen(true);
  };

  const handleBrowseBackupFolder = async () => {
    try {
      const picked = await tauriClient.pickLocalFolder(t("backup.destFolder"));
      if (picked) {
        setTargetPath(picked);
      }
    } catch (err) {
      setLocalError(extractErrorMessage(err));
    }
  };

  const handleBrowseVaultRelocation = async () => {
    try {
      const picked = await tauriClient.pickLocalFolder(t("backup.relocateBtn"));
      if (picked) {
        setRelocateCandidatePath(picked);
        setVaultNotice(null);
      }
    } catch (err) {
      setLocalError(extractErrorMessage(err));
    }
  };

  const handleExecuteRelocation = async () => {
    const dest = relocateCandidatePath.trim();
    if (!dest) {
      setLocalError(t("backup.relocateRequired"));
      return;
    }
    setRelocateBusy(true);
    setLocalError(null);
    setVaultNotice(null);
    try {
      await relocateVaultRoot(dest);
      setRelocateCandidatePath("");
      setVaultNotice(t("backup.relocatedNotice"));
    } catch (err) {
      setLocalError(extractErrorMessage(err));
    } finally {
      setRelocateBusy(false);
    }
  };

  const handleSubmitTargetForm = async (e: React.FormEvent) => {
    e.preventDefault();
    setLocalError(null);
    const cleanLabel = label.trim();
    const cleanPath = targetPath.trim();
    const parsedInterval = Number.parseInt(intervalMinutes, 10);
    const parsedMax = Number.parseInt(maxSnapshots, 10);

    if (!cleanLabel || !cleanPath) {
      setLocalError(t("backup.errLabelPath"));
      return;
    }
    if (Number.isNaN(parsedInterval) || parsedInterval < 5 || parsedInterval > 10080) {
      setLocalError(t("backup.errInterval"));
      return;
    }
    if (Number.isNaN(parsedMax) || parsedMax < 1 || parsedMax > 500) {
      setLocalError(t("backup.errMaxSnapshots"));
      return;
    }

    try {
      if (editingTarget) {
        await updateTarget({
          id: editingTarget.id,
          label: cleanLabel,
          targetPath: cleanPath,
          isEnabled: editingTarget.isEnabled,
          intervalMinutes: parsedInterval,
          maxSnapshots: parsedMax,
        });
      } else {
        await createTarget({
          label: cleanLabel,
          targetPath: cleanPath,
          intervalMinutes: parsedInterval,
          maxSnapshots: parsedMax,
        });
      }
      setIsFormOpen(false);
      setEditingTarget(null);
    } catch (err) {
      setLocalError(extractErrorMessage(err));
    }
  };

  const toggleSnapshotsDrawer = (targetId: string) => {
    if (expandedTargetId === targetId) {
      setExpandedTargetId(null);
    } else {
      setExpandedTargetId(targetId);
      void loadSnapshots(targetId);
    }
  };

  const formatTime = (epochMs: number | null): string => {
    if (!epochMs) {
      return t("common.never");
    }
    return formatDateTime(epochMs);
  };

  const formatBytes = (bytes: number): string => {
    if (bytes < 1024) {
      return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
      return `${(bytes / 1024).toFixed(1)} KB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  };

  return (
    <div className="modal-backdrop" onClick={closeBackupModal}>
      <div
        className="modal-card is-xxl"
        role="dialog"
        aria-modal="true"
        aria-label={t("backup.title")}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
            <h2 className="modal-title">{t("backup.title")}</h2>
            <span className="badge-green-local">{t("backup.verifiedBadge")}</span>
          </div>
          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.close")}
            onClick={closeBackupModal}
          >
            <CloseIcon size={16} />
          </button>
        </div>

        <div className="modal-body" style={{ gap: "18px" }}>
          {(localError || backupError) && (
            <div className="form-error">{localError ?? backupError}</div>
          )}

          <div className="surface-panel">
            <div className="surface-panel-header">
              <span className="surface-panel-title">
                {t("backup.vaultLocation")}
              </span>
              <button
                type="button"
                className="composer-mini-btn"
                onClick={() => {
                  void openVaultInExplorer();
                }}
              >
                <FolderVaultIcon size={14} />
                <span>{t("backup.openExplorer")}</span>
              </button>
            </div>

            <div className="surface-panel-body">
              <div style={{ fontSize: "12.5px", fontFamily: "var(--font-mono)", color: "var(--text-primary)", wordBreak: "break-all" }}>
                {vaultStatus?.activeVaultDir ?? t("backup.initializingVault")}
              </div>
              <div className="form-helper">
                {t("backup.sqliteIndex", {
                  path: vaultStatus?.sqliteIndexPath ?? "",
                })}
              </div>

              {vaultNotice && (
                <div style={{ display: "flex", alignItems: "center", gap: "6px", fontSize: "12px", color: "var(--success)", fontWeight: 600 }}>
                  <CheckIcon size={14} />
                  <span>{vaultNotice}</span>
                </div>
              )}

              <div style={{ display: "flex", alignItems: "center", flexWrap: "wrap", gap: "8px", marginTop: "4px" }}>
                <input
                  type="text"
                  className="form-input"
                  style={{ flex: 1, minWidth: "240px", height: "34px" }}
                  placeholder={t("backup.relocatePlaceholder")}
                  value={relocateCandidatePath}
                  onChange={(e) => setRelocateCandidatePath(e.target.value)}
                />
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: "34px" }}
                  onClick={() => {
                    void handleBrowseVaultRelocation();
                  }}
                >
                  {t("backup.browseFolder")}
                </button>
                <button
                  type="button"
                  className="btn-primary-gold"
                  style={{ height: "34px" }}
                  disabled={relocateBusy || !relocateCandidatePath.trim()}
                  onClick={() => {
                    void handleExecuteRelocation();
                  }}
                >
                  {t("backup.relocateBtn")}
                </button>
              </div>
            </div>
          </div>

          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: "10px" }}>
            <div>
              <h3 style={{ fontSize: "14px", fontWeight: 700 }}>
                {t("backup.targetsHeading")}
              </h3>
              <p className="form-helper">{t("backup.targetsDesc")}</p>
            </div>

            <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
              <button
                type="button"
                className="btn-secondary"
                disabled={isRunningBackup || targets.length === 0}
                onClick={() => {
                  void runAllNow();
                }}
              >
                <RefreshIcon size={14} />
                <span>
                  {isRunningBackup
                    ? t("backup.runningSnapshots")
                    : t("backup.backupAllNow")}
                </span>
              </button>

              <button
                type="button"
                className="btn-primary-gold"
                onClick={openNewTargetForm}
              >
                <PlusIcon size={15} />
                <span>{t("backup.addTarget")}</span>
              </button>
            </div>
          </div>

          {isFormOpen && (
            <form className="surface-panel" onSubmit={handleSubmitTargetForm}>
              <div className="surface-panel-header">
                <span className="surface-panel-title">
                  {editingTarget ? t("backup.editTarget") : t("backup.newTarget")}
                </span>
              </div>
              <div className="surface-panel-body">
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1.6fr", gap: "12px" }}>
                  <div className="form-field">
                    <label className="form-label">{t("backup.targetLabel")}</label>
                    <input
                      type="text"
                      className="form-input"
                      placeholder={t("backup.targetLabelPlaceholder")}
                      value={label}
                      onChange={(e) => setLabel(e.target.value)}
                    />
                  </div>

                  <div className="form-field">
                    <label className="form-label">{t("backup.destFolder")}</label>
                    <div style={{ display: "flex", gap: "8px" }}>
                      <input
                        type="text"
                        className="form-input"
                        style={{ flex: 1 }}
                        placeholder="D:\SaveThePlanBackups"
                        value={targetPath}
                        onChange={(e) => setTargetPath(e.target.value)}
                      />
                      <button
                        type="button"
                        className="btn-secondary"
                        onClick={() => {
                          void handleBrowseBackupFolder();
                        }}
                      >
                        {t("common.choose")}
                      </button>
                    </div>
                  </div>
                </div>

                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "12px" }}>
                  <div className="form-field">
                    <label className="form-label">{t("backup.intervalLabel")}</label>
                    <input
                      type="number"
                      min={5}
                      max={10080}
                      className="form-input tabular-nums"
                      value={intervalMinutes}
                      onChange={(e) => setIntervalMinutes(e.target.value)}
                    />
                  </div>

                  <div className="form-field">
                    <label className="form-label">
                      {t("backup.maxSnapshotsLabel")}
                    </label>
                    <input
                      type="number"
                      min={1}
                      max={500}
                      className="form-input tabular-nums"
                      value={maxSnapshots}
                      onChange={(e) => setMaxSnapshots(e.target.value)}
                    />
                  </div>
                </div>

                <div style={{ display: "flex", justifyContent: "flex-end", gap: "8px" }}>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => {
                      setIsFormOpen(false);
                      setEditingTarget(null);
                    }}
                  >
                    {t("common.cancel")}
                  </button>
                  <button type="submit" className="btn-primary-gold">
                    {editingTarget
                      ? t("backup.saveTarget")
                      : t("backup.createTarget")}
                  </button>
                </div>
              </div>
            </form>
          )}

          {targets.length === 0 ? (
            <div className="surface-panel">
              <div className="surface-panel-body" style={{ textAlign: "center", padding: "28px 16px" }}>
                <div style={{ fontWeight: 700, fontSize: "14px", color: "var(--text-primary)" }}>
                  {t("backup.noTargetsTitle")}
                </div>
                <p className="form-helper">{t("backup.noTargetsDesc")}</p>
              </div>
            </div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
              {targets.map((target) => {
                const snapshots = snapshotsByTarget[target.id] ?? [];
                const isExpanded = expandedTargetId === target.id;

                return (
                  <div key={target.id} className="surface-panel">
                    <div className="surface-panel-body" style={{ gap: "10px" }}>
                      <div
                        style={{
                          display: "flex",
                          alignItems: "center",
                          justifyContent: "space-between",
                          flexWrap: "wrap",
                          gap: "10px",
                        }}
                      >
                        <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
                          <button
                            type="button"
                            role="switch"
                            aria-checked={target.isEnabled}
                            aria-label={target.label}
                            className={`fluent-switch ${target.isEnabled ? "is-on" : ""}`}
                            onClick={() => {
                              void updateTarget({
                                id: target.id,
                                label: target.label,
                                targetPath: target.targetPath,
                                isEnabled: !target.isEnabled,
                                intervalMinutes: target.intervalMinutes,
                                maxSnapshots: target.maxSnapshots,
                              }).catch((err) => setLocalError(extractErrorMessage(err)));
                            }}
                          >
                            <span className="fluent-switch-thumb" />
                          </button>

                          <div>
                            <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                              <span style={{ fontSize: "14px", fontWeight: 700, color: "var(--text-primary)" }}>
                                {target.label}
                              </span>
                              <span
                                className="meta-badge"
                                style={{
                                  padding: "1px 7px",
                                  fontSize: "10.5px",
                                  backgroundColor:
                                    target.lastStatus === "verified"
                                      ? "rgba(78, 163, 115, 0.16)"
                                      : target.lastStatus === "failed"
                                        ? "rgba(212, 102, 107, 0.16)"
                                        : "var(--bg-input)",
                                  color:
                                    target.lastStatus === "verified"
                                      ? "var(--success)"
                                      : target.lastStatus === "failed"
                                        ? "var(--danger)"
                                        : "var(--text-secondary)",
                                }}
                              >
                                {target.lastStatus.toUpperCase()}
                              </span>
                            </div>
                            <div style={{ fontSize: "12px", fontFamily: "var(--font-mono)", color: "var(--text-muted)", wordBreak: "break-all" }}>
                              {target.targetPath}
                            </div>
                          </div>
                        </div>

                        <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                          <button
                            type="button"
                            className="composer-mini-btn"
                            disabled={isRunningBackup}
                            onClick={() => {
                              void runTargetNow(target.id);
                            }}
                          >
                            <PlayIcon size={12} />
                            <span>{t("backup.backupNow")}</span>
                          </button>

                          <button
                            type="button"
                            className="composer-mini-btn"
                            onClick={() => toggleSnapshotsDrawer(target.id)}
                          >
                            <span>
                              {isExpanded
                                ? t("backup.hideHistory")
                                : t("backup.snapshots")}
                            </span>
                          </button>

                          <button
                            type="button"
                            className="icon-action-btn"
                            title={t("backup.editTarget")}
                            onClick={() => openEditTargetForm(target)}
                          >
                            <EditIcon size={14} />
                          </button>

                          <button
                            type="button"
                            className="icon-action-btn is-danger"
                            title={t("deleteConfirm.backupTitle")}
                            onClick={() => {
                              requestDeleteConfirm({
                                title: t("deleteConfirm.backupTitle"),
                                targetName: `${target.label} (${target.targetPath})`,
                                description: t("deleteConfirm.backupDesc"),
                                confirmLabel: t("deleteConfirm.backupConfirm"),
                                severity: "standard",
                                onConfirm: () =>
                                  deleteTarget(target.id).catch((err) =>
                                    setLocalError(extractErrorMessage(err)),
                                  ),
                              });
                            }}
                          >
                            <TrashIcon size={14} />
                          </button>
                        </div>
                      </div>

                      <div
                        className="tabular-nums"
                        style={{
                          display: "flex",
                          flexWrap: "wrap",
                          gap: "14px",
                          fontSize: "11.5px",
                          color: "var(--text-muted)",
                        }}
                      >
                        <span>
                          {t("backup.everyMin", { min: target.intervalMinutes })}
                        </span>
                        <span>·</span>
                        <span>
                          {t("backup.retains", { count: target.maxSnapshots })}
                        </span>
                        <span>·</span>
                        <span>
                          {t("backup.lastVerified", {
                            time: formatTime(target.lastVerifiedAt),
                          })}
                        </span>
                      </div>

                      {target.lastError && (
                        <div className="form-error">{target.lastError}</div>
                      )}

                      {isExpanded && (
                        <div
                          style={{
                            marginTop: "6px",
                            paddingTop: "10px",
                            borderTop: "1px solid var(--border-subtle)",
                            display: "flex",
                            flexDirection: "column",
                            gap: "6px",
                          }}
                        >
                          <div style={{ fontSize: "12px", fontWeight: 700, color: "var(--text-secondary)" }}>
                            {t("backup.snapshotHistory")}
                          </div>
                          {snapshots.length === 0 ? (
                            <div className="form-helper">
                              {t("backup.noSnapshots")}
                            </div>
                          ) : (
                            snapshots.map((snap) => (
                              <div
                                key={snap.id}
                                className="tabular-nums"
                                style={{
                                  display: "flex",
                                  alignItems: "center",
                                  justifyContent: "space-between",
                                  flexWrap: "wrap",
                                  gap: "8px",
                                  padding: "8px 10px",
                                  borderRadius: "var(--radius-sm)",
                                  backgroundColor: "var(--bg-elevated)",
                                  border: "1px solid var(--border-subtle)",
                                  fontSize: "12px",
                                }}
                              >
                                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                                  {snap.isHashVerified && (
                                    <span className="badge-green-local" style={{ fontSize: "10px", padding: "1px 6px" }}>
                                      BLAKE3 OK
                                    </span>
                                  )}
                                  <span style={{ fontFamily: "var(--font-mono)", fontWeight: 600 }}>
                                    {snap.snapshotFolderName}
                                  </span>
                                </div>

                                <div style={{ display: "flex", alignItems: "center", gap: "10px", color: "var(--text-muted)" }}>
                                  <span>
                                    {t("backup.copiedReused", {
                                      copied: snap.filesCopiedCount,
                                      reused: snap.filesReusedCount,
                                    })}
                                  </span>
                                  <span>·</span>
                                  <span>{formatBytes(snap.totalBytes)}</span>
                                  <span>·</span>
                                  <span style={{ fontFamily: "var(--font-mono)" }}>
                                    {snap.manifestBlake3Hash.slice(0, 12)}...
                                  </span>
                                  <span>·</span>
                                  <span>{formatTime(snap.createdAt)}</span>
                                </div>
                              </div>
                            ))
                          )}
                        </div>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="modal-footer">
          <button type="button" className="btn-secondary" onClick={closeBackupModal}>
            {t("common.close")}
          </button>
        </div>
      </div>
    </div>
  );
};
