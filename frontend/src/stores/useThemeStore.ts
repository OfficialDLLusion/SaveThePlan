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
import {
  type ActiveThemeContext,
  applyThemeVariables,
} from "../theme/applyThemeVariables";
import {
  DEFAULT_THEME_PRESET,
  DEFAULT_THEME_SETTINGS,
} from "../theme/colorPresets";
import type {
  ThemePreset,
  ThemeSettings,
  UpdateThemeSettingsInput,
} from "../types/appearance";

export type StudioTargetScope = "project" | "global";

interface ThemeStoreState {
  presets: ThemePreset[];
  settings: ThemeSettings;
  activeContext: ActiveThemeContext;
  isStudioOpen: boolean;
  studioScope: StudioTargetScope;
  themeError: string | null;

  initializeTheme: () => Promise<void>;
  syncActiveContext: (context: ActiveThemeContext) => void;
  openThemeStudio: (preferredScope?: StudioTargetScope) => void;
  setStudioScope: (scope: StudioTargetScope) => void;
  closeThemeStudio: () => void;
  updateThemeSettings: (input: UpdateThemeSettingsInput) => Promise<void>;
  patchThemeSettings: (patch: Partial<UpdateThemeSettingsInput>) => Promise<void>;
  previewSidebarWidthPx: (widthPx: number) => void;
}

export const useThemeStore = create<ThemeStoreState>()((set, get) => ({
  presets: [DEFAULT_THEME_PRESET],
  settings: DEFAULT_THEME_SETTINGS,
  activeContext: { project: null, categoryColorHex: null },
  isStudioOpen: false,
  studioScope: "project",
  themeError: null,

  initializeTheme: async () => {
    applyThemeVariables(
      [DEFAULT_THEME_PRESET],
      DEFAULT_THEME_SETTINGS,
      get().activeContext,
    );
    try {
      const bundle = await tauriClient.getThemeStudioBundle();
      applyThemeVariables(bundle.presets, bundle.settings, get().activeContext);
      set({
        presets: bundle.presets,
        settings: bundle.settings,
        themeError: null,
      });
    } catch (err) {
      set({ themeError: extractErrorMessage(err) });
    }
  },

  syncActiveContext: (context: ActiveThemeContext) => {
    set({ activeContext: context });
    applyThemeVariables(get().presets, get().settings, context);
  },

  openThemeStudio: (preferredScope?: StudioTargetScope) =>
    set({
      isStudioOpen: true,
      studioScope: preferredScope === "global" ? "global" : "project",
      themeError: null,
    }),

  setStudioScope: (scope: StudioTargetScope) => set({ studioScope: scope }),

  closeThemeStudio: () => set({ isStudioOpen: false }),

  updateThemeSettings: async (input: UpdateThemeSettingsInput) => {
    try {
      const saved = await tauriClient.updateThemeSettings(input);
      applyThemeVariables(get().presets, saved, get().activeContext);
      set({ settings: saved, themeError: null });
    } catch (err) {
      set({ themeError: extractErrorMessage(err) });
    }
  },

  patchThemeSettings: async (patch: Partial<UpdateThemeSettingsInput>) => {
    const cur = get().settings;
    await get().updateThemeSettings({
      activePresetId: patch.activePresetId ?? cur.activePresetId,
      useCustomAccent: patch.useCustomAccent ?? cur.useCustomAccent,
      customAccentHex: patch.customAccentHex ?? cur.customAccentHex,
      uiDensity: patch.uiDensity ?? cur.uiDensity,
      sidebarWidthPx: patch.sidebarWidthPx ?? cur.sidebarWidthPx,
      cornerStyle: patch.cornerStyle ?? cur.cornerStyle,
      gradientMode: patch.gradientMode ?? cur.gradientMode,
      fontSizePx: patch.fontSizePx ?? cur.fontSizePx,
      categoryColorThemeEnabled:
        patch.categoryColorThemeEnabled ?? cur.categoryColorThemeEnabled,
      serverThemesEnabled:
        patch.serverThemesEnabled ?? cur.serverThemesEnabled,
      showChannelEntryCounts:
        patch.showChannelEntryCounts ?? cur.showChannelEntryCounts,
      language: patch.language ?? cur.language,
    });
  },

  previewSidebarWidthPx: (widthPx: number) => {
    const clamped = Math.min(440, Math.max(190, Math.round(widthPx)));
    document.documentElement.style.setProperty("--sidebar-width", `${clamped}px`);
    set({
      settings: {
        ...get().settings,
        sidebarWidthPx: clamped,
      },
    });
  },
}));
