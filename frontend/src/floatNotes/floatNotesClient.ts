// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* IPC calls of floating notes and the plugin manager. Kept apart from ipc/tauriClient.ts so the
feature stays in one folder. */

import { invoke } from "@tauri-apps/api/core";
import type {
  FloatNote,
  FloatNoteImage,
  FloatNotePrefsInput,
  FloatNoteSaveOutcome,
  FloatNoteSummary,
  FloatPluginDoc,
  FloatPluginDocSaveOutcome,
  PluginInfo,
  PluginInstallPreview,
  SaveFloatNoteInput,
  SaveFloatPluginDocInput,
} from "./types";

export const floatNotesClient = {
  /* Windows */
  openNote: (noteId: string | null) =>
    invoke<string>("open_float_note_cmd", { noteId }),
  duplicateCurrentWindow: () => invoke<void>("duplicate_float_note_window_cmd"),
  restoreOpenWindows: () => invoke<number>("restore_float_note_windows_cmd"),
  closeCurrentWindow: () => invoke<void>("close_float_note_window_cmd"),
  focusMainWindow: () => invoke<void>("focus_main_window_cmd"),
  saveWindowGeometry: () => invoke<void>("save_float_window_geometry_cmd"),

  /* Notes */
  listNotes: () => invoke<FloatNoteSummary[]>("list_float_notes_cmd"),
  getNote: (noteId: string) => invoke<FloatNote>("get_float_note_cmd", { noteId }),
  saveNote: (input: SaveFloatNoteInput) =>
    invoke<FloatNoteSaveOutcome>("save_float_note_cmd", { input }),
  setPrefs: (input: FloatNotePrefsInput) =>
    invoke<void>("set_float_note_prefs_cmd", { input }),
  deleteNote: (noteId: string) => invoke<void>("delete_float_note_cmd", { noteId }),

  /* Images */
  addImagesFromPaths: (noteId: string, paths: string[]) =>
    invoke<FloatNoteImage[]>("add_float_note_images_from_paths_cmd", { noteId, paths }),
  pickImages: (noteId: string, title: string) =>
    invoke<FloatNoteImage[]>("pick_float_note_images_cmd", { noteId, title }),
  addImageBytes: (noteId: string, fileName: string, bytes: Uint8Array) =>
    invoke<FloatNoteImage>("add_float_note_image_bytes_cmd", bytes, {
      headers: {
        "x-stp-note-id": noteId,
        "x-stp-file-name": encodeURIComponent(fileName),
      },
    }),
  removeImage: (noteId: string, imageId: string) =>
    invoke<void>("remove_float_note_image_cmd", { noteId, imageId }),
  reorderImages: (noteId: string, orderedIds: string[]) =>
    invoke<void>("reorder_float_note_images_cmd", { noteId, orderedIds }),
  readImageBytes: (noteId: string, imageId: string) =>
    invoke<ArrayBuffer>("read_float_note_image_cmd", { noteId, imageId }),

  /* Plugin documents */
  getPluginDoc: (noteId: string, pluginId: string, viewId: string) =>
    invoke<FloatPluginDoc | null>("get_float_plugin_doc_cmd", { noteId, pluginId, viewId }),
  savePluginDoc: (input: SaveFloatPluginDocInput) =>
    invoke<FloatPluginDocSaveOutcome>("save_float_plugin_doc_cmd", { input }),

  /* Plugin manager */
  listPlugins: () => invoke<PluginInfo[]>("list_float_plugins_cmd"),
  pickPluginFile: (title: string) =>
    invoke<PluginInstallPreview | null>("pick_float_plugin_file_cmd", { title }),
  installPlugin: (token: string) => invoke<PluginInfo>("install_float_plugin_cmd", { token }),
  removePlugin: (pluginId: string) => invoke<void>("remove_float_plugin_cmd", { pluginId }),
};
