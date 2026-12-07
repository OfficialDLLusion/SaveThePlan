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
import { useProjectStore } from "../../stores/useProjectStore";
import { useThemeStore } from "../../stores/useThemeStore";
import {
  CATEGORY_THEME_SWATCHES,
  CUSTOM_ACCENT_SWATCHES,
  DEFAULT_THEME_PRESET,
  PRESET_STUDIO_METADATA,
  type PresetFilterCategory,
} from "../../theme/colorPresets";
import type {
  CornerStyle,
  GradientMode,
  ThemePreset,
  UiDensity,
} from "../../types/appearance";
import { CheckIcon, CloseIcon, PaletteIcon } from "../icons/LocalIcons";

export const ThemeStudioModal: React.FC = () => {
  const { t } = useI18n();

  const isOpen = useThemeStore((s) => s.isStudioOpen);
  const studioScope = useThemeStore((s) => s.studioScope);
  const setStudioScope = useThemeStore((s) => s.setStudioScope);
  const presets = useThemeStore((s) => s.presets);
  const settings = useThemeStore((s) => s.settings);
  const activeContext = useThemeStore((s) => s.activeContext);
  const themeError = useThemeStore((s) => s.themeError);
  const closeThemeStudio = useThemeStore((s) => s.closeThemeStudio);
  const patchThemeSettings = useThemeStore((s) => s.patchThemeSettings);

  const projects = useProjectStore((s) => s.projects);
  const activeProjectId = useProjectStore((s) => s.activeProjectId);
  const categoryGroups = useProjectStore((s) => s.categoryGroups);
  const categories = useProjectStore((s) => s.categories);
  const updateProjectTheme = useProjectStore((s) => s.updateProjectTheme);
  const setCategoryGroupColor = useProjectStore((s) => s.setCategoryGroupColor);
  const setCategoryColor = useProjectStore((s) => s.setCategoryColor);

  const activeProject = useMemo(
    () => projects.find((p) => p.id === activeProjectId) ?? null,
    [projects, activeProjectId],
  );

  const effectiveScope =
    settings.serverThemesEnabled && activeProject ? studioScope : "global";

  const hasProjectCustomTheme = Boolean(
    activeProject &&
      (activeProject.themePresetId ||
        activeProject.themeAccentHex ||
        activeProject.themeCornerStyle ||
        activeProject.themeGradientMode),
  );

  const displayedPresetId =
    effectiveScope === "project" && activeProject?.themePresetId
      ? activeProject.themePresetId
      : settings.activePresetId;

  const activePreset: ThemePreset = useMemo(
    () =>
      presets.find((p) => p.id === displayedPresetId) ??
      presets[0] ??
      DEFAULT_THEME_PRESET,
    [presets, displayedPresetId],
  );

  const displayedCustomAccent =
    effectiveScope === "project"
      ? activeProject?.themeAccentHex ?? null
      : settings.useCustomAccent
        ? settings.customAccentHex
        : null;

  const displayedCornerStyle: CornerStyle =
    effectiveScope === "project" && activeProject?.themeCornerStyle
      ? activeProject.themeCornerStyle
      : settings.cornerStyle;

  const displayedGradientMode: GradientMode =
    effectiveScope === "project" && activeProject?.themeGradientMode
      ? activeProject.themeGradientMode
      : settings.gradientMode;

  const effectiveAccent = displayedCustomAccent ?? activePreset.accentHex;

  const [activeFilter, setActiveFilter] = useState<PresetFilterCategory>("all");
  const [hexInput, setHexInput] = useState(effectiveAccent);
  const [fontSizeInput, setFontSizeInput] = useState(String(settings.fontSizePx));
  const [localHexError, setLocalHexError] = useState<string | null>(null);

  useEffect(() => {
    setHexInput(effectiveAccent);
    setFontSizeInput(String(settings.fontSizePx));
    setLocalHexError(null);
  }, [effectiveAccent, settings.fontSizePx, effectiveScope, isOpen]);

  const visiblePresets = useMemo(() => {
    if (activeFilter === "all") {
      return presets;
    }
    return presets.filter((preset) => {
      const meta = PRESET_STUDIO_METADATA[preset.id];
      return meta ? meta.category === activeFilter : true;
    });
  }, [presets, activeFilter]);

  if (!isOpen) {
    return null;
  }

  const filterTabs: { id: PresetFilterCategory; label: string }[] = [
    { id: "all", label: t("theme.filterAll") },
    { id: "oled", label: t("theme.filterOled") },
    { id: "dark", label: t("theme.filterDark") },
    { id: "warm_dark", label: t("theme.filterWarmDark") },
  ];

  const densityOptions: { id: UiDensity; label: string }[] = [
    { id: "compact", label: t("theme.densityCompact") },
    { id: "normal", label: t("theme.densityNormal") },
    { id: "spacious", label: t("theme.densitySpacious") },
  ];

  const cornerOptions: { id: CornerStyle; label: string }[] = [
    { id: "sharp", label: t("theme.cornerSharp") },
    { id: "soft", label: t("theme.cornerSoft") },
    { id: "round", label: t("theme.cornerRound") },
  ];

  const gradientOptions: { id: GradientMode; label: string }[] = [
    { id: "flat", label: t("theme.gradFlat") },
    { id: "subtle", label: t("theme.gradSubtle") },
    { id: "rich", label: t("theme.gradRich") },
  ];

  const applyGlobalPartial = (patch: Partial<typeof settings>) => {
    setLocalHexError(null);
    void patchThemeSettings(patch);
  };

  const applyServerThemePatch = (patch: {
    themePresetId?: string | null;
    themeAccentHex?: string | null;
    themeCornerStyle?: CornerStyle | null;
    themeGradientMode?: GradientMode | null;
  }) => {
    if (!activeProject) {
      return;
    }
    setLocalHexError(null);
    void updateProjectTheme({
      projectId: activeProject.id,
      themePresetId:
        patch.themePresetId !== undefined
          ? patch.themePresetId
          : activeProject.themePresetId,
      themeAccentHex:
        patch.themeAccentHex !== undefined
          ? patch.themeAccentHex
          : activeProject.themeAccentHex,
      themeCornerStyle:
        patch.themeCornerStyle !== undefined
          ? patch.themeCornerStyle
          : activeProject.themeCornerStyle,
      themeGradientMode:
        patch.themeGradientMode !== undefined
          ? patch.themeGradientMode
          : activeProject.themeGradientMode,
    });
  };

  const handleSelectPreset = (presetId: string) => {
    if (effectiveScope === "project" && activeProject) {
      applyServerThemePatch({ themePresetId: presetId });
    } else {
      applyGlobalPartial({ activePresetId: presetId });
    }
  };

  const handleSelectCornerStyle = (cornerStyle: CornerStyle) => {
    if (effectiveScope === "project" && activeProject) {
      applyServerThemePatch({ themeCornerStyle: cornerStyle });
    } else {
      applyGlobalPartial({ cornerStyle });
    }
  };

  const handleSelectGradientMode = (gradientMode: GradientMode) => {
    if (effectiveScope === "project" && activeProject) {
      applyServerThemePatch({ themeGradientMode: gradientMode });
    } else {
      applyGlobalPartial({ gradientMode });
    }
  };

  const handleApplyCustomHex = () => {
    const raw = hexInput.trim();
    const withHash = raw.startsWith("#") ? raw : `#${raw}`;
    if (!/^#[0-9A-Fa-f]{6}$/.test(withHash)) {
      setLocalHexError(t("theme.invalidHex"));
      return;
    }
    const upper = withHash.toUpperCase();
    setHexInput(upper);
    if (effectiveScope === "project" && activeProject) {
      applyServerThemePatch({ themeAccentHex: upper });
    } else {
      applyGlobalPartial({
        useCustomAccent: true,
        customAccentHex: upper,
      });
    }
  };

  const handleSelectAccentSwatch = (swatchHex: string) => {
    const upper = swatchHex.toUpperCase();
    setHexInput(upper);
    if (effectiveScope === "project" && activeProject) {
      applyServerThemePatch({ themeAccentHex: upper });
    } else {
      applyGlobalPartial({
        useCustomAccent: true,
        customAccentHex: upper,
      });
    }
  };

  const handleResetPresetColor = () => {
    setHexInput(activePreset.accentHex);
    if (effectiveScope === "project" && activeProject) {
      applyServerThemePatch({ themeAccentHex: null });
    } else {
      applyGlobalPartial({
        useCustomAccent: false,
        customAccentHex: activePreset.accentHex,
      });
    }
  };

  const handleResetServerTheme = () => {
    if (!activeProject) {
      return;
    }
    void updateProjectTheme({
      projectId: activeProject.id,
      themePresetId: null,
      themeAccentHex: null,
      themeCornerStyle: null,
      themeGradientMode: null,
    });
  };

  const handleToggleDedicatedForActiveServer = () => {
    if (!activeProject) {
      return;
    }
    if (hasProjectCustomTheme) {
      handleResetServerTheme();
    } else {
      applyServerThemePatch({ themePresetId: settings.activePresetId });
    }
  };

  const commitFontSize = (rawVal: string) => {
    const parsed = Number.parseInt(rawVal, 10);
    if (Number.isNaN(parsed)) {
      setFontSizeInput(String(settings.fontSizePx));
      return;
    }
    const clamped = Math.min(72, Math.max(8, parsed));
    setFontSizeInput(String(clamped));
    if (clamped !== settings.fontSizePx) {
      applyGlobalPartial({ fontSizePx: clamped });
    }
  };

  return (
    <div className="modal-backdrop" onClick={closeThemeStudio}>
      <div
        className="modal-card is-xxl"
        role="dialog"
        aria-modal="true"
        aria-label={t("theme.title")}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
            <PaletteIcon size={16} />
            <h2 className="modal-title">{t("theme.title")}</h2>
          </div>
          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.close")}
            onClick={closeThemeStudio}
          >
            <CloseIcon size={16} />
          </button>
        </div>

        <div className="modal-body" style={{ gap: "16px" }}>
          {/* Master Global vs. Server-Side Designs Toggle & Scope */}
          <div className="studio-scope-bar">
            <div className="studio-toggle-row">
              <div style={{ minWidth: 0 }}>
                <div style={{ fontSize: "13px", fontWeight: 700, color: "var(--text-primary)" }}>
                  {t("theme.serverDesignsTitle")}
                </div>
                <div style={{ fontSize: "11.5px", color: "var(--text-secondary)", lineHeight: 1.4, marginTop: "2px" }}>
                  {settings.serverThemesEnabled
                    ? t("theme.serverDesignsDescOn")
                    : t("theme.serverDesignsDescOff")}
                </div>
              </div>

              <button
                type="button"
                role="switch"
                aria-checked={settings.serverThemesEnabled}
                aria-label={t("theme.serverDesignsTitle")}
                className={`fluent-switch ${settings.serverThemesEnabled ? "is-on" : ""}`}
                onClick={() =>
                  applyGlobalPartial({
                    serverThemesEnabled: !settings.serverThemesEnabled,
                  })
                }
              >
                <span className="fluent-switch-thumb" />
              </button>
            </div>

            {settings.serverThemesEnabled && activeProject && (
              <>
                <div style={{ height: "1px", backgroundColor: "var(--border-subtle)" }} />

                <div className="studio-scope-tabs">
                  <button
                    type="button"
                    className={`studio-scope-tab ${effectiveScope === "project" ? "is-active" : ""}`}
                    onClick={() => setStudioScope("project")}
                  >
                    <span className="studio-scope-tab-title">
                      {t("theme.scopeServer", { name: activeProject.name })}
                    </span>
                    <span className="studio-scope-tab-badge">
                      {hasProjectCustomTheme
                        ? t("theme.badgeCustom")
                        : t("theme.badgeInherits")}
                    </span>
                  </button>

                  <button
                    type="button"
                    className={`studio-scope-tab ${effectiveScope === "global" ? "is-active" : ""}`}
                    onClick={() => setStudioScope("global")}
                  >
                    <span className="studio-scope-tab-title">
                      {t("theme.scopeGlobal")}
                    </span>
                    <span className="studio-scope-tab-badge">
                      {t("theme.badgeFallback")}
                    </span>
                  </button>
                </div>

                <div className="studio-scope-info">
                  <span style={{ fontSize: "11.5px", color: "var(--text-secondary)" }}>
                    {effectiveScope === "project"
                      ? t("theme.serverScopeHint", { name: activeProject.name })
                      : t("theme.globalScopeHint")}
                  </span>

                  {effectiveScope === "project" && (
                    <div style={{ display: "inline-flex", alignItems: "center", gap: "8px", flexShrink: 0 }}>
                      <span style={{ fontSize: "11.5px", color: "var(--text-secondary)", fontWeight: 600 }}>
                        {t("theme.useCustomForServer", { name: activeProject.name })}
                      </span>
                      <button
                        type="button"
                        role="switch"
                        aria-checked={hasProjectCustomTheme}
                        className={`fluent-switch ${hasProjectCustomTheme ? "is-on" : ""}`}
                        onClick={handleToggleDedicatedForActiveServer}
                      >
                        <span className="fluent-switch-thumb" />
                      </button>
                      {hasProjectCustomTheme && (
                        <button
                          type="button"
                          className="btn-secondary"
                          style={{ height: "26px", fontSize: "11px" }}
                          onClick={handleResetServerTheme}
                        >
                          {t("theme.resetServerTheme")}
                        </button>
                      )}
                    </div>
                  )}
                </div>
              </>
            )}
          </div>

          {(themeError || localHexError) && (
            <div className="form-error">{localHexError ?? themeError}</div>
          )}

          {/* Live Theme Preview */}
          <div className="schema-preview-card">
            <div className="schema-preview-topbar">
              <span>
                {effectiveScope === "project" && activeProject
                  ? t("theme.previewServerHeader", {
                      name: activeProject.name.toUpperCase(),
                    })
                  : t("theme.previewGlobalHeader")}
              </span>
              <div style={{ display: "flex", alignItems: "center", gap: "6px", flexWrap: "wrap" }}>
                {settings.categoryColorThemeEnabled && activeContext.categoryColorHex && (
                  <span
                    className="meta-badge"
                    style={{
                      backgroundColor: "var(--accent-soft)",
                      borderColor: "var(--accent-border)",
                      color: "var(--accent)",
                      letterSpacing: "normal",
                    }}
                  >
                    {activeContext.categoryColorHex}
                  </span>
                )}
                <span
                  className="meta-badge"
                  style={{
                    backgroundColor: "var(--accent-soft)",
                    borderColor: "var(--accent-border)",
                    color: "var(--accent)",
                    letterSpacing: "normal",
                  }}
                >
                  {activePreset.name}
                  {displayedCustomAccent ? ` · ${displayedCustomAccent}` : ""}
                </span>
              </div>
            </div>

            <div className="schema-preview-body">
              <div className="schema-preview-sidebar">
                <div className="schema-preview-chan is-active">
                  # {t("projectModal.previewChannelGeneral")}
                </div>
                <div className="schema-preview-chan">
                  # {t("projectModal.previewChannelNotes")}
                </div>
              </div>

              <div className="schema-preview-stream">
                <div className="schema-preview-msg">
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "6px",
                      marginBottom: "4px",
                      fontSize: "11px",
                    }}
                  >
                    <span
                      style={{
                        padding: "1px 6px",
                        borderRadius: "var(--radius-sm)",
                        backgroundColor: "var(--accent-soft)",
                        border: "1px solid var(--accent-border)",
                        color: "var(--accent)",
                        fontWeight: 700,
                      }}
                    >
                      {t("entry.contextBadgeLabel")} · Architecture
                    </span>
                    <span style={{ color: "var(--text-muted)" }}>
                      {t("common.today")}, 14:20
                    </span>
                  </div>
                  <div style={{ fontSize: "var(--content-font-size)" }}>
                    {t("theme.previewSampleMsg1")}
                  </div>
                </div>

                <div className="schema-preview-msg">
                  <div style={{ fontSize: "var(--content-font-size)" }}>
                    {t("theme.previewSampleMsg2")}
                  </div>
                </div>
              </div>
            </div>
          </div>

          {/* 20 Color Presets */}
          <div style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                flexWrap: "wrap",
                gap: "10px",
              }}
            >
              <h3 style={{ fontSize: "13.5px", fontWeight: 700 }}>
                {effectiveScope === "project" && activeProject
                  ? t("theme.presetsForServer", { name: activeProject.name })
                  : t("theme.presetsGlobal")}
              </h3>

              <div className="segmented-tabs">
                {filterTabs.map((tab) => (
                  <button
                    key={tab.id}
                    type="button"
                    className={`segmented-tab-btn ${activeFilter === tab.id ? "is-active" : ""}`}
                    onClick={() => setActiveFilter(tab.id)}
                  >
                    {tab.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="preset-studio-grid">
              {visiblePresets.map((preset) => {
                const isSelected = preset.id === displayedPresetId;
                const meta = PRESET_STUDIO_METADATA[preset.id];
                const dots = [
                  preset.bgRailHex,
                  preset.bgElevatedHex,
                  preset.textPrimaryHex,
                  preset.accentHex,
                ];

                return (
                  <button
                    key={preset.id}
                    type="button"
                    className={`preset-studio-card ${isSelected ? "is-active" : ""}`}
                    onClick={() => handleSelectPreset(preset.id)}
                  >
                    <div className="preset-mini-window">
                      <div style={{ backgroundColor: preset.bgRailHex }} />
                      <div
                        style={{
                          backgroundColor: preset.bgSidebarHex,
                          padding: "5px 4px",
                          display: "flex",
                          flexDirection: "column",
                          gap: "3px",
                        }}
                      >
                        <div
                          style={{
                            height: "4px",
                            borderRadius: "2px",
                            backgroundColor: preset.accentHex,
                            width: "80%",
                          }}
                        />
                        <div
                          style={{
                            height: "4px",
                            borderRadius: "2px",
                            backgroundColor: preset.textMutedHex,
                            opacity: 0.45,
                            width: "65%",
                          }}
                        />
                      </div>
                      <div
                        style={{
                          backgroundColor: preset.bgPrimaryHex,
                          padding: "6px",
                          display: "flex",
                          flexDirection: "column",
                          justifyContent: "space-between",
                        }}
                      >
                        <div
                          style={{
                            height: "14px",
                            borderRadius: "3px",
                            backgroundColor: preset.bgElevatedHex,
                            border: `1px solid ${preset.borderSubtleHex}`,
                            padding: "3px 5px",
                          }}
                        >
                          <div
                            style={{
                              height: "4px",
                              width: "70%",
                              borderRadius: "2px",
                              backgroundColor: preset.textPrimaryHex,
                            }}
                          />
                        </div>
                        <div
                          style={{
                            height: "8px",
                            width: "42%",
                            borderRadius: "3px",
                            backgroundColor: preset.accentHex,
                          }}
                        />
                      </div>
                    </div>

                    {isSelected && (
                      <span className="preset-check-badge">
                        <CheckIcon size={12} />
                      </span>
                    )}

                    <div style={{ fontSize: "13px", fontWeight: 700, color: "var(--text-primary)" }}>
                      {preset.name}
                    </div>

                    <div
                      style={{
                        fontSize: "11.5px",
                        color: "var(--text-muted)",
                        lineHeight: 1.35,
                        minHeight: "30px",
                      }}
                    >
                      {meta?.description ?? preset.name}
                    </div>

                    <div style={{ display: "flex", alignItems: "center", gap: "6px", marginTop: "2px" }}>
                      {dots.map((hex, dIdx) => (
                        <span
                          key={`${preset.id}_dot_${dIdx}`}
                          style={{
                            width: "13px",
                            height: "13px",
                            borderRadius: "50%",
                            backgroundColor: hex,
                            border: "1px solid rgba(128, 128, 128, 0.38)",
                          }}
                        />
                      ))}
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Layout & Typography (Navigation width removed — sidebar is manually resizable) */}
          <div style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
            <h3 style={{ fontSize: "13.5px", fontWeight: 700 }}>
              {t("theme.layoutSection")}
            </h3>

            <div className="layout-shape-grid">
              <div className="layout-shape-card">
                <div className="form-label">
                  {effectiveScope === "project"
                    ? t("theme.cornersServer")
                    : t("theme.cornersGlobal")}
                </div>
                <div
                  className="segmented-tabs"
                  style={{ width: "100%", display: "grid", gridTemplateColumns: "repeat(3, 1fr)" }}
                >
                  {cornerOptions.map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      className={`segmented-tab-btn ${displayedCornerStyle === opt.id ? "is-active" : ""}`}
                      onClick={() => handleSelectCornerStyle(opt.id)}
                    >
                      {opt.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="layout-shape-card">
                <div className="form-label">
                  {effectiveScope === "project"
                    ? t("theme.gradientsServer")
                    : t("theme.gradientsGlobal")}
                </div>
                <div
                  className="segmented-tabs"
                  style={{ width: "100%", display: "grid", gridTemplateColumns: "repeat(3, 1fr)" }}
                >
                  {gradientOptions.map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      className={`segmented-tab-btn ${displayedGradientMode === opt.id ? "is-active" : ""}`}
                      onClick={() => handleSelectGradientMode(opt.id)}
                    >
                      {opt.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="layout-shape-card">
                <div className="form-label">{t("theme.densityGlobal")}</div>
                <div
                  className="segmented-tabs"
                  style={{ width: "100%", display: "grid", gridTemplateColumns: "repeat(3, 1fr)" }}
                >
                  {densityOptions.map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      className={`segmented-tab-btn ${settings.uiDensity === opt.id ? "is-active" : ""}`}
                      onClick={() => applyGlobalPartial({ uiDensity: opt.id })}
                    >
                      {opt.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="layout-shape-card">
                <div className="form-label">{t("theme.textSizeGlobal")}</div>
                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <input
                    type="number"
                    min={8}
                    max={72}
                    className="form-input tabular-nums"
                    style={{ width: "92px", height: "34px" }}
                    value={fontSizeInput}
                    onChange={(e) => {
                      const v = e.target.value;
                      setFontSizeInput(v);
                      const n = Number.parseInt(v, 10);
                      if (!Number.isNaN(n) && n >= 8 && n <= 72) {
                        applyGlobalPartial({ fontSizePx: n });
                      }
                    }}
                    onBlur={(e) => commitFontSize(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        commitFontSize(fontSizeInput);
                      }
                    }}
                  />
                  <span style={{ fontSize: "13px", fontWeight: 700, color: "var(--text-secondary)" }}>
                    px
                  </span>
                </div>
              </div>
            </div>
          </div>

          {/* Custom Accent */}
          <div style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
            <h3 style={{ fontSize: "13.5px", fontWeight: 700 }}>
              {effectiveScope === "project" && activeProject
                ? t("theme.accentForServer", { name: activeProject.name })
                : t("theme.accentGlobal")}
            </h3>

            <div className="accent-custom-bar">
              <div style={{ display: "flex", alignItems: "center", flexWrap: "wrap", gap: "6px" }}>
                {CUSTOM_ACCENT_SWATCHES.map((swatchHex) => {
                  const isCurrentSwatch =
                    Boolean(displayedCustomAccent) &&
                    displayedCustomAccent?.toUpperCase() === swatchHex.toUpperCase();
                  return (
                    <button
                      key={swatchHex}
                      type="button"
                      className={`accent-swatch-btn ${isCurrentSwatch ? "is-active" : ""}`}
                      style={{ backgroundColor: swatchHex }}
                      title={swatchHex}
                      onClick={() => handleSelectAccentSwatch(swatchHex)}
                    />
                  );
                })}
              </div>

              <div style={{ display: "flex", alignItems: "center", flexWrap: "wrap", gap: "8px" }}>
                <label
                  style={{
                    width: "34px",
                    height: "34px",
                    borderRadius: "var(--radius-sm)",
                    backgroundColor: /^#[0-9A-Fa-f]{6}$/.test(hexInput.trim())
                      ? hexInput.trim()
                      : effectiveAccent,
                    border: "1px solid var(--border-subtle)",
                    cursor: "pointer",
                    display: "inline-flex",
                    overflow: "hidden",
                  }}
                >
                  <input
                    type="color"
                    value={
                      /^#[0-9A-Fa-f]{6}$/.test(hexInput.trim())
                        ? hexInput.trim()
                        : effectiveAccent
                    }
                    onChange={(e) => setHexInput(e.target.value.toUpperCase())}
                    style={{ opacity: 0, width: "100%", height: "100%", cursor: "pointer" }}
                  />
                </label>

                <input
                  type="text"
                  className="form-input tabular-nums"
                  style={{ width: "112px", height: "34px", fontFamily: "var(--font-mono)" }}
                  placeholder="#E5B842"
                  value={hexInput}
                  onChange={(e) => setHexInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      handleApplyCustomHex();
                    }
                  }}
                />

                <button
                  type="button"
                  className="btn-primary-gold"
                  style={{ height: "34px" }}
                  onClick={handleApplyCustomHex}
                >
                  {t("common.apply")}
                </button>

                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: "34px" }}
                  onClick={handleResetPresetColor}
                >
                  {t("theme.presetColor")}
                </button>
              </div>
            </div>
          </div>

          {/* Centralized Category & Channel Colors Section */}
          <div style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
            <h3 style={{ fontSize: "13.5px", fontWeight: 700 }}>
              {t("theme.categoryColorsTitle")}
            </h3>

            <div className="studio-category-colors-panel">
              <div className="studio-toggle-row">
                <div>
                  <div style={{ fontSize: "12.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                    {t("theme.categoryColorsToggleTitle")}
                  </div>
                  <div style={{ fontSize: "11.5px", color: "var(--text-secondary)", lineHeight: 1.4, marginTop: "2px" }}>
                    {t("theme.categoryColorsToggleDesc")}
                  </div>
                </div>

                <button
                  type="button"
                  role="switch"
                  aria-checked={settings.categoryColorThemeEnabled}
                  aria-label={t("theme.categoryColorsToggleTitle")}
                  className={`fluent-switch ${settings.categoryColorThemeEnabled ? "is-on" : ""}`}
                  onClick={() =>
                    applyGlobalPartial({
                      categoryColorThemeEnabled: !settings.categoryColorThemeEnabled,
                    })
                  }
                >
                  <span className="fluent-switch-thumb" />
                </button>
              </div>

              <div className="studio-category-inheritance-banner">
                {t("theme.categoryInheritanceNotice")}
              </div>

              {activeProject && (
                <>
                  {categoryGroups.length === 0 && categories.length === 0 ? (
                    <div style={{ fontSize: "12px", color: "var(--text-muted)" }}>
                      {t("theme.noCategoriesYet")}
                    </div>
                  ) : (
                    <div className="studio-category-color-list">
                      {categoryGroups.length > 0 && (
                        <>
                          <div className="studio-category-subheading">
                            {t("theme.categoryGroupsSubheading")}
                          </div>
                          {categoryGroups.map((grp) => (
                            <div key={grp.id} className="studio-category-color-row">
                              <div className="studio-category-row-name">
                                <span
                                  className="studio-category-row-dot"
                                  style={{
                                    backgroundColor: grp.colorHex ?? "var(--border-subtle)",
                                  }}
                                />
                                <span>{grp.name}</span>
                              </div>

                              <div className="studio-category-row-controls">
                                {CATEGORY_THEME_SWATCHES.map((swatch) => {
                                  const selected =
                                    grp.colorHex?.toUpperCase() === swatch.hex.toUpperCase();
                                  return (
                                    <button
                                      key={`${grp.id}_${swatch.id}`}
                                      type="button"
                                      className={`studio-mini-swatch ${selected ? "is-active" : ""}`}
                                      style={{ backgroundColor: swatch.hex }}
                                      title={swatch.label}
                                      onClick={() => {
                                        void setCategoryGroupColor(grp.id, swatch.hex);
                                      }}
                                    />
                                  );
                                })}

                                <label
                                  className="studio-mini-swatch is-custom"
                                  style={{
                                    backgroundColor: grp.colorHex ?? "var(--bg-input)",
                                  }}
                                  title={t("common.choose")}
                                >
                                  <input
                                    type="color"
                                    value={grp.colorHex ?? "#3B82F6"}
                                    onChange={(e) => {
                                      void setCategoryGroupColor(
                                        grp.id,
                                        e.target.value.toUpperCase(),
                                      );
                                    }}
                                    style={{ opacity: 0, width: "100%", height: "100%", cursor: "pointer" }}
                                  />
                                </label>

                                {grp.colorHex && (
                                  <button
                                    type="button"
                                    className="composer-mini-btn"
                                    style={{ height: "22px", fontSize: "10.5px" }}
                                    onClick={() => {
                                      void setCategoryGroupColor(grp.id, null);
                                    }}
                                  >
                                    {t("common.reset")}
                                  </button>
                                )}
                              </div>
                            </div>
                          ))}
                        </>
                      )}

                      {categories.length > 0 && (
                        <>
                          <div className="studio-category-subheading" style={{ marginTop: categoryGroups.length > 0 ? "6px" : 0 }}>
                            {t("theme.channelsSubheading")}
                          </div>
                          {categories.map((cat) => {
                            const parentGroup = cat.groupId
                              ? categoryGroups.find((g) => g.id === cat.groupId) ?? null
                              : null;
                            const inheritedColor = parentGroup?.colorHex ?? null;
                            const effectiveColor = cat.colorHex ?? inheritedColor;

                            return (
                              <div key={cat.id} className="studio-category-color-row">
                                <div className="studio-category-row-name">
                                  <span
                                    className="studio-category-row-dot"
                                    style={{
                                      backgroundColor:
                                        effectiveColor ?? "var(--border-subtle)",
                                    }}
                                  />
                                  <span># {cat.name}</span>
                                  {!cat.colorHex && (
                                    <span className="studio-category-row-hint">
                                      {inheritedColor
                                        ? t("theme.inheritsGroup")
                                        : t("theme.usesServerTheme")}
                                    </span>
                                  )}
                                </div>

                                <div className="studio-category-row-controls">
                                  {CATEGORY_THEME_SWATCHES.map((swatch) => {
                                    const selected =
                                      cat.colorHex?.toUpperCase() === swatch.hex.toUpperCase();
                                    return (
                                      <button
                                        key={`${cat.id}_${swatch.id}`}
                                        type="button"
                                        className={`studio-mini-swatch ${selected ? "is-active" : ""}`}
                                        style={{ backgroundColor: swatch.hex }}
                                        title={swatch.label}
                                        onClick={() => {
                                          void setCategoryColor(cat.id, swatch.hex);
                                        }}
                                      />
                                    );
                                  })}

                                  <label
                                    className="studio-mini-swatch is-custom"
                                    style={{
                                      backgroundColor: effectiveColor ?? "var(--bg-input)",
                                    }}
                                    title={t("common.choose")}
                                  >
                                    <input
                                      type="color"
                                      value={effectiveColor ?? "#3B82F6"}
                                      onChange={(e) => {
                                        void setCategoryColor(
                                          cat.id,
                                          e.target.value.toUpperCase(),
                                        );
                                      }}
                                      style={{ opacity: 0, width: "100%", height: "100%", cursor: "pointer" }}
                                    />
                                  </label>

                                  {cat.colorHex && (
                                    <button
                                      type="button"
                                      className="composer-mini-btn"
                                      style={{ height: "22px", fontSize: "10.5px" }}
                                      onClick={() => {
                                        void setCategoryColor(cat.id, null);
                                      }}
                                    >
                                      {t("common.reset")}
                                    </button>
                                  )}
                                </div>
                              </div>
                            );
                          })}
                        </>
                      )}
                    </div>
                  )}
                </>
              )}
            </div>
          </div>
        </div>

        <div className="modal-footer">
          <button type="button" className="btn-secondary" onClick={closeThemeStudio}>
            {t("common.done")}
          </button>
        </div>
      </div>
    </div>
  );
};
