// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useRef, useState } from "react";
import { LOCALE_OPTIONS, useI18n } from "../../i18n";
import { useBackupStore } from "../../stores/useBackupStore";
import { useDeleteConfirmStore } from "../../stores/useDeleteConfirmStore";
import { useProjectStore } from "../../stores/useProjectStore";
import { useSecurityStore } from "../../stores/useSecurityStore";
import { useSettingsStore } from "../../stores/useSettingsStore";
import { useThemeStore } from "../../stores/useThemeStore";
import {
  MAX_AUTO_LOCK_MINUTES,
  MAX_CLIPBOARD_CLEAR_SECONDS,
} from "../../types/security";
import {
  AlertTriangleIcon,
  BackupDriveIcon,
  CloseIcon,
  EyeOffShieldIcon,
  FolderVaultIcon,
  GlobeIcon,
  LockClosedIcon,
  PaletteIcon,
  SettingsGearIcon,
  ShieldLockIcon,
} from "../icons/LocalIcons";

interface ProtectionSwitchRowProps {
  title: string;
  description: string;
  checked: boolean;
  disabled?: boolean;
  onToggle: () => void;
}

/* One switchable protection: title, short explanation, Fluent switch */
const ProtectionSwitchRow: React.FC<ProtectionSwitchRowProps> = ({
  title,
  description,
  checked,
  disabled = false,
  onToggle,
}) => (
  <div
    style={{
      display: "flex",
      alignItems: "center",
      justifyContent: "space-between",
      gap: "12px",
    }}
  >
    <div style={{ minWidth: 0 }}>
      <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
        {title}
      </div>
      <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.35 }}>
        {description}
      </div>
    </div>
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={title}
      disabled={disabled}
      className={`fluent-switch ${checked ? "is-on" : ""}`}
      onClick={onToggle}
    >
      <span className="fluent-switch-thumb" />
    </button>
  </div>
);

interface ProtectionNumberRowProps {
  title: string;
  description: string;
  value: number;
  max: number;
  onCommit: (value: number) => void;
}

/* A whole number setting that is saved when the field loses focus or Enter is pressed */
const ProtectionNumberRow: React.FC<ProtectionNumberRowProps> = ({
  title,
  description,
  value,
  max,
  onCommit,
}) => {
  const [draft, setDraft] = useState(String(value));

  useEffect(() => {
    setDraft(String(value));
  }, [value]);

  const commit = () => {
    const parsed = Number.parseInt(draft.trim(), 10);
    const next = Number.isFinite(parsed) ? Math.min(Math.max(parsed, 0), max) : 0;
    setDraft(String(next));
    if (next !== value) {
      onCommit(next);
    }
  };

  return (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        gap: "12px",
      }}
    >
      <div style={{ minWidth: 0 }}>
        <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
          {title}
        </div>
        <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.35 }}>
          {description}
        </div>
      </div>
      <input
        type="number"
        inputMode="numeric"
        min={0}
        max={max}
        step={1}
        aria-label={title}
        className="form-input settings-number-input"
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            commit();
          }
        }}
      />
    </div>
  );
};

const PanelDivider: React.FC = () => (
  <div style={{ height: "1px", backgroundColor: "var(--border-subtle)" }} />
);

const STUDIO_WEBSITE_URL = "https://www.dllusion.com";
const STUDIO_YOUTUBE_URL =
  "https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg";
const STUDIO_GITHUB_URL =
  "https://github.com/OfficialDLLusion/SaveThePlan";

export const SettingsModal: React.FC = () => {
  const { t, locale } = useI18n();

  const isOpen = useSettingsStore((s) => s.isSettingsOpen);
  const closeSettings = useSettingsStore((s) => s.closeSettings);

  const vaultStatus = useProjectStore((s) => s.vaultStatus);
  const openVaultInExplorer = useProjectStore((s) => s.openVaultInExplorer);
  const themeSettings = useThemeStore((s) => s.settings);
  const patchThemeSettings = useThemeStore((s) => s.patchThemeSettings);
  const openThemeStudio = useThemeStore((s) => s.openThemeStudio);
  const openBackupModal = useBackupStore((s) => s.openBackupModal);
  const openSecurityModal = useSecurityStore((s) => s.openSecurityModal);
  const securitySettings = useSecurityStore((s) => s.securitySettings);
  const securityError = useSecurityStore((s) => s.securityError);
  const contentLocks = useSecurityStore((s) => s.contentLocks);
  const toggleScreenProtection = useSecurityStore((s) => s.toggleScreenProtection);
  const updateSecurityPreferences = useSecurityStore(
    (s) => s.updateSecurityPreferences,
  );
  const relockContent = useSecurityStore((s) => s.relockContent);
  const refreshSecuritySettings = useSecurityStore((s) => s.refreshSecuritySettings);

  const suppressDeleteWarnings = useDeleteConfirmStore(
    (s) => s.suppressForSession,
  );
  const setSuppressDeleteWarnings = useDeleteConfirmStore(
    (s) => s.setSuppressForSession,
  );

  const [copiedLink, setCopiedLink] = useState<
    "youtube" | "github" | "website" | null
  >(null);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  const copyStudioUrl = async (
    kind: "youtube" | "github" | "website",
    url: string,
  ): Promise<void> => {
    try {
      await navigator.clipboard.writeText(url);
      setCopiedLink(kind);
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
      copyTimerRef.current = window.setTimeout(() => {
        setCopiedLink(null);
        copyTimerRef.current = null;
      }, 1800);
    } catch {
      /* Clipboard unavailable in restricted context */
    }
  };

  useEffect(() => {
    if (isOpen) {
      void refreshSecuritySettings();
    }
  }, [isOpen, refreshSecuritySettings]);

  if (!isOpen) {
    return null;
  }

  const sec = securitySettings;
  const openItemCount =
    contentLocks.unlockedProjectIds.length + contentLocks.unlockedCategoryIds.length;

  return (
    <div className="modal-backdrop" onClick={closeSettings}>
      <div
        className="modal-card"
        style={{ maxWidth: "510px" }}
        role="dialog"
        aria-modal="true"
        aria-label={t("settings.title")}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
            <SettingsGearIcon size={15} />
            <h2 className="modal-title">{t("settings.title")}</h2>
          </div>

          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.close")}
            onClick={closeSettings}
          >
            <CloseIcon size={15} />
          </button>
        </div>

        <div className="modal-body" style={{ gap: "10px" }}>
          <div className="surface-panel">
            <div className="surface-panel-body" style={{ gap: "10px", padding: "10px 12px" }}>
              {/* Language Selector */}
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "12px",
                }}
              >
                <div style={{ display: "flex", alignItems: "flex-start", gap: "8px" }}>
                  <span style={{ marginTop: "2px", color: "var(--accent)" }}>
                    <GlobeIcon size={15} />
                  </span>
                  <div>
                    <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                      {t("settings.languageTitle")}
                    </div>
                    <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.35 }}>
                      {t("settings.languageDesc")}
                    </div>
                  </div>
                </div>
                <select
                  aria-label={t("settings.languageTitle")}
                  className="form-input"
                  style={{ width: "160px", height: "30px", flexShrink: 0 }}
                  value={locale}
                  onChange={(e) => {
                    void patchThemeSettings({ language: e.target.value });
                  }}
                >
                  {LOCALE_OPTIONS.map((opt) => (
                    <option key={opt.code} value={opt.code}>
                      {opt.nativeName}
                    </option>
                  ))}
                </select>
              </div>

              <div style={{ height: "1px", backgroundColor: "var(--border-subtle)" }} />

              {/* Channel Entry Counts Toggle */}
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "12px",
                }}
              >
                <div style={{ display: "flex", alignItems: "flex-start", gap: "8px" }}>
                  <span style={{ marginTop: "2px", color: "var(--accent)", fontFamily: "var(--font-mono)", fontWeight: 800, fontSize: "13px", width: "15px", textAlign: "center" }}>
                    #
                  </span>
                  <div>
                    <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                      {t("settings.entryCountsTitle")}
                    </div>
                    <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.35 }}>
                      {t("settings.entryCountsDesc")}
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={themeSettings.showChannelEntryCounts}
                  aria-label={t("settings.entryCountsTitle")}
                  className={`fluent-switch ${themeSettings.showChannelEntryCounts ? "is-on" : ""}`}
                  onClick={() => {
                    void patchThemeSettings({
                      showChannelEntryCounts: !themeSettings.showChannelEntryCounts,
                    });
                  }}
                >
                  <span className="fluent-switch-thumb" />
                </button>
              </div>

              <div style={{ height: "1px", backgroundColor: "var(--border-subtle)" }} />

              {/* Delete Confirmation Warnings */}
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "12px",
                }}
              >
                <div style={{ display: "flex", alignItems: "flex-start", gap: "8px" }}>
                  <span
                    style={{
                      marginTop: "2px",
                      color: suppressDeleteWarnings ? "var(--warning)" : "var(--accent)",
                    }}
                  >
                    <AlertTriangleIcon size={15} />
                  </span>
                  <div>
                    <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                      {t("settings.deleteWarningsTitle")}
                    </div>
                    <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.35 }}>
                      {suppressDeleteWarnings
                        ? t("settings.deleteWarningsMuted")
                        : t("settings.deleteWarningsActive")}
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={!suppressDeleteWarnings}
                  aria-label={t("settings.deleteWarningsTitle")}
                  className={`fluent-switch ${!suppressDeleteWarnings ? "is-on" : ""}`}
                  onClick={() => setSuppressDeleteWarnings(!suppressDeleteWarnings)}
                >
                  <span className="fluent-switch-thumb" />
                </button>
              </div>
            </div>
          </div>

          {sec && (
            <div className="surface-panel">
              <div className="surface-panel-body" style={{ gap: "10px", padding: "10px 12px" }}>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "8px",
                    fontSize: "11px",
                    fontWeight: 800,
                    letterSpacing: "0.06em",
                    textTransform: "uppercase",
                    color: "var(--text-secondary)",
                  }}
                >
                  <EyeOffShieldIcon size={15} />
                  <span>{t("settings.protectionTitle")}</span>
                </div>

                {securityError && (
                  <div className="form-error" role="alert">
                    {securityError}
                  </div>
                )}

                <ProtectionSwitchRow
                  title={t("settings.captureTitle")}
                  description={t("settings.captureDesc")}
                  checked={sec.screenProtectionEnabled}
                  onToggle={() => {
                    void toggleScreenProtection(!sec.screenProtectionEnabled);
                  }}
                />
                <PanelDivider />
                <ProtectionSwitchRow
                  title={t("settings.veilTitle")}
                  description={t("settings.veilDesc")}
                  checked={sec.privacyVeilEnabled}
                  onToggle={() => {
                    void updateSecurityPreferences({
                      privacyVeilEnabled: !sec.privacyVeilEnabled,
                    });
                  }}
                />
                <PanelDivider />
                <ProtectionNumberRow
                  title={t("settings.autoLockTitle")}
                  description={t("settings.autoLockDesc")}
                  value={sec.autoLockMinutes}
                  max={MAX_AUTO_LOCK_MINUTES}
                  onCommit={(value) => {
                    void updateSecurityPreferences({ autoLockMinutes: value });
                  }}
                />
                <ProtectionSwitchRow
                  title={t("settings.minimizeTitle")}
                  description={t("settings.minimizeDesc")}
                  checked={sec.lockOnMinimize}
                  onToggle={() => {
                    void updateSecurityPreferences({ lockOnMinimize: !sec.lockOnMinimize });
                  }}
                />
                <ProtectionSwitchRow
                  title={t("settings.sessionLockTitle")}
                  description={t("settings.sessionLockDesc")}
                  checked={sec.lockOnSessionLock}
                  onToggle={() => {
                    void updateSecurityPreferences({
                      lockOnSessionLock: !sec.lockOnSessionLock,
                    });
                  }}
                />
                <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.35 }}>
                  {t("settings.lockTargetsHint")}
                </div>
                <PanelDivider />
                <ProtectionNumberRow
                  title={t("settings.clipboardTitle")}
                  description={t("settings.clipboardDesc")}
                  value={sec.clipboardClearSeconds}
                  max={MAX_CLIPBOARD_CLEAR_SECONDS}
                  onCommit={(value) => {
                    void updateSecurityPreferences({ clipboardClearSeconds: value });
                  }}
                />
                <PanelDivider />
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: "10px",
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: "8px", minWidth: 0 }}>
                    <ShieldLockIcon size={15} />
                    <div>
                      <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                        {t("settings.appPasswordTitle")}
                      </div>
                      <div style={{ fontSize: "11px", color: "var(--text-muted)" }}>
                        {sec.passwordLockEnabled
                          ? t("settings.appPasswordOn")
                          : t("settings.appPasswordOff")}
                      </div>
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn-secondary"
                    style={{ height: "26px", padding: "0 10px", flexShrink: 0 }}
                    onClick={() => {
                      closeSettings();
                      void openSecurityModal();
                    }}
                  >
                    {t("settings.manage")}
                  </button>
                </div>
                <PanelDivider />
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: "10px",
                  }}
                >
                  <div style={{ display: "flex", alignItems: "flex-start", gap: "8px", minWidth: 0 }}>
                    <span style={{ marginTop: "2px" }}>
                      <LockClosedIcon size={15} />
                    </span>
                    <div>
                      <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                        {t("settings.itemLocksTitle")}
                      </div>
                      <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.35 }}>
                        {t("settings.itemLocksDesc", {
                          projects: contentLocks.lockedProjectIds.length,
                          channels: contentLocks.lockedCategoryIds.length,
                        })}
                      </div>
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn-secondary"
                    style={{ height: "26px", padding: "0 10px", flexShrink: 0 }}
                    disabled={openItemCount === 0}
                    onClick={() => {
                      void relockContent(null, null);
                    }}
                  >
                    {t("settings.relockAll")}
                  </button>
                </div>
              </div>
            </div>
          )}

          <div className="surface-panel">
            <div className="surface-panel-body" style={{ gap: "8px", padding: "10px 12px" }}>
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "10px",
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <PaletteIcon size={15} />
                  <div>
                    <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                      {t("settings.appearanceTitle")}
                    </div>
                    <div style={{ fontSize: "11px", color: "var(--text-muted)" }}>
                      {t("settings.appearanceDesc")}
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: "26px", padding: "0 10px" }}
                  onClick={() => {
                    closeSettings();
                    openThemeStudio("project");
                  }}
                >
                  {t("common.open")}
                </button>
              </div>

              <div style={{ height: "1px", backgroundColor: "var(--border-subtle)" }} />

              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "10px",
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <BackupDriveIcon size={15} />
                  <div>
                    <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                      {t("settings.backupsTitle")}
                    </div>
                    <div style={{ fontSize: "11px", color: "var(--text-muted)" }}>
                      {t("settings.backupsDesc")}
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: "26px", padding: "0 10px" }}
                  onClick={() => {
                    closeSettings();
                    void openBackupModal();
                  }}
                >
                  {t("common.open")}
                </button>
              </div>

              <div style={{ height: "1px", backgroundColor: "var(--border-subtle)" }} />

              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "10px",
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <ShieldLockIcon size={15} />
                  <div>
                    <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                      {t("settings.securityTitle")}
                    </div>
                    <div style={{ fontSize: "11px", color: "var(--text-muted)" }}>
                      {t("settings.securityDesc")}
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: "26px", padding: "0 10px" }}
                  onClick={() => {
                    closeSettings();
                    void openSecurityModal();
                  }}
                >
                  {t("common.open")}
                </button>
              </div>
            </div>
          </div>

          <div className="surface-panel">
            <div className="surface-panel-body" style={{ gap: "6px", padding: "10px 12px" }}>
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "8px",
                }}
              >
                <span style={{ fontSize: "11.5px", fontWeight: 700, color: "var(--text-secondary)" }}>
                  {t("settings.activeVault")}
                </span>
                <button
                  type="button"
                  className="composer-mini-btn"
                  style={{ height: "22px", fontSize: "11px" }}
                  onClick={() => {
                    void openVaultInExplorer();
                  }}
                >
                  <FolderVaultIcon size={12} />
                  <span>{t("common.open")}</span>
                </button>
              </div>
              <div
                style={{
                  fontSize: "11px",
                  fontFamily: "var(--font-mono)",
                  color: "var(--text-muted)",
                  wordBreak: "break-all",
                }}
              >
                {vaultStatus?.activeVaultDir ?? t("sidebar.localVault")}
              </div>
            </div>
          </div>

          <div className="surface-panel">
            <div className="surface-panel-body" style={{ gap: "7px", padding: "10px 12px" }}>
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "8px",
                  flexWrap: "wrap",
                }}
              >
                <div
                  style={{
                    display: "inline-flex",
                    alignItems: "center",
                    gap: "6px",
                    padding: "3px 9px",
                    borderRadius: "var(--radius-sm)",
                    backgroundColor: "#0E1016",
                    border: "1px solid #2C3140",
                  }}
                  aria-label="Studio DLLusion founded by .keng"
                >
                  <span
                    style={{
                      fontSize: "9.5px",
                      fontFamily: "var(--font-mono)",
                      fontWeight: 700,
                      letterSpacing: "0.08em",
                      color: "#9FA6B5",
                    }}
                  >
                    STUDIO
                  </span>
                  <span
                    style={{
                      fontSize: "13px",
                      fontWeight: 900,
                      letterSpacing: "-0.01em",
                    }}
                  >
                    <span style={{ color: "#FFFFFF" }}>DLL</span>
                    <span style={{ color: "#FF2A32" }}>usion</span>
                  </span>
                  <span
                    style={{
                      fontSize: "11px",
                      fontFamily: "var(--font-mono)",
                      fontWeight: 700,
                      color: "#D5DAE3",
                    }}
                  >
                    · .keng
                  </span>
                </div>

                <div style={{ display: "flex", alignItems: "center", gap: "5px", flexWrap: "wrap" }}>
                  <button
                    type="button"
                    className="composer-mini-btn"
                    style={{ height: "22px", fontSize: "11px" }}
                    title={STUDIO_WEBSITE_URL}
                    onClick={() => {
                      void copyStudioUrl("website", STUDIO_WEBSITE_URL);
                    }}
                  >
                    <span>
                      {copiedLink === "website"
                        ? t("settings.copiedWebsite")
                        : t("settings.copyWebsite")}
                    </span>
                  </button>
                  <button
                    type="button"
                    className="composer-mini-btn"
                    style={{ height: "22px", fontSize: "11px" }}
                    title={STUDIO_YOUTUBE_URL}
                    onClick={() => {
                      void copyStudioUrl("youtube", STUDIO_YOUTUBE_URL);
                    }}
                  >
                    <span>
                      {copiedLink === "youtube"
                        ? t("settings.copiedYoutube")
                        : t("settings.copyYoutube")}
                    </span>
                  </button>
                  <button
                    type="button"
                    className="composer-mini-btn"
                    style={{ height: "22px", fontSize: "11px" }}
                    title={STUDIO_GITHUB_URL}
                    onClick={() => {
                      void copyStudioUrl("github", STUDIO_GITHUB_URL);
                    }}
                  >
                    <span>
                      {copiedLink === "github"
                        ? t("settings.copiedGithub")
                        : t("settings.copyGithub")}
                    </span>
                  </button>
                </div>
              </div>

              <div style={{ fontSize: "11px", color: "var(--text-muted)", lineHeight: 1.45 }}>
                Free for everyone, never for corporate profit · www.dllusion.com · PolyForm Noncommercial 1.0.0 · © 2026{" "}
                <strong style={{ color: "var(--text-secondary)" }}>DLLusion / .keng</strong>
              </div>
            </div>
          </div>
        </div>

        <div className="modal-footer">
          <button
            type="button"
            className="btn-secondary"
            style={{ height: "28px" }}
            onClick={closeSettings}
          >
            {t("common.close")}
          </button>
        </div>
      </div>
    </div>
  );
};
