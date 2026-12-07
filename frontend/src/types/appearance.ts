// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Appearance Engine and 20 Preset Theme Studio interfaces */

export type UiDensity = "compact" | "normal" | "spacious";

export type CornerStyle = "sharp" | "soft" | "round";

export type GradientMode = "flat" | "subtle" | "rich";

export interface ThemePreset {
  id: string;
  name: string;
  sortOrder: number;
  isHighContrast: boolean;
  bgRailHex: string;
  bgSidebarHex: string;
  bgPrimaryHex: string;
  bgElevatedHex: string;
  bgInputHex: string;
  textPrimaryHex: string;
  textSecondaryHex: string;
  textMutedHex: string;
  borderSubtleHex: string;
  accentHex: string;
  successHex: string;
  warningHex: string;
  dangerHex: string;
}

export interface ThemeSettings {
  activePresetId: string;
  useCustomAccent: boolean;
  customAccentHex: string;
  uiDensity: UiDensity;
  sidebarWidthPx: number;
  cornerStyle: CornerStyle;
  gradientMode: GradientMode;
  fontSizePx: number;
  categoryColorThemeEnabled: boolean;
  serverThemesEnabled: boolean;
  showChannelEntryCounts: boolean;
  language: string;
  updatedAt: number;
}

export interface UpdateThemeSettingsInput {
  activePresetId: string;
  useCustomAccent: boolean;
  customAccentHex: string;
  uiDensity: UiDensity;
  sidebarWidthPx: number;
  cornerStyle: CornerStyle;
  gradientMode: GradientMode;
  fontSizePx: number;
  categoryColorThemeEnabled: boolean;
  serverThemesEnabled: boolean;
  showChannelEntryCounts: boolean;
  language: string;
}

export interface ThemeStudioBundle {
  presets: ThemePreset[];
  settings: ThemeSettings;
}
