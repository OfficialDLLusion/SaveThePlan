// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Message protocol v1 between a floating note window and a plugin view (see the plugin API
contract). Plugins run in a sandboxed iframe with an opaque origin and reach the app only
through these messages; every incoming message is checked before it is used. */

import type { LocaleCode } from "../i18n";

export type PluginLocale = LocaleCode;

export interface PluginTheme {
  scheme: "dark" | "light";
  fontFamily: string;
  radius: number;
  colors: {
    bg: string;
    surface: string;
    surfaceRaised: string;
    input: string;
    border: string;
    text: string;
    textSecondary: string;
    textMuted: string;
    accent: string;
    accentSoft: string;
    accentContrast: string;
    danger: string;
    success: string;
    warning: string;
  };
}

export interface PluginImageInfo {
  id: string;
  name: string;
  mime: string;
  byteSize: number;
  width: number | null;
  height: number | null;
}

export type HostToPlugin =
  | {
      stpPlugin: 1;
      type: "init";
      api: 1;
      viewId: string;
      locale: PluginLocale;
      theme: PluginTheme;
      doc: unknown | null;
      revision: number | null;
      images: PluginImageInfo[];
      readOnly: boolean;
    }
  | { stpPlugin: 1; type: "doc:saved"; requestId: string; revision: number }
  | { stpPlugin: 1; type: "doc:conflict"; requestId: string; doc: unknown | null; revision: number | null }
  | { stpPlugin: 1; type: "doc:error"; requestId: string; message: string }
  | { stpPlugin: 1; type: "doc:external"; doc: unknown | null; revision: number | null }
  | { stpPlugin: 1; type: "images:changed"; images: PluginImageInfo[] }
  | { stpPlugin: 1; type: "image:data"; requestId: string; imageId: string; mime: string; data: ArrayBuffer }
  | { stpPlugin: 1; type: "image:error"; requestId: string; imageId: string; message: string }
  | { stpPlugin: 1; type: "images:pick:result"; requestId: string; imageIds: string[] }
  | { stpPlugin: 1; type: "image:dropped"; imageIds: string[]; clientX: number; clientY: number }
  | { stpPlugin: 1; type: "theme"; theme: PluginTheme }
  | { stpPlugin: 1; type: "locale"; locale: PluginLocale }
  | { stpPlugin: 1; type: "flush"; requestId: string };

export type PluginToHost =
  | { stpPlugin: 1; type: "ready"; api: 1 }
  | { stpPlugin: 1; type: "doc:save"; requestId: string; doc: unknown; baseRevision: number | null }
  | { stpPlugin: 1; type: "image:get"; requestId: string; imageId: string }
  | { stpPlugin: 1; type: "images:pick"; requestId: string }
  | { stpPlugin: 1; type: "flush:done"; requestId: string };

const REQUEST_ID_PATTERN = /^[A-Za-z0-9_-]{1,64}$/;
const IMAGE_ID_PATTERN = /^[0-9a-f]{32}$/;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isRequestId(value: unknown): value is string {
  return typeof value === "string" && REQUEST_ID_PATTERN.test(value);
}

function isRevision(value: unknown): value is number | null {
  return value === null || (typeof value === "number" && Number.isSafeInteger(value) && value >= 0);
}

/* Returns the message when it is a well formed plugin message, otherwise null */
export function parsePluginMessage(data: unknown): PluginToHost | null {
  if (!isRecord(data) || data.stpPlugin !== 1 || typeof data.type !== "string") {
    return null;
  }
  switch (data.type) {
    case "ready":
      return data.api === 1 ? { stpPlugin: 1, type: "ready", api: 1 } : null;
    case "doc:save":
      if (isRequestId(data.requestId) && "doc" in data && isRevision(data.baseRevision)) {
        return {
          stpPlugin: 1,
          type: "doc:save",
          requestId: data.requestId,
          doc: data.doc,
          baseRevision: data.baseRevision,
        };
      }
      return null;
    case "image:get":
      if (
        isRequestId(data.requestId) &&
        typeof data.imageId === "string" &&
        IMAGE_ID_PATTERN.test(data.imageId)
      ) {
        return { stpPlugin: 1, type: "image:get", requestId: data.requestId, imageId: data.imageId };
      }
      return null;
    case "images:pick":
      return isRequestId(data.requestId)
        ? { stpPlugin: 1, type: "images:pick", requestId: data.requestId }
        : null;
    case "flush:done":
      return isRequestId(data.requestId)
        ? { stpPlugin: 1, type: "flush:done", requestId: data.requestId }
        : null;
    default:
      return null;
  }
}

function cssVar(style: CSSStyleDeclaration, name: string, fallback: string): string {
  const value = style.getPropertyValue(name).trim();
  return value.length > 0 ? value : fallback;
}

function isDarkColor(color: string): boolean {
  const hex = /^#([0-9a-f]{6})$/i.exec(color.trim());
  if (!hex) {
    return true;
  }
  const n = Number.parseInt(hex[1], 16);
  const r = (n >> 16) & 255;
  const g = (n >> 8) & 255;
  const b = n & 255;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b < 140;
}

/* Reads the app's current theme from its CSS custom properties */
export function readPluginTheme(): PluginTheme {
  const style = getComputedStyle(document.documentElement);
  const bg = cssVar(style, "--bg-primary", "#1D1F24");
  const radius = Number.parseFloat(cssVar(style, "--radius-md", "0"));
  return {
    scheme: isDarkColor(bg) ? "dark" : "light",
    fontFamily: cssVar(style, "--font-sans", "\"Segoe UI Variable Text\", \"Segoe UI\", system-ui, sans-serif"),
    radius: Number.isFinite(radius) ? Math.max(0, Math.min(24, radius)) : 0,
    colors: {
      bg,
      surface: cssVar(style, "--bg-sidebar", "#17181C"),
      surfaceRaised: cssVar(style, "--bg-elevated", "#252830"),
      input: cssVar(style, "--bg-input", "#292C35"),
      border: cssVar(style, "--border-subtle", "#2E323C"),
      text: cssVar(style, "--text-primary", "#EBEDF2"),
      textSecondary: cssVar(style, "--text-secondary", "#B8BDC7"),
      textMuted: cssVar(style, "--text-muted", "#858B98"),
      accent: cssVar(style, "--accent", "#D8B252"),
      accentSoft: cssVar(style, "--accent-soft", "rgba(216,178,82,0.16)"),
      accentContrast: cssVar(style, "--accent-contrast", "#121316"),
      danger: cssVar(style, "--danger", "#D4666B"),
      success: cssVar(style, "--success", "#4EA373"),
      warning: cssVar(style, "--warning", "#D4A24C"),
    },
  };
}

/* Largest plugin document the host accepts (UTF-8 bytes of its JSON) */
export const PLUGIN_DOC_MAX_BYTES = 4 * 1024 * 1024;
