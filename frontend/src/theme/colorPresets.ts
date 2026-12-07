// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import type { ThemePreset, ThemeSettings } from "../types/appearance";
import type { MetadataColorChoice } from "../types/stream";

/* Ten selectable color cards for Context and Type creation (eye-friendly saturation) */
export const METADATA_COLOR_CHOICES: MetadataColorChoice[] = [
  { id: "neutral", label: "Neutral", hex: "#94A3B8" },
  { id: "red", label: "Red", hex: "#D4666B" },
  { id: "orange", label: "Orange", hex: "#D4804B" },
  { id: "amber", label: "Amber", hex: "#D8B252" },
  { id: "green", label: "Green", hex: "#54A077" },
  { id: "teal", label: "Teal", hex: "#4EA699" },
  { id: "blue", label: "Blue", hex: "#5D8AD4" },
  { id: "indigo", label: "Indigo", hex: "#7174CE" },
  { id: "violet", label: "Violet", hex: "#8B72CE" },
  { id: "pink", label: "Pink", hex: "#C96895" },
];

export const CUSTOM_ACCENT_SWATCHES: string[] = [
  "#D9A84E",
  "#D8B252",
  "#636EC0",
  "#4E9F72",
  "#4FA3B8",
  "#5D8AD4",
  "#8B72CE",
  "#C96895",
  "#D16676",
  "#D4804B",
];

export type PresetFilterCategory = "all" | "oled" | "dark" | "warm_dark";

export interface PresetCatalogMeta {
  category: Exclude<PresetFilterCategory, "all">;
  description: string;
}

export const PRESET_STUDIO_METADATA: Record<string, PresetCatalogMeta> = {
  discord_ash: {
    category: "dark",
    description: "Crisp charcoal surfaces paired with muted warm gold",
  },
  pure_oled_black: {
    category: "oled",
    description: "Zero luminance true black canvas built for OLED displays",
  },
  hc_gold_black: {
    category: "oled",
    description: "High-legibility soft gold typography on true OLED black",
  },
  hc_ice_black: {
    category: "oled",
    description: "Calm glacial cyan contrast over deep OLED black surfaces",
  },
  midnight_slate: {
    category: "dark",
    description: "Calm deep slate blues with soft sky highlights",
  },
  nordic_frost: {
    category: "dark",
    description: "Balanced arctic slate tones inspired by northern twilight",
  },
  tokyo_storm: {
    category: "dark",
    description: "Deep indigo night palette with soft periwinkle accents",
  },
  gruvbox_hearth: {
    category: "warm_dark",
    description: "Earthy warm timber charcoal with muted amber highlights",
  },
  dracula_vault: {
    category: "dark",
    description: "Nocturnal plum surfaces with soft orchid lavender accents",
  },
  emerald_canopy: {
    category: "dark",
    description: "Deep forest pine canvas paired with calm muted sage",
  },
  crimson_forge: {
    category: "warm_dark",
    description: "Dark obsidian ruby tones with soft dusty rose highlights",
  },
  amber_terminal: {
    category: "warm_dark",
    description: "Warm phosphor amber workstation glow on deep bronze black",
  },
  cobalt_command: {
    category: "dark",
    description: "Tactical navy command deck with calm steel-blue focus",
  },
  violet_nebula: {
    category: "dark",
    description: "Deep cosmic violet surfaces with soft amethyst accents",
  },
  graphite_mono: {
    category: "dark",
    description: "Distilled neutral studio grays with clean silver contrast",
  },
  copper_espresso: {
    category: "warm_dark",
    description: "Roasted espresso dark surfaces with burnished copper warmth",
  },
  oceanic_trench: {
    category: "dark",
    description: "Abyssal marine teal canvas with calm misty aqua accents",
  },
  oled_warm_amber: {
    category: "oled",
    description: "True OLED black paired with cozy low-glare warm amber",
  },
  oled_muted_sage: {
    category: "oled",
    description: "True OLED black with gentle botanical sage accents",
  },
  oled_soft_slate: {
    category: "oled",
    description: "Near-black OLED canvas with quiet slate-blue focus",
  },
  oled_indigo_night: {
    category: "oled",
    description: "True OLED black with soft midnight indigo accents",
  },
  oled_terracotta: {
    category: "oled",
    description: "Near-black OLED warmth with muted terracotta clay",
  },
  oled_graphite: {
    category: "oled",
    description: "Pure OLED monochrome graphite tuned for all-day focus",
  },
  oled_deep_ocean: {
    category: "oled",
    description: "Near-black OLED deep sea canvas with calm sea-glass teal",
  },
  oled_lavender_mist: {
    category: "oled",
    description: "Near-black OLED night plum with soft lavender mist",
  },
  oled_sepia_ink: {
    category: "oled",
    description: "Near-black OLED warm ink with soft parchment gold",
  },
  oled_nordic_night: {
    category: "oled",
    description: "Near-black OLED frost with calm fjord blue highlights",
  },
  warm_charcoal: {
    category: "warm_dark",
    description: "Soft warm charcoal surfaces with muted brass accents",
  },
  soft_moss_dark: {
    category: "dark",
    description: "Dark woodland moss canvas with easy-on-the-eyes sage",
  },
  deep_plum_dusk: {
    category: "warm_dark",
    description: "Dusk plum dark mode with gentle muted mauve highlights",
  },
  slate_teal_dark: {
    category: "dark",
    description: "Deep slate teal surfaces with soft seafoam focus",
  },
  mocha_paper_dark: {
    category: "warm_dark",
    description: "Warm mocha dark canvas with soft roasted caramel",
  },
  ironwood_dark: {
    category: "dark",
    description: "Quiet ironwood charcoal with muted steel-blue accents",
  },
  rainy_harbor_dark: {
    category: "dark",
    description: "Overcast harbor dark slate with calm fog-blue focus",
  },
};

export const DEFAULT_THEME_PRESET: ThemePreset = {
  id: "discord_ash",
  name: "Charcoal Gold Dark",
  sortOrder: 1,
  isHighContrast: false,
  bgRailHex: "#111215",
  bgSidebarHex: "#17181C",
  bgPrimaryHex: "#1D1F24",
  bgElevatedHex: "#252830",
  bgInputHex: "#292C35",
  textPrimaryHex: "#EBEDF2",
  textSecondaryHex: "#B8BDC7",
  textMutedHex: "#858B98",
  borderSubtleHex: "#2E323C",
  accentHex: "#D8B252",
  successHex: "#4EA373",
  warningHex: "#D4A24C",
  dangerHex: "#D4666B",
};

export const DEFAULT_THEME_SETTINGS: ThemeSettings = {
  activePresetId: "discord_ash",
  useCustomAccent: false,
  customAccentHex: "#D8B252",
  uiDensity: "normal",
  sidebarWidthPx: 256,
  cornerStyle: "sharp",
  gradientMode: "subtle",
  fontSizePx: 15,
  categoryColorThemeEnabled: true,
  serverThemesEnabled: true,
  showChannelEntryCounts: true,
  language: "en",
  updatedAt: 0,
};

/* Rich, clearly distinguishable badge swatches (sleek studio darks + eye-friendly accents) */
export const PROJECT_BADGE_SWATCHES: string[] = [
  "#252830",
  "#1E293B",
  "#5D8AD4",
  "#7174CE",
  "#8B72CE",
  "#C96895",
  "#D16676",
  "#D4804B",
  "#D8B252",
  "#54A077",
  "#4EA699",
  "#4FA3B8",
  "#0F172A",
  "#3F2756",
];

/* Category & Channel theme color palette (softened for continuous display) */
export const CATEGORY_THEME_SWATCHES: { id: string; label: string; hex: string }[] = [
  { id: "amber", label: "Gold", hex: "#D8B252" },
  { id: "sage", label: "Sage", hex: "#54A077" },
  { id: "teal", label: "Teal", hex: "#4EA699" },
  { id: "cyan", label: "Misty Cyan", hex: "#4FA3B8" },
  { id: "sky", label: "Sky", hex: "#5FAAD0" },
  { id: "blue", label: "Cobalt", hex: "#5D8AD4" },
  { id: "indigo", label: "Indigo", hex: "#7174CE" },
  { id: "violet", label: "Violet", hex: "#8B72CE" },
  { id: "pink", label: "Orchid", hex: "#C96895" },
  { id: "rose", label: "Crimson", hex: "#D16676" },
  { id: "orange", label: "Copper", hex: "#D4804B" },
  { id: "slate", label: "Slate", hex: "#94A3B8" },
];
