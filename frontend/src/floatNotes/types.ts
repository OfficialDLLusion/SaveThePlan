// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Data shapes of floating notes, mirroring backend/src/domain/float_note_models.rs and the
plugin registry. The backend is the source of truth; these types only describe its answers. */

export interface FloatNoteSummary {
  id: string;
  title: string;
  preview: string;
  imageCount: number;
  isOpenNow: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface FloatNoteImage {
  id: string;
  name: string;
  mime: string;
  byteSize: number;
  width: number | null;
  height: number | null;
  sortOrder: number;
  /* Absolute path below <vault>\notes\<note id>\images, shown through the asset protocol */
  filePath: string;
  createdAt: number;
}

export interface FloatNotePluginDocInfo {
  pluginId: string;
  viewId: string;
  revision: number;
  updatedAt: number;
}

export interface FloatNote {
  id: string;
  title: string;
  body: string;
  /* "workbench", "canvas" or "plugin:<plugin id>/<view id>" */
  viewMode: string;
  canvasJson: string;
  revision: number;
  isPinned: boolean;
  opacityPercent: number;
  createdAt: number;
  updatedAt: number;
  images: FloatNoteImage[];
  pluginDocs: FloatNotePluginDocInfo[];
}

export interface SaveFloatNoteInput {
  noteId: string;
  baseRevision: number;
  title: string;
  body: string;
  canvasJson: string;
}

export type FloatNoteSaveOutcome =
  | { status: "saved"; revision: number; updatedAt: number; mirrorError: string | null }
  | { status: "conflict"; note: FloatNote };

export interface FloatNotePrefsInput {
  noteId: string;
  isPinned?: boolean;
  opacityPercent?: number;
  viewMode?: string;
}

export type FloatNoteChangeKind = "created" | "content" | "images" | "prefs" | "deleted";

export interface FloatNoteChangedEvent {
  noteId: string;
  revision: number;
  kind: FloatNoteChangeKind;
  sourceLabel: string | null;
}

export interface FloatPluginDoc {
  docJson: string;
  revision: number;
  updatedAt: number;
}

export interface SaveFloatPluginDocInput {
  noteId: string;
  pluginId: string;
  viewId: string;
  docJson: string;
  baseRevision: number | null;
}

export type FloatPluginDocSaveOutcome =
  | { status: "saved"; revision: number }
  | { status: "conflict"; doc: FloatPluginDoc | null };

export interface FloatPluginDocChangedEvent {
  noteId: string;
  pluginId: string;
  viewId: string;
  revision: number;
  sourceLabel: string | null;
}

export type PluginViewIcon = "board" | "canvas" | "list" | "grid" | "chart" | "pen";

export interface PluginViewContribution {
  id: string;
  icon: PluginViewIcon;
  title: Record<string, string>;
}

export interface PluginManifest {
  id: string;
  name: string;
  version: string;
  apiVersion: number;
  minAppVersion: string;
  author: string;
  license: string;
  description: Record<string, string>;
  entry: string;
  floatNoteViews: PluginViewContribution[];
}

export interface PluginInfo {
  manifest: PluginManifest;
  sha256: string;
}

export interface PluginInstallPreview {
  token: string;
  fileName: string;
  manifest: PluginManifest;
  sha256: string;
  byteSize: number;
  installedVersion: string | null;
}

export const FLOAT_NOTE_CHANGED_EVENT = "float_note:changed";
export const FLOAT_PLUGIN_DOC_CHANGED_EVENT = "float_note:plugin_doc_changed";
export const FLOAT_PLUGINS_CHANGED_EVENT = "float_plugins:changed";
export const FLOAT_CLOSE_REQUESTED_EVENT = "float_note:close_requested";

export const FLOAT_TITLE_MAX_CHARS = 200;
export const FLOAT_BODY_MAX_CHARS = 1_000_000;
export const FLOAT_OPACITY_MIN = 20;
export const FLOAT_OPACITY_MAX = 100;

export type BuiltInViewMode = "workbench" | "canvas";

export interface PluginViewRef {
  pluginId: string;
  viewId: string;
}

/* Parses "plugin:<plugin id>/<view id>"; null for the built-in views */
export function parsePluginViewMode(viewMode: string): PluginViewRef | null {
  const match = /^plugin:([a-z][a-z0-9-]{1,39})\/([a-z][a-z0-9-]{0,31})$/.exec(viewMode);
  if (!match) {
    return null;
  }
  return { pluginId: match[1], viewId: match[2] };
}

export function pluginViewMode(ref: PluginViewRef): string {
  return `plugin:${ref.pluginId}/${ref.viewId}`;
}
