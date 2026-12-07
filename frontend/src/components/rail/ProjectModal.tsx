// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useMemo, useState } from "react";
import { useI18n } from "../../i18n";
import {
  extractErrorMessage,
  tauriClient,
  toLocalAssetUrl,
} from "../../ipc/tauriClient";
import { useProjectStore } from "../../stores/useProjectStore";
import { useThemeStore } from "../../stores/useThemeStore";
import {
  buildProjectBadgeGradient,
  hexToRgba,
  pickReadableForeground,
} from "../../theme/applyThemeVariables";
import {
  DEFAULT_THEME_PRESET,
  PRESET_STUDIO_METADATA,
  PROJECT_BADGE_SWATCHES,
  type PresetFilterCategory,
} from "../../theme/colorPresets";
import { generateProjectInitials } from "../../utils/projectInitials";
import {
  CheckIcon,
  CloseIcon,
  ImageIcon,
  PaletteIcon,
} from "../icons/LocalIcons";

export const ProjectModal: React.FC = () => {
  const { t } = useI18n();
  const isOpen = useProjectStore((s) => s.isProjectModalOpen);
  const editingProject = useProjectStore((s) => s.editingProject);
  const closeProjectModal = useProjectStore((s) => s.closeProjectModal);
  const createProject = useProjectStore((s) => s.createProject);
  const updateProject = useProjectStore((s) => s.updateProject);

  const presets = useThemeStore((s) => s.presets);
  const globalSettings = useThemeStore((s) => s.settings);

  const [name, setName] = useState("");
  const [customInitials, setCustomInitials] = useState("");
  const [bgHex, setBgHex] = useState("#3B82F6");
  const [pickedImagePath, setPickedImagePath] = useState<string | null>(null);
  const [clearExistingIcon, setClearExistingIcon] = useState(false);
  const [serverPresetId, setServerPresetId] = useState<string>("");
  const [themeFilter, setThemeFilter] = useState<PresetFilterCategory>("all");
  const [localError, setLocalError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  useEffect(() => {
    if (isOpen) {
      setThemeFilter("all");
      if (editingProject) {
        setName(editingProject.name);
        const autoForExisting = generateProjectInitials(editingProject.name);
        setCustomInitials(
          editingProject.initials !== autoForExisting
            ? editingProject.initials
            : "",
        );
        setBgHex(editingProject.iconBgHex || "#252830");
        setPickedImagePath(null);
        setClearExistingIcon(false);
        setServerPresetId(editingProject.themePresetId ?? "");
      } else {
        setName("");
        setCustomInitials("");
        setBgHex("#3B82F6");
        setPickedImagePath(null);
        setClearExistingIcon(false);
        setServerPresetId("");
      }
      setLocalError(null);
    }
  }, [isOpen, editingProject]);

  const globalPreset = useMemo(
    () =>
      presets.find((p) => p.id === globalSettings.activePresetId) ??
      presets[0] ??
      DEFAULT_THEME_PRESET,
    [presets, globalSettings.activePresetId],
  );

  const previewPreset = useMemo(() => {
    if (!serverPresetId) {
      return globalPreset;
    }
    return presets.find((p) => p.id === serverPresetId) ?? globalPreset;
  }, [presets, serverPresetId, globalPreset]);

  const visiblePresets = useMemo(() => {
    if (themeFilter === "all") {
      return presets;
    }
    return presets.filter((preset) => {
      const meta = PRESET_STUDIO_METADATA[preset.id];
      return meta ? meta.category === themeFilter : true;
    });
  }, [presets, themeFilter]);

  if (!isOpen) {
    return null;
  }

  const activePreviewPath = pickedImagePath
    ? pickedImagePath
    : !clearExistingIcon && editingProject?.iconImagePath
      ? editingProject.iconImagePath
      : null;

  const displayName = name.trim() || t("projectModal.newProjectFallback");
  const autoInitials = generateProjectInitials(displayName);
  const effectiveInitials = generateProjectInitials(displayName, customInitials);
  const badgeTextColor = pickReadableForeground(bgHex);

  const handlePickImage = async () => {
    try {
      const selected = await tauriClient.pickLocalImage(
        t("projectModal.pickImageTitle"),
      );
      if (selected) {
        setPickedImagePath(selected);
        setClearExistingIcon(false);
      }
    } catch (err) {
      setLocalError(extractErrorMessage(err));
    }
  };

  const handleHexInputChange = (raw: string) => {
    const trimmed = raw.trim();
    const withHash = trimmed.startsWith("#") ? trimmed : `#${trimmed}`;
    if (/^#[0-9A-Fa-f]{6}$/.test(withHash)) {
      setBgHex(withHash.toUpperCase());
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) {
      setLocalError(t("projectModal.nameRequired"));
      return;
    }

    const cleanedInitials = customInitials.trim() || null;

    setIsSubmitting(true);
    setLocalError(null);
    try {
      if (editingProject) {
        await updateProject({
          id: editingProject.id,
          name: trimmed,
          initials: cleanedInitials,
          iconImageSourcePath: pickedImagePath,
          clearCustomIcon: clearExistingIcon,
          iconBgHex: bgHex,
          themePresetId: serverPresetId || null,
          themeAccentHex:
            serverPresetId === (editingProject.themePresetId ?? "")
              ? editingProject.themeAccentHex
              : null,
          themeCornerStyle: editingProject.themeCornerStyle,
          themeGradientMode: editingProject.themeGradientMode,
          updateThemeFields: true,
          overviewMarkdown: editingProject.overviewMarkdown,
          sortOrder: editingProject.sortOrder,
          isArchived: editingProject.isArchived,
        });
      } else {
        await createProject({
          name: trimmed,
          initials: cleanedInitials,
          iconImageSourcePath: pickedImagePath,
          iconBgHex: bgHex,
          themePresetId: serverPresetId || null,
          overviewMarkdown: null,
        });
      }
    } catch (err) {
      setLocalError(extractErrorMessage(err));
    } finally {
      setIsSubmitting(false);
    }
  };

  const filterTabs: { id: PresetFilterCategory; label: string }[] = [
    { id: "all", label: t("theme.filterAll") },
    { id: "oled", label: t("theme.filterOled") },
    { id: "dark", label: t("theme.filterDark") },
    { id: "warm_dark", label: t("theme.filterWarmDark") },
  ];

  return (
    <div className="modal-backdrop" onClick={closeProjectModal}>
      <div
        className="modal-card is-xxl"
        style={{ maxWidth: "920px" }}
        role="dialog"
        aria-modal="true"
        aria-label={
          editingProject
            ? t("projectModal.editTitle")
            : t("projectModal.createTitle")
        }
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div>
            <h2 className="modal-title">
              {editingProject
                ? t("projectModal.editTitle")
                : t("projectModal.createTitle")}
            </h2>
            <div
              style={{
                fontSize: "11.5px",
                color: "var(--text-muted)",
                marginTop: "2px",
              }}
            >
              {t("projectModal.subtitle")}
            </div>
          </div>
          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.close")}
            onClick={closeProjectModal}
          >
            <CloseIcon size={15} />
          </button>
        </div>

        <form onSubmit={handleSubmit}>
          <div className="modal-body project-modal-split-body">
            {localError && (
              <div className="form-error" style={{ gridColumn: "1 / -1" }}>
                {localError}
              </div>
            )}

            {/* Left Column: Server Identity & Badge */}
            <div className="project-modal-left-col">
              <div
                style={{
                  display: "grid",
                  gridTemplateColumns: "1fr 112px",
                  gap: "10px",
                }}
              >
                <div className="form-field">
                  <label className="form-label" htmlFor="project_name_input">
                    {t("projectModal.nameLabel")}
                  </label>
                  <input
                    id="project_name_input"
                    type="text"
                    className="form-input"
                    placeholder={t("projectModal.namePlaceholder")}
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    autoFocus
                  />
                </div>

                <div className="form-field">
                  <label className="form-label" htmlFor="project_initials_input">
                    {t("projectModal.badgeTextLabel")}
                  </label>
                  <input
                    id="project_initials_input"
                    type="text"
                    maxLength={4}
                    className="form-input tabular-nums"
                    style={{ textTransform: "uppercase", fontWeight: 700 }}
                    placeholder={autoInitials}
                    value={customInitials}
                    onChange={(e) => setCustomInitials(e.target.value)}
                  />
                </div>
              </div>

              <div className="form-field">
                <span className="form-label">
                  {t("projectModal.badgeColorLabel")}
                </span>

                <div className="project-badge-editor-row">
                  <button
                    type="button"
                    className="rail-project-btn is-active"
                    style={{
                      width: "46px",
                      height: "46px",
                      fontSize: "15px",
                      background: activePreviewPath
                        ? "transparent"
                        : buildProjectBadgeGradient(bgHex),
                      color: badgeTextColor,
                      borderColor: previewPreset.accentHex,
                      flexShrink: 0,
                    }}
                    title={t("projectModal.uploadImage")}
                    onClick={() => {
                      void handlePickImage();
                    }}
                  >
                    {activePreviewPath ? (
                      <img
                        src={toLocalAssetUrl(activePreviewPath)}
                        alt={displayName}
                        className="rail-project-img"
                      />
                    ) : (
                      <span>{effectiveInitials}</span>
                    )}
                  </button>

                  <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
                    <button
                      type="button"
                      className="composer-mini-btn"
                      onClick={() => {
                        void handlePickImage();
                      }}
                    >
                      <ImageIcon size={13} />
                      <span>
                        {activePreviewPath
                          ? t("projectModal.changeImage")
                          : t("projectModal.uploadImage")}
                      </span>
                    </button>

                    {activePreviewPath && (
                      <button
                        type="button"
                        className="composer-mini-btn"
                        onClick={() => {
                          setPickedImagePath(null);
                          setClearExistingIcon(true);
                        }}
                      >
                        {t("projectModal.removeImage")}
                      </button>
                    )}
                  </div>
                </div>

                <div className="project-swatch-grid">
                  {PROJECT_BADGE_SWATCHES.map((swatch) => {
                    const selected =
                      bgHex.toUpperCase() === swatch.toUpperCase();
                    return (
                      <button
                        key={swatch}
                        type="button"
                        title={swatch}
                        className={`project-badge-swatch ${selected ? "is-active" : ""}`}
                        style={{
                          background: buildProjectBadgeGradient(swatch),
                          color: pickReadableForeground(swatch),
                        }}
                        onClick={() => setBgHex(swatch)}
                      >
                        {selected && <CheckIcon size={12} />}
                      </button>
                    );
                  })}

                  <label
                    className="project-badge-swatch is-custom-picker"
                    title={bgHex}
                    style={{
                      background: buildProjectBadgeGradient(bgHex),
                      color: badgeTextColor,
                    }}
                  >
                    <span style={{ fontSize: "10px", fontWeight: 800 }}>#</span>
                    <input
                      type="color"
                      value={bgHex}
                      onChange={(e) => handleHexInputChange(e.target.value)}
                      style={{
                        position: "absolute",
                        inset: 0,
                        opacity: 0,
                        cursor: "pointer",
                      }}
                    />
                  </label>
                </div>
              </div>

              {/* Full Interactive Server Theme Live Preview */}
              <div className="form-field" style={{ marginTop: "auto" }}>
                <span className="form-label">
                  {t("projectModal.designLiveLabel")} ·{" "}
                  <strong style={{ color: previewPreset.accentHex }}>
                    {serverPresetId
                      ? previewPreset.name
                      : `${t("projectModal.designFollowGlobal")} (${globalPreset.name})`}
                  </strong>
                </span>

                <div
                  className="project-theme-preview-window"
                  style={{
                    backgroundColor: previewPreset.bgPrimaryHex,
                    borderColor: previewPreset.borderSubtleHex,
                  }}
                >
                  <div
                    className="project-theme-preview-rail"
                    style={{
                      backgroundColor: previewPreset.bgRailHex,
                      borderColor: previewPreset.borderSubtleHex,
                    }}
                  >
                    <div
                      className="project-theme-preview-badge"
                      style={{
                        background: activePreviewPath
                          ? "transparent"
                          : buildProjectBadgeGradient(bgHex),
                        color: badgeTextColor,
                        borderColor: previewPreset.accentHex,
                      }}
                    >
                      {activePreviewPath ? (
                        <img
                          src={toLocalAssetUrl(activePreviewPath)}
                          alt={displayName}
                          className="rail-project-img"
                        />
                      ) : (
                        <span>{effectiveInitials}</span>
                      )}
                    </div>
                  </div>

                  <div
                    className="project-theme-preview-sidebar"
                    style={{
                      backgroundColor: previewPreset.bgSidebarHex,
                      borderColor: previewPreset.borderSubtleHex,
                    }}
                  >
                    <div
                      style={{
                        padding: "7px 8px",
                        borderBottom: `1px solid ${previewPreset.borderSubtleHex}`,
                        fontSize: "12px",
                        fontWeight: 700,
                        color: previewPreset.textPrimaryHex,
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                      }}
                    >
                      {displayName}
                    </div>
                    <div
                      style={{
                        padding: "6px",
                        display: "flex",
                        flexDirection: "column",
                        gap: "4px",
                      }}
                    >
                      <div
                        style={{
                          padding: "4px 6px",
                          borderRadius: "var(--radius-sm)",
                          backgroundColor: hexToRgba(previewPreset.accentHex, 0.16),
                          border: `1px solid ${hexToRgba(previewPreset.accentHex, 0.44)}`,
                          color: previewPreset.accentHex,
                          fontSize: "10.5px",
                          fontWeight: 700,
                        }}
                      >
                        {t("projectModal.previewChannelPlan")}
                      </div>
                      <div
                        style={{
                          padding: "3px 6px",
                          borderRadius: "var(--radius-sm)",
                          backgroundColor: previewPreset.bgElevatedHex,
                          color: previewPreset.textPrimaryHex,
                          fontSize: "10.5px",
                          fontWeight: 600,
                        }}
                      >
                        # {t("projectModal.previewChannelGeneral")}
                      </div>
                      <div
                        style={{
                          padding: "3px 6px",
                          color: previewPreset.textSecondaryHex,
                          fontSize: "10.5px",
                        }}
                      >
                        # {t("projectModal.previewChannelNotes")}
                      </div>
                    </div>
                  </div>

                  <div className="project-theme-preview-stage">
                    <div
                      style={{
                        padding: "8px 9px",
                        borderRadius: "var(--radius-sm)",
                        backgroundColor: previewPreset.bgElevatedHex,
                        border: `1px solid ${previewPreset.borderSubtleHex}`,
                        display: "flex",
                        flexDirection: "column",
                        gap: "5px",
                      }}
                    >
                      <div style={{ display: "flex", gap: "5px", alignItems: "center" }}>
                        <span
                          style={{
                            padding: "1px 5px",
                            borderRadius: "var(--radius-sm)",
                            backgroundColor: hexToRgba(previewPreset.accentHex, 0.16),
                            border: `1px solid ${hexToRgba(previewPreset.accentHex, 0.44)}`,
                            color: previewPreset.accentHex,
                            fontSize: "9.5px",
                            fontWeight: 700,
                          }}
                        >
                          {previewPreset.name}
                        </span>
                      </div>
                      <div
                        style={{
                          fontSize: "11px",
                          lineHeight: 1.4,
                          color: previewPreset.textPrimaryHex,
                        }}
                      >
                        {t("projectModal.previewSampleText")}
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </div>

            {/* Right Column: Full Visual Theme Selector */}
            <div className="project-modal-right-col">
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "8px",
                  flexWrap: "wrap",
                }}
              >
                <span
                  className="form-label"
                  style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}
                >
                  <PaletteIcon size={13} />
                  <span>{t("projectModal.designSectionTitle")}</span>
                </span>

                <div className="segmented-tabs">
                  {filterTabs.map((tab) => (
                    <button
                      key={tab.id}
                      type="button"
                      className={`segmented-tab-btn ${themeFilter === tab.id ? "is-active" : ""}`}
                      onClick={() => setThemeFilter(tab.id)}
                    >
                      {tab.label}
                    </button>
                  ))}
                </div>
              </div>

              {!globalSettings.serverThemesEnabled && (
                <div className="form-warning" style={{ fontSize: "11.5px" }}>
                  {t("projectModal.designServerDisabledNote")}
                </div>
              )}

              <div className="project-theme-picker-grid">
                {/* Follow Global Theme Card */}
                <button
                  type="button"
                  className={`project-theme-card ${serverPresetId === "" ? "is-active" : ""}`}
                  onClick={() => setServerPresetId("")}
                >
                  <div className="preset-mini-window" style={{ height: "36px" }}>
                    <div style={{ backgroundColor: globalPreset.bgRailHex }} />
                    <div style={{ backgroundColor: globalPreset.bgSidebarHex }} />
                    <div
                      style={{
                        backgroundColor: globalPreset.bgPrimaryHex,
                        padding: "5px",
                        display: "flex",
                        alignItems: "center",
                        gap: "4px",
                      }}
                    >
                      <span
                        style={{
                          height: "6px",
                          width: "55%",
                          borderRadius: "2px",
                          backgroundColor: globalPreset.accentHex,
                        }}
                      />
                    </div>
                  </div>
                  {serverPresetId === "" && (
                    <span className="preset-check-badge">
                      <CheckIcon size={11} />
                    </span>
                  )}
                  <div className="project-theme-card-title">
                    {t("projectModal.designFollowGlobal")}
                  </div>
                  <div className="project-theme-card-sub">
                    {globalPreset.name}
                  </div>
                </button>

                {visiblePresets.map((preset) => {
                  const isSelected = serverPresetId === preset.id;
                  return (
                    <button
                      key={preset.id}
                      type="button"
                      className={`project-theme-card ${isSelected ? "is-active" : ""}`}
                      onClick={() => setServerPresetId(preset.id)}
                    >
                      <div className="preset-mini-window" style={{ height: "36px" }}>
                        <div style={{ backgroundColor: preset.bgRailHex }} />
                        <div
                          style={{
                            backgroundColor: preset.bgSidebarHex,
                            padding: "4px 3px",
                            display: "flex",
                            flexDirection: "column",
                            gap: "2px",
                          }}
                        >
                          <div
                            style={{
                              height: "3px",
                              borderRadius: "1px",
                              backgroundColor: preset.accentHex,
                              width: "80%",
                            }}
                          />
                          <div
                            style={{
                              height: "3px",
                              borderRadius: "1px",
                              backgroundColor: preset.textMutedHex,
                              opacity: 0.45,
                              width: "60%",
                            }}
                          />
                        </div>
                        <div
                          style={{
                            backgroundColor: preset.bgPrimaryHex,
                            padding: "4px",
                            display: "flex",
                            flexDirection: "column",
                            justifyContent: "space-between",
                          }}
                        >
                          <div
                            style={{
                              height: "10px",
                              borderRadius: "2px",
                              backgroundColor: preset.bgElevatedHex,
                              border: `1px solid ${preset.borderSubtleHex}`,
                            }}
                          />
                          <div
                            style={{
                              height: "5px",
                              width: "45%",
                              borderRadius: "2px",
                              backgroundColor: preset.accentHex,
                            }}
                          />
                        </div>
                      </div>

                      {isSelected && (
                        <span className="preset-check-badge">
                          <CheckIcon size={11} />
                        </span>
                      )}

                      <div className="project-theme-card-title">
                        {preset.name}
                      </div>
                      <div style={{ display: "flex", gap: "4px" }}>
                        {[
                          preset.bgRailHex,
                          preset.bgElevatedHex,
                          preset.textPrimaryHex,
                          preset.accentHex,
                        ].map((hex, i) => (
                          <span
                            key={`${preset.id}_sw_${i}`}
                            style={{
                              width: "9px",
                              height: "9px",
                              borderRadius: "50%",
                              backgroundColor: hex,
                              border: "1px solid rgba(128,128,128,0.38)",
                            }}
                          />
                        ))}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>

          <div className="modal-footer">
            <button
              type="button"
              className="btn-secondary"
              onClick={closeProjectModal}
            >
              {t("common.cancel")}
            </button>
            <button
              type="submit"
              className="btn-primary-gold"
              disabled={isSubmitting}
            >
              {editingProject
                ? t("projectModal.saveBtn")
                : t("projectModal.createBtn")}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
