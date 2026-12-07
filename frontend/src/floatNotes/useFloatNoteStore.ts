// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* State of the one note shown in a floating note window. The backend stays the source of
truth: the store keeps the last stored state ("base") and the window's own unsaved edits
("draft"), saves the draft shortly after every change and merges when another window of the
same note saved first. */

import { create } from "zustand";
import { extractErrorMessage } from "../ipc/tauriClient";
import { mergeLayouts, parseLayout, serializeLayout } from "./canvasLayout";
import { floatNotesClient } from "./floatNotesClient";
import { mergeText } from "./textMerge";
import {
  FLOAT_BODY_MAX_CHARS,
  FLOAT_TITLE_MAX_CHARS,
  type FloatNote,
  type FloatNoteChangedEvent,
  type FloatNoteImage,
} from "./types";

/* Typing pause after which the text is stored */
export const AUTOSAVE_DELAY_MS = 350;
const RETRY_DELAY_MS = 4000;

export type SaveState = "saved" | "pending" | "saving" | "error";

interface Snapshot {
  title: string;
  body: string;
  canvasJson: string;
}

interface FloatNoteStoreState {
  noteId: string | null;
  windowLabel: string;
  note: FloatNote | null;
  loadError: string | null;
  base: (Snapshot & { revision: number }) | null;
  draft: Snapshot;
  /* Grows when the draft was replaced from outside (other window, merge), so editors can
  keep the caret where it was */
  externalVersion: number;
  saveState: SaveState;
  saveError: string | null;
  mirrorWarning: string | null;
  lastSavedAt: number | null;
  actionError: string | null;

  init: (noteId: string, windowLabel: string) => Promise<void>;
  reload: () => Promise<void>;
  setTitle: (title: string) => void;
  setBody: (body: string) => void;
  setCanvasJson: (canvasJson: string) => void;
  flush: () => Promise<boolean>;
  handleChanged: (event: FloatNoteChangedEvent) => void;
  setPinned: (isPinned: boolean) => Promise<void>;
  setOpacity: (opacityPercent: number, persist: boolean) => Promise<void>;
  setViewMode: (viewMode: string) => Promise<void>;
  addImagesFromPaths: (paths: string[]) => Promise<FloatNoteImage[]>;
  pickImages: (dialogTitle: string) => Promise<FloatNoteImage[]>;
  addImageBytes: (fileName: string, bytes: Uint8Array) => Promise<FloatNoteImage | null>;
  removeImage: (imageId: string) => Promise<void>;
  moveImage: (imageId: string, delta: number) => Promise<void>;
  setActionError: (message: string | null) => void;
}

const EMPTY_SNAPSHOT: Snapshot = { title: "", body: "", canvasJson: "{\"v\":1,\"cards\":{}}" };

function canonicalCanvas(json: string): string {
  return serializeLayout(parseLayout(json));
}

function snapshotOf(note: FloatNote): Snapshot {
  return { title: note.title, body: note.body, canvasJson: canonicalCanvas(note.canvasJson) };
}

function sameSnapshot(a: Snapshot, b: Snapshot): boolean {
  return a.title === b.title && a.body === b.body && a.canvasJson === b.canvasJson;
}

/* Timers and the in-flight save live outside the reactive state */
let saveTimer: number | null = null;
let inFlight: Promise<void> | null = null;
let opacityTimer: number | null = null;

function clearSaveTimer() {
  if (saveTimer !== null) {
    window.clearTimeout(saveTimer);
    saveTimer = null;
  }
}

export const useFloatNoteStore = create<FloatNoteStoreState>()((set, get) => {
  const isDirty = () => {
    const { base, draft } = get();
    return base !== null && !sameSnapshot(base, draft);
  };

  const schedule = (delayMs: number) => {
    clearSaveTimer();
    saveTimer = window.setTimeout(() => {
      saveTimer = null;
      void runSave();
    }, delayMs);
  };

  const markEdited = () => {
    if (isDirty()) {
      set({ saveState: "pending" });
      schedule(AUTOSAVE_DELAY_MS);
    }
  };

  /* One save at a time; a change made meanwhile is saved right after */
  const runSave = async (): Promise<void> => {
    if (inFlight) {
      await inFlight;
      if (isDirty() && saveTimer === null) {
        return runSave();
      }
      return;
    }
    const { noteId, base, draft } = get();
    if (!noteId || !base || sameSnapshot(base, draft)) {
      if (get().saveState !== "error") {
        set({ saveState: "saved" });
      }
      return;
    }
    const sent: Snapshot = { ...draft };
    set({ saveState: "saving" });
    inFlight = (async () => {
      try {
        const outcome = await floatNotesClient.saveNote({
          noteId,
          baseRevision: base.revision,
          title: sent.title,
          body: sent.body,
          canvasJson: sent.canvasJson,
        });
        if (outcome.status === "saved") {
          set((s) => ({
            base: { ...sent, revision: outcome.revision },
            note: s.note
              ? { ...s.note, ...sent, revision: outcome.revision, updatedAt: outcome.updatedAt }
              : s.note,
            saveState: "saved",
            saveError: null,
            mirrorWarning: outcome.mirrorError,
            lastSavedAt: Date.now(),
          }));
        } else {
          /* Another window saved first: merge its state with ours and save the result */
          const remote = snapshotOf(outcome.note);
          const current = get().draft;
          const ancestor = get().base ?? remote;
          const merged: Snapshot = {
            title: mergeTitle(ancestor.title, current.title, remote.title),
            body: mergeText(ancestor.body, current.body, remote.body).slice(0, FLOAT_BODY_MAX_CHARS),
            canvasJson: mergeLayouts(ancestor.canvasJson, current.canvasJson, remote.canvasJson),
          };
          set((s) => ({
            note: outcome.note,
            base: { ...remote, revision: outcome.note.revision },
            draft: merged,
            externalVersion: s.externalVersion + 1,
            saveState: "pending",
          }));
        }
      } catch (err) {
        set({ saveState: "error", saveError: extractErrorMessage(err) });
        schedule(RETRY_DELAY_MS);
      } finally {
        inFlight = null;
      }
    })();
    await inFlight;
    if (isDirty() && saveTimer === null && get().saveState !== "error") {
      return runSave();
    }
  };

  const refreshImages = async () => {
    const { noteId } = get();
    if (!noteId) {
      return;
    }
    try {
      const fresh = await floatNotesClient.getNote(noteId);
      set((s) => ({
        note: s.note
          ? { ...s.note, images: fresh.images, pluginDocs: fresh.pluginDocs }
          : s.note,
      }));
    } catch (err) {
      set({ actionError: extractErrorMessage(err) });
    }
  };

  return {
    noteId: null,
    windowLabel: "",
    note: null,
    loadError: null,
    base: null,
    draft: EMPTY_SNAPSHOT,
    externalVersion: 0,
    saveState: "saved",
    saveError: null,
    mirrorWarning: null,
    lastSavedAt: null,
    actionError: null,

    init: async (noteId, windowLabel) => {
      set({ noteId, windowLabel });
      await get().reload();
    },

    /* Loads the stored note. Unsaved edits of this window are kept and merged on top */
    reload: async () => {
      const { noteId } = get();
      if (!noteId) {
        return;
      }
      try {
        const note = await floatNotesClient.getNote(noteId);
        const stored = snapshotOf(note);
        const { base, draft } = get();
        if (base && !sameSnapshot(base, draft)) {
          const merged: Snapshot = {
            title: mergeTitle(base.title, draft.title, stored.title),
            body: mergeText(base.body, draft.body, stored.body),
            canvasJson: mergeLayouts(base.canvasJson, draft.canvasJson, stored.canvasJson),
          };
          set((s) => ({
            note,
            base: { ...stored, revision: note.revision },
            draft: merged,
            externalVersion: s.externalVersion + 1,
            loadError: null,
          }));
          markEdited();
        } else {
          set((s) => ({
            note,
            base: { ...stored, revision: note.revision },
            draft: stored,
            externalVersion: s.externalVersion + 1,
            loadError: null,
            saveState: s.saveState === "error" ? "saved" : s.saveState,
          }));
        }
      } catch (err) {
        set({ loadError: extractErrorMessage(err) });
      }
    },

    setTitle: (title) => {
      set((s) => ({ draft: { ...s.draft, title: title.slice(0, FLOAT_TITLE_MAX_CHARS) } }));
      markEdited();
    },

    setBody: (body) => {
      set((s) => ({ draft: { ...s.draft, body: body.slice(0, FLOAT_BODY_MAX_CHARS) } }));
      markEdited();
    },

    setCanvasJson: (canvasJson) => {
      set((s) => ({ draft: { ...s.draft, canvasJson: canonicalCanvas(canvasJson) } }));
      markEdited();
    },

    /* Saves now (window closes or loses focus). Resolves true when nothing is left unsaved */
    flush: async () => {
      clearSaveTimer();
      if (inFlight) {
        await inFlight;
      }
      if (isDirty()) {
        await runSave();
      }
      if (inFlight) {
        await inFlight;
      }
      return !isDirty();
    },

    handleChanged: (event) => {
      const { noteId, windowLabel, base } = get();
      if (event.noteId !== noteId) {
        return;
      }
      if (event.kind === "images") {
        void refreshImages();
        return;
      }
      if (event.kind === "prefs") {
        if (event.sourceLabel !== windowLabel) {
          void (async () => {
            try {
              const fresh = await floatNotesClient.getNote(event.noteId);
              set((s) => ({
                note: s.note
                  ? {
                      ...s.note,
                      isPinned: fresh.isPinned,
                      opacityPercent: fresh.opacityPercent,
                      viewMode: fresh.viewMode,
                    }
                  : s.note,
              }));
            } catch {
              /* The next change event tries again */
            }
          })();
        }
        return;
      }
      if (event.kind !== "content" || event.sourceLabel === windowLabel) {
        return;
      }
      if (base && event.revision <= base.revision) {
        return;
      }
      /* While this window has unsaved edits its next save gets a conflict and merges */
      if (!isDirty() && !inFlight && saveTimer === null) {
        void get().reload();
      }
    },

    setPinned: async (isPinned) => {
      const { noteId } = get();
      if (!noteId) {
        return;
      }
      set((s) => ({ note: s.note ? { ...s.note, isPinned } : s.note }));
      try {
        await floatNotesClient.setPrefs({ noteId, isPinned });
      } catch (err) {
        set((s) => ({
          note: s.note ? { ...s.note, isPinned: !isPinned } : s.note,
          actionError: extractErrorMessage(err),
        }));
      }
    },

    /* The slider updates the look at once and stores the value once it rests */
    setOpacity: async (opacityPercent, persist) => {
      const { noteId } = get();
      if (!noteId) {
        return;
      }
      const value = Math.max(20, Math.min(100, Math.round(opacityPercent)));
      set((s) => ({ note: s.note ? { ...s.note, opacityPercent: value } : s.note }));
      if (opacityTimer !== null) {
        window.clearTimeout(opacityTimer);
        opacityTimer = null;
      }
      const store = async () => {
        try {
          await floatNotesClient.setPrefs({ noteId, opacityPercent: value });
        } catch (err) {
          set({ actionError: extractErrorMessage(err) });
        }
      };
      if (persist) {
        await store();
      } else {
        opacityTimer = window.setTimeout(() => {
          opacityTimer = null;
          void store();
        }, 400);
      }
    },

    setViewMode: async (viewMode) => {
      const { noteId, note } = get();
      if (!noteId || !note) {
        return;
      }
      const previous = note.viewMode;
      set((s) => ({ note: s.note ? { ...s.note, viewMode } : s.note }));
      try {
        await floatNotesClient.setPrefs({ noteId, viewMode });
      } catch (err) {
        set((s) => ({
          note: s.note ? { ...s.note, viewMode: previous } : s.note,
          actionError: extractErrorMessage(err),
        }));
      }
    },

    addImagesFromPaths: async (paths) => {
      const { noteId } = get();
      if (!noteId || paths.length === 0) {
        return [];
      }
      try {
        const added = await floatNotesClient.addImagesFromPaths(noteId, paths);
        await refreshImages();
        return added;
      } catch (err) {
        set({ actionError: extractErrorMessage(err) });
        return [];
      }
    },

    pickImages: async (dialogTitle) => {
      const { noteId } = get();
      if (!noteId) {
        return [];
      }
      try {
        const added = await floatNotesClient.pickImages(noteId, dialogTitle);
        if (added.length > 0) {
          await refreshImages();
        }
        return added;
      } catch (err) {
        set({ actionError: extractErrorMessage(err) });
        return [];
      }
    },

    addImageBytes: async (fileName, bytes) => {
      const { noteId } = get();
      if (!noteId) {
        return null;
      }
      try {
        const added = await floatNotesClient.addImageBytes(noteId, fileName, bytes);
        await refreshImages();
        return added;
      } catch (err) {
        set({ actionError: extractErrorMessage(err) });
        return null;
      }
    },

    removeImage: async (imageId) => {
      const { noteId } = get();
      if (!noteId) {
        return;
      }
      try {
        await floatNotesClient.removeImage(noteId, imageId);
        await refreshImages();
      } catch (err) {
        set({ actionError: extractErrorMessage(err) });
      }
    },

    moveImage: async (imageId, delta) => {
      const { noteId, note } = get();
      if (!noteId || !note) {
        return;
      }
      const ids = note.images.map((img) => img.id);
      const from = ids.indexOf(imageId);
      const to = from + delta;
      if (from < 0 || to < 0 || to >= ids.length) {
        return;
      }
      ids.splice(from, 1);
      ids.splice(to, 0, imageId);
      const byId = new Map(note.images.map((img) => [img.id, img]));
      set((s) => ({
        note: s.note
          ? {
              ...s.note,
              images: ids.flatMap((id) => {
                const img = byId.get(id);
                return img ? [img] : [];
              }),
            }
          : s.note,
      }));
      try {
        await floatNotesClient.reorderImages(noteId, ids);
      } catch (err) {
        set({ actionError: extractErrorMessage(err) });
        await refreshImages();
      }
    },

    setActionError: (message) => set({ actionError: message }),
  };
});

/* Titles are short: a conflicting rename keeps this window's title */
function mergeTitle(base: string, local: string, remote: string): string {
  return local !== base ? local : remote;
}

export function hasUnsavedFloatNoteChanges(): boolean {
  const { base, draft } = useFloatNoteStore.getState();
  return base !== null && !sameSnapshot(base, draft);
}
