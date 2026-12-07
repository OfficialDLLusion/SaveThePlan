// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Message protocol v1 between the host window and this plugin (plugin API contract, section 4).
// The types are copied verbatim from the contract; the guards below check what the host sends.

export type PluginLocale = "en" | "de" | "es" | "fr" | "it" | "pt" | "nl" | "pl" | "tr" | "ru" | "ja" | "zh";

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
  | { stpPlugin: 1; type: "init"; api: 1; viewId: string; locale: PluginLocale; theme: PluginTheme;
      doc: unknown | null; revision: number | null; images: PluginImageInfo[]; readOnly: boolean }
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

const LOCALES: readonly string[] = ["en", "de", "es", "fr", "it", "pt", "nl", "pl", "tr", "ru", "ja", "zh"];

export function isRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

function isStr(v: unknown): v is string {
  return typeof v === "string";
}

function isNum(v: unknown): v is number {
  return typeof v === "number" && Number.isFinite(v);
}

function isRev(v: unknown): v is number | null {
  return v === null || (isNum(v) && Number.isInteger(v));
}

export function isLocale(v: unknown): v is PluginLocale {
  return isStr(v) && LOCALES.includes(v);
}

function isTheme(v: unknown): v is PluginTheme {
  if (!isRecord(v) || !isRecord(v.colors) || !isStr(v.fontFamily) || !isNum(v.radius)) {
    return false;
  }
  const keys = ["bg", "surface", "surfaceRaised", "input", "border", "text", "textSecondary", "textMuted",
    "accent", "accentSoft", "accentContrast", "danger", "success", "warning"];
  const colors = v.colors;
  return (v.scheme === "dark" || v.scheme === "light") && keys.every((k) => isStr(colors[k]));
}

function isImageList(v: unknown): v is PluginImageInfo[] {
  return Array.isArray(v) && v.every((i) => isRecord(i) && isStr(i.id) && isStr(i.name) && isStr(i.mime)
    && isNum(i.byteSize) && (i.width === null || isNum(i.width)) && (i.height === null || isNum(i.height)));
}

function isIdList(v: unknown): v is string[] {
  return Array.isArray(v) && v.every(isStr);
}

/** Returns the message if it is a well formed host message, otherwise null (ignored silently). */
export function parseHostMessage(data: unknown): HostToPlugin | null {
  if (!isRecord(data) || data.stpPlugin !== 1 || !isStr(data.type)) {
    return null;
  }
  const d = data;
  switch (d.type) {
    case "init":
      return d.api === 1 && isStr(d.viewId) && isLocale(d.locale) && isTheme(d.theme) && "doc" in d
        && isRev(d.revision) && isImageList(d.images) && typeof d.readOnly === "boolean"
        ? (d as unknown as HostToPlugin) : null;
    case "doc:saved":
      return isStr(d.requestId) && isNum(d.revision) ? (d as unknown as HostToPlugin) : null;
    case "doc:conflict":
      return isStr(d.requestId) && "doc" in d && isRev(d.revision) ? (d as unknown as HostToPlugin) : null;
    case "doc:error":
      return isStr(d.requestId) && isStr(d.message) ? (d as unknown as HostToPlugin) : null;
    case "doc:external":
      return "doc" in d && isRev(d.revision) ? (d as unknown as HostToPlugin) : null;
    case "images:changed":
      return isImageList(d.images) ? (d as unknown as HostToPlugin) : null;
    case "image:data":
      return isStr(d.requestId) && isStr(d.imageId) && isStr(d.mime) && d.data instanceof ArrayBuffer
        ? (d as unknown as HostToPlugin) : null;
    case "image:error":
      return isStr(d.requestId) && isStr(d.imageId) && isStr(d.message) ? (d as unknown as HostToPlugin) : null;
    case "images:pick:result":
      return isStr(d.requestId) && isIdList(d.imageIds) ? (d as unknown as HostToPlugin) : null;
    case "image:dropped":
      return isIdList(d.imageIds) && isNum(d.clientX) && isNum(d.clientY) ? (d as unknown as HostToPlugin) : null;
    case "theme":
      return isTheme(d.theme) ? (d as unknown as HostToPlugin) : null;
    case "locale":
      return isLocale(d.locale) ? (d as unknown as HostToPlugin) : null;
    case "flush":
      return isStr(d.requestId) ? (d as unknown as HostToPlugin) : null;
    default:
      return null;
  }
}
