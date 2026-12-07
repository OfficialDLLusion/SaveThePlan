// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import type {
  CornerStyle,
  GradientMode,
  ThemePreset,
  ThemeSettings,
} from "../types/appearance";
import type { Project } from "../types/workspace";
import { DEFAULT_THEME_PRESET } from "./colorPresets";

export interface ActiveThemeContext {
  project?: Project | null;
  categoryColorHex?: string | null;
}

/* Resolves the 3-layer Appearance Engine (Global -> Server Project -> Category Color Theme) and writes CSS variables to :root */
export function applyThemeVariables(
  presets: ThemePreset[],
  settings: ThemeSettings,
  context?: ActiveThemeContext,
): void {
  const root = document.documentElement;
  const project = settings.serverThemesEnabled ? (context?.project ?? null) : null;

  const effectivePresetId = project?.themePresetId || settings.activePresetId;
  const fallbackPreset =
    presets.find((p) => p.id === settings.activePresetId) ??
    presets[0] ??
    DEFAULT_THEME_PRESET;
  const basePreset =
    presets.find((p) => p.id === effectivePresetId) ?? fallbackPreset;

  /* Layer 1 & 2: Global or per-Server accent, corners, and gradient mode */
  let effectiveAccent = project?.themeAccentHex
    ? project.themeAccentHex
    : project?.themePresetId
      ? basePreset.accentHex
      : settings.useCustomAccent
        ? settings.customAccentHex
        : basePreset.accentHex;

  const effectiveCornerStyle: CornerStyle =
    project?.themeCornerStyle ?? settings.cornerStyle;
  const gradMode: GradientMode =
    project?.themeGradientMode ?? settings.gradientMode ?? "subtle";

  /* Layer 3: Dynamic Category Color Theme (when enabled in Settings, default ON) */
  const activeCatColor =
    settings.categoryColorThemeEnabled && context?.categoryColorHex
      ? context.categoryColorHex
      : null;

  let bgRail = basePreset.bgRailHex;
  let bgSidebar = basePreset.bgSidebarHex;
  let bgPrimary = basePreset.bgPrimaryHex;
  let bgElevated = basePreset.bgElevatedHex;
  let bgInput = basePreset.bgInputHex;
  let borderSubtle = basePreset.borderSubtleHex;

  if (activeCatColor) {
    effectiveAccent = activeCatColor;
    const tintStrength = basePreset.isHighContrast ? 0.08 : 0.13;

    bgRail = mixHex(basePreset.bgRailHex, activeCatColor, tintStrength * 0.85);
    bgSidebar = mixHex(basePreset.bgSidebarHex, activeCatColor, tintStrength);
    bgPrimary = mixHex(basePreset.bgPrimaryHex, activeCatColor, tintStrength * 0.78);
    bgElevated = mixHex(basePreset.bgElevatedHex, activeCatColor, tintStrength * 1.05);
    bgInput = mixHex(basePreset.bgInputHex, activeCatColor, tintStrength * 1.1);
    borderSubtle = mixHex(basePreset.borderSubtleHex, activeCatColor, 0.24);
  }

  root.style.setProperty("--bg-rail", bgRail);
  root.style.setProperty("--bg-sidebar", bgSidebar);
  root.style.setProperty("--bg-primary", bgPrimary);
  root.style.setProperty("--bg-elevated", bgElevated);
  root.style.setProperty("--bg-input", bgInput);

  root.style.setProperty("--text-primary", basePreset.textPrimaryHex);
  root.style.setProperty("--text-secondary", basePreset.textSecondaryHex);
  root.style.setProperty("--text-muted", basePreset.textMutedHex);
  root.style.setProperty("--border-subtle", borderSubtle);

  root.style.setProperty("--accent", effectiveAccent);
  root.style.setProperty("--accent-soft", hexToRgba(effectiveAccent, 0.16));
  root.style.setProperty("--accent-border", hexToRgba(effectiveAccent, 0.44));
  root.style.setProperty(
    "--accent-contrast",
    pickReadableForeground(effectiveAccent),
  );

  root.style.setProperty("--success", basePreset.successHex);
  root.style.setProperty("--warning", basePreset.warningHex);
  root.style.setProperty("--danger", basePreset.dangerHex);

  if (gradMode === "flat" && !activeCatColor) {
    root.style.setProperty("--grad-topbar", bgRail);
    root.style.setProperty("--grad-rail", bgRail);
    root.style.setProperty("--grad-sidebar", bgSidebar);
    root.style.setProperty("--grad-stage", bgPrimary);
    root.style.setProperty("--grad-card", bgElevated);
    root.style.setProperty("--grad-column", bgSidebar);
    root.style.setProperty("--grad-accent", effectiveAccent);
    root.style.setProperty("--card-top-highlight", "transparent");
  } else {
    const isRich = gradMode === "rich" || Boolean(activeCatColor);
    const accentGlowAlpha = activeCatColor
      ? gradMode === "rich"
        ? 0.18
        : 0.12
      : isRich
        ? 0.13
        : 0.065;
    const cardSheenAlpha = isRich ? 0.08 : 0.04;
    const accentBright = shiftHexLightness(effectiveAccent, isRich ? 24 : 14);
    const accentDeep = shiftHexLightness(effectiveAccent, isRich ? -18 : -10);
    const elevatedLift = shiftHexLightness(bgElevated, isRich ? 10 : 5);
    const sidebarDeep = shiftHexLightness(bgSidebar, isRich ? -8 : -4);

    root.style.setProperty(
      "--grad-topbar",
      `linear-gradient(90deg, ${bgRail} 0%, ${mixHex(bgRail, effectiveAccent, isRich ? 0.15 : 0.07)} 55%, ${bgRail} 100%)`,
    );
    root.style.setProperty(
      "--grad-rail",
      `linear-gradient(180deg, ${mixHex(bgRail, effectiveAccent, isRich ? 0.11 : 0.04)} 0%, ${bgRail} 42%, ${shiftHexLightness(bgRail, -4)} 100%)`,
    );
    root.style.setProperty(
      "--grad-sidebar",
      `linear-gradient(180deg, ${mixHex(bgSidebar, effectiveAccent, isRich ? 0.09 : 0.03)} 0%, ${bgSidebar} 38%, ${sidebarDeep} 100%)`,
    );
    root.style.setProperty(
      "--grad-stage",
      `radial-gradient(ellipse 85% 44% at 50% 0%, ${hexToRgba(effectiveAccent, accentGlowAlpha)} 0%, transparent 74%), ${bgPrimary}`,
    );
    root.style.setProperty(
      "--grad-card",
      `linear-gradient(180deg, ${elevatedLift} 0%, ${bgElevated} 100%)`,
    );
    root.style.setProperty(
      "--grad-column",
      `linear-gradient(180deg, ${mixHex(bgSidebar, bgElevated, 0.35)} 0%, ${bgSidebar} 100%)`,
    );
    root.style.setProperty(
      "--grad-accent",
      `linear-gradient(135deg, ${accentBright} 0%, ${effectiveAccent} 52%, ${accentDeep} 100%)`,
    );
    root.style.setProperty(
      "--card-top-highlight",
      `rgba(255, 255, 255, ${cardSheenAlpha})`,
    );
  }

  const clampedFontPx = Math.min(72, Math.max(8, Math.round(settings.fontSizePx)));
  root.style.setProperty("--content-font-size", `${clampedFontPx}px`);

  const clampedSidebarPx = Math.min(
    440,
    Math.max(190, Math.round(settings.sidebarWidthPx || 256)),
  );
  root.style.setProperty("--sidebar-width", `${clampedSidebarPx}px`);

  root.dataset.density = settings.uiDensity;
  root.dataset.corners = effectiveCornerStyle;
  root.dataset.gradients = gradMode;
}

export function buildProjectBadgeGradient(baseHex: string): string {
  const top = shiftHexLightness(baseHex, 18);
  const bottom = shiftHexLightness(baseHex, -14);
  return `linear-gradient(145deg, ${top} 0%, ${baseHex} 55%, ${bottom} 100%)`;
}

export function hexToRgba(hex: string, alpha: number): string {
  const [r, g, b] = parseRgbTuple(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export function pickReadableForeground(hex: string): string {
  const [r, g, b] = parseRgbTuple(hex);
  const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  return luminance > 0.58 ? "#111216" : "#FFFFFF";
}

function parseRgbTuple(hex: string): [number, number, number] {
  const clean = hex.replace("#", "").trim();
  if (clean.length !== 6) {
    return [229, 184, 66];
  }
  const r = Number.parseInt(clean.slice(0, 2), 16);
  const g = Number.parseInt(clean.slice(2, 4), 16);
  const b = Number.parseInt(clean.slice(4, 6), 16);
  if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) {
    return [229, 184, 66];
  }
  return [r, g, b];
}

function toHexByte(val: number): string {
  const clamped = Math.max(0, Math.min(255, Math.round(val)));
  return clamped.toString(16).padStart(2, "0").toUpperCase();
}

function shiftHexLightness(hex: string, delta: number): string {
  const [r, g, b] = parseRgbTuple(hex);
  return `#${toHexByte(r + delta)}${toHexByte(g + delta)}${toHexByte(b + delta)}`;
}

function mixHex(hexA: string, hexB: string, weightB: number): string {
  const [r1, g1, b1] = parseRgbTuple(hexA);
  const [r2, g2, b2] = parseRgbTuple(hexB);
  const wA = 1 - weightB;
  return `#${toHexByte(r1 * wA + r2 * weightB)}${toHexByte(g1 * wA + g2 * weightB)}${toHexByte(b1 * wA + b2 * weightB)}`;
}
