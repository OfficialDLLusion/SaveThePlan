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
import { useProjectStore } from "./useProjectStore";
import type {
  Backlink,
  Entry,
  EntryContext,
  EntryType,
  NewContextInput,
  NewEntryInput,
  NewEntryTypeInput,
  Topic,
  UpdateContextInput,
  UpdateEntryInput,
  UpdateEntryTypeInput,
} from "../types/stream";

export type MetadataModalKind = "context" | "type" | null;
export type SideDrawerKind = "backlinks" | "pinned" | null;

interface StreamStoreState {
  loadedMetadataCategoryId: string | null;
  loadedProjectContextsProjectId: string | null;
  entries: Entry[];
  pinnedEntries: Entry[];
  backlinks: Backlink[];
  projectTopics: Topic[];
  projectContexts: EntryContext[];
  contexts: EntryContext[];
  entryTypes: EntryType[];

  selectedContextId: string | null;
  selectedEntryTypeId: string | null;
  selectedContextByCategory: Record<string, string | null>;
  selectedEntryTypeByCategory: Record<string, string | null>;
  draftBody: string;
  stagedFilePaths: string[];

  inChannelFilterQuery: string;
  activeTopicFilter: string | null;
  openDrawer: SideDrawerKind;
  metadataModalKind: MetadataModalKind;
  metadataModalEditId: string | null;
  editingEntryId: string | null;
  jumpToEntryId: string | null;
  jumpToEntryNonce: number;
  streamError: string | null;

  loadProjectContexts: (projectId: string) => Promise<void>;
  loadChannelMetadata: (projectId: string, categoryId: string) => Promise<void>;
  loadCategoryStream: (projectId: string, categoryId: string) => Promise<void>;
  refreshActiveCategoryStream: (projectId: string, categoryId: string) => Promise<void>;

  setSelectedContextId: (id: string | null) => void;
  setSelectedEntryTypeId: (id: string | null) => void;
  setDraftBody: (body: string) => void;
  addStagedFilePaths: (paths: string[]) => void;
  removeStagedFilePath: (pathToRemove: string) => void;

  setInChannelFilterQuery: (query: string) => void;
  setActiveTopicFilter: (topic: string | null) => void;
  requestJumpToEntry: (entryId: string) => void;
  clearJumpToEntry: () => void;
  toggleSideDrawer: (kind: Exclude<SideDrawerKind, null>) => void;
  closeSideDrawer: () => void;

  openMetadataModal: (
    kind: Exclude<MetadataModalKind, null>,
    editItemId?: string | null,
  ) => void;
  closeMetadataModal: () => void;
  createAndSelectContext: (input: NewContextInput) => Promise<EntryContext>;
  updateContextItem: (
    input: UpdateContextInput,
    projectId: string | null,
    activeCategoryId: string | null,
  ) => Promise<EntryContext>;
  deleteContextItem: (
    contextId: string,
    projectId: string | null,
    activeCategoryId: string | null,
  ) => Promise<void>;
  createAndSelectEntryType: (input: NewEntryTypeInput) => Promise<EntryType>;
  updateEntryTypeItem: (
    input: UpdateEntryTypeInput,
    projectId: string | null,
    activeCategoryId: string | null,
  ) => Promise<EntryType>;
  deleteEntryTypeItem: (
    typeId: string,
    projectId: string | null,
    activeCategoryId: string | null,
  ) => Promise<void>;

  sendEntry: (projectId: string, categoryId: string) => Promise<void>;
  startEditingEntry: (entryId: string | null) => void;
  saveEditedEntry: (input: UpdateEntryInput) => Promise<void>;
  togglePinEntry: (entry: Entry) => Promise<void>;
  deleteEntry: (projectId: string, categoryId: string, entryId: string) => Promise<void>;
  switchEntryTaskColumn: (entryId: string, targetColumnId: string) => Promise<void>;
  linkEntryToTask: (entryId: string, taskId: string | null) => Promise<void>;
  revealAttachment: (storedVaultPath: string) => Promise<void>;
  clearStreamError: () => void;
}

export const useStreamStore = create<StreamStoreState>()((set, get) => ({
  loadedMetadataCategoryId: null,
  loadedProjectContextsProjectId: null,
  entries: [],
  pinnedEntries: [],
  backlinks: [],
  projectTopics: [],
  projectContexts: [],
  contexts: [],
  entryTypes: [],

  selectedContextId: null,
  selectedEntryTypeId: null,
  selectedContextByCategory: {},
  selectedEntryTypeByCategory: {},
  draftBody: "",
  stagedFilePaths: [],

  inChannelFilterQuery: "",
  activeTopicFilter: null,
  openDrawer: null,
  metadataModalKind: null,
  metadataModalEditId: null,
  editingEntryId: null,
  jumpToEntryId: null,
  jumpToEntryNonce: 0,
  streamError: null,

  loadProjectContexts: async (projectId: string) => {
    const isSameProject = get().loadedProjectContextsProjectId === projectId;
    if (!isSameProject) {
      set({
        loadedProjectContextsProjectId: projectId,
        projectContexts: [],
      });
    }
    try {
      const projectContexts = await tauriClient.listProjectContexts(projectId);
      if (get().loadedProjectContextsProjectId !== projectId) {
        return;
      }
      set({
        loadedProjectContextsProjectId: projectId,
        projectContexts,
      });
    } catch (err) {
      if (get().loadedProjectContextsProjectId !== projectId) {
        return;
      }
      set({ streamError: extractErrorMessage(err) });
    }
  },

  loadChannelMetadata: async (projectId: string, categoryId: string) => {
    const isSameChannel = get().loadedMetadataCategoryId === categoryId;
    if (!isSameChannel) {
      set({
        loadedMetadataCategoryId: categoryId,
        contexts: [],
        entryTypes: [],
        selectedContextId: null,
        selectedEntryTypeId: null,
      });
    }
    try {
      const [contexts, entryTypes, projectTopics] = await Promise.all([
        tauriClient.listContexts(categoryId),
        tauriClient.listEntryTypes(categoryId),
        tauriClient.listProjectTopics(projectId),
      ]);
      if (get().loadedMetadataCategoryId !== categoryId) {
        return;
      }
      const savedCtxId = get().selectedContextByCategory[categoryId] ?? null;
      const savedTypeId = get().selectedEntryTypeByCategory[categoryId] ?? null;
      const nextCtxId =
        savedCtxId && contexts.some((c) => c.id === savedCtxId) ? savedCtxId : null;
      const nextTypeId =
        savedTypeId && entryTypes.some((t) => t.id === savedTypeId)
          ? savedTypeId
          : null;
      set((state) => ({
        loadedMetadataCategoryId: categoryId,
        contexts,
        entryTypes,
        projectTopics,
        selectedContextId: nextCtxId,
        selectedEntryTypeId: nextTypeId,
        selectedContextByCategory: {
          ...state.selectedContextByCategory,
          [categoryId]: nextCtxId,
        },
        selectedEntryTypeByCategory: {
          ...state.selectedEntryTypeByCategory,
          [categoryId]: nextTypeId,
        },
      }));
    } catch (err) {
      if (get().loadedMetadataCategoryId !== categoryId) {
        return;
      }
      set({ streamError: extractErrorMessage(err) });
    }
  },

  loadCategoryStream: async (projectId: string, categoryId: string) => {
    const isSameChannel = get().loadedMetadataCategoryId === categoryId;
    if (!isSameChannel) {
      set({
        loadedMetadataCategoryId: categoryId,
        contexts: [],
        entryTypes: [],
        selectedContextId: null,
        selectedEntryTypeId: null,
      });
    }
    try {
      const [
        entries,
        pinnedEntries,
        backlinks,
        projectTopics,
        contexts,
        entryTypes,
      ] = await Promise.all([
        tauriClient.listEntries(categoryId),
        tauriClient.listPinnedEntries(categoryId),
        tauriClient.listCategoryBacklinks(categoryId),
        tauriClient.listProjectTopics(projectId),
        tauriClient.listContexts(categoryId),
        tauriClient.listEntryTypes(categoryId),
      ]);
      if (get().loadedMetadataCategoryId !== categoryId) {
        return;
      }
      const savedCtxId = get().selectedContextByCategory[categoryId] ?? null;
      const savedTypeId = get().selectedEntryTypeByCategory[categoryId] ?? null;
      const nextCtxId =
        savedCtxId && contexts.some((c) => c.id === savedCtxId) ? savedCtxId : null;
      const nextTypeId =
        savedTypeId && entryTypes.some((t) => t.id === savedTypeId)
          ? savedTypeId
          : null;
      set((state) => ({
        loadedMetadataCategoryId: categoryId,
        entries,
        pinnedEntries,
        backlinks,
        projectTopics,
        contexts,
        entryTypes,
        selectedContextId: nextCtxId,
        selectedEntryTypeId: nextTypeId,
        selectedContextByCategory: {
          ...state.selectedContextByCategory,
          [categoryId]: nextCtxId,
        },
        selectedEntryTypeByCategory: {
          ...state.selectedEntryTypeByCategory,
          [categoryId]: nextTypeId,
        },
        inChannelFilterQuery: "",
        activeTopicFilter: null,
        editingEntryId: null,
        streamError: null,
      }));
    } catch (err) {
      set({ streamError: extractErrorMessage(err) });
    }
  },

  refreshActiveCategoryStream: async (projectId: string, categoryId: string) => {
    try {
      const [entries, pinnedEntries, backlinks, projectTopics] = await Promise.all([
        tauriClient.listEntries(categoryId),
        tauriClient.listPinnedEntries(categoryId),
        tauriClient.listCategoryBacklinks(categoryId),
        tauriClient.listProjectTopics(projectId),
      ]);
      set({
        entries,
        pinnedEntries,
        backlinks,
        projectTopics,
      });
    } catch {
      /* Silent when background window sync runs */
    }
  },

  setSelectedContextId: (id) =>
    set((state) => {
      const catId = state.loadedMetadataCategoryId;
      return {
        selectedContextId: id,
        selectedContextByCategory: catId
          ? { ...state.selectedContextByCategory, [catId]: id }
          : state.selectedContextByCategory,
      };
    }),

  setSelectedEntryTypeId: (id) =>
    set((state) => {
      const catId = state.loadedMetadataCategoryId;
      return {
        selectedEntryTypeId: id,
        selectedEntryTypeByCategory: catId
          ? { ...state.selectedEntryTypeByCategory, [catId]: id }
          : state.selectedEntryTypeByCategory,
      };
    }),

  setDraftBody: (body) => set({ draftBody: body }),

  addStagedFilePaths: (paths) => {
    const existing = get().stagedFilePaths;
    const merged = [...existing];
    for (const p of paths) {
      if (!merged.includes(p)) {
        merged.push(p);
      }
    }
    set({ stagedFilePaths: merged });
  },

  removeStagedFilePath: (pathToRemove) => {
    set({
      stagedFilePaths: get().stagedFilePaths.filter((p) => p !== pathToRemove),
    });
  },

  setInChannelFilterQuery: (query) => set({ inChannelFilterQuery: query }),
  setActiveTopicFilter: (topic) => set({ activeTopicFilter: topic }),
  requestJumpToEntry: (entryId) =>
    set((state) => ({
      jumpToEntryId: entryId,
      jumpToEntryNonce: state.jumpToEntryNonce + 1,
      inChannelFilterQuery: "",
      activeTopicFilter: null,
    })),
  clearJumpToEntry: () => set({ jumpToEntryId: null }),

  toggleSideDrawer: (kind) => {
    set({ openDrawer: get().openDrawer === kind ? null : kind });
  },

  closeSideDrawer: () => set({ openDrawer: null }),

  openMetadataModal: (kind, editItemId = null) =>
    set({ metadataModalKind: kind, metadataModalEditId: editItemId }),
  closeMetadataModal: () =>
    set({ metadataModalKind: null, metadataModalEditId: null }),

  createAndSelectContext: async (input: NewContextInput) => {
    const created = await tauriClient.createContext(input);
    const targetCategoryId = created.categoryId ?? input.categoryId;
    if (targetCategoryId) {
      const contexts = await tauriClient.listContexts(targetCategoryId);
      set((state) => ({
        contexts,
        selectedContextId: created.id,
        selectedContextByCategory: {
          ...state.selectedContextByCategory,
          [targetCategoryId]: created.id,
        },
        metadataModalKind: null,
        metadataModalEditId: null,
      }));
    } else {
      set({
        contexts: [...get().contexts, created],
        selectedContextId: created.id,
        metadataModalKind: null,
        metadataModalEditId: null,
      });
    }
    const targetProjectId = created.projectId ?? input.projectId;
    if (targetProjectId) {
      void get().loadProjectContexts(targetProjectId);
    }
    return created;
  },

  updateContextItem: async (input, projectId, activeCategoryId) => {
    const updated = await tauriClient.updateContext(input);
    const targetCategoryId = updated.categoryId ?? activeCategoryId;
    const contexts = targetCategoryId
      ? await tauriClient.listContexts(targetCategoryId)
      : get().contexts.map((c) => (c.id === updated.id ? updated : c));
    set({
      contexts,
      entries: get().entries.map((e) =>
        e.contextId === updated.id ? { ...e, context: updated } : e,
      ),
      pinnedEntries: get().pinnedEntries.map((e) =>
        e.contextId === updated.id ? { ...e, context: updated } : e,
      ),
      metadataModalKind: null,
      metadataModalEditId: null,
    });
    if (projectId) {
      void get().loadProjectContexts(projectId);
      if (activeCategoryId) {
        void get().refreshActiveCategoryStream(projectId, activeCategoryId);
      }
    }
    return updated;
  },

  deleteContextItem: async (contextId, projectId, activeCategoryId) => {
    await tauriClient.deleteContext(contextId);
    const contexts = activeCategoryId
      ? await tauriClient.listContexts(activeCategoryId)
      : get().contexts.filter((c) => c.id !== contextId);
    const nextSelected =
      get().selectedContextId === contextId ? null : get().selectedContextId;
    set((state) => ({
      contexts,
      selectedContextId: nextSelected,
      selectedContextByCategory: activeCategoryId
        ? { ...state.selectedContextByCategory, [activeCategoryId]: nextSelected }
        : state.selectedContextByCategory,
      entries: state.entries.map((e) =>
        e.contextId === contextId ? { ...e, contextId: null, context: null } : e,
      ),
      pinnedEntries: state.pinnedEntries.map((e) =>
        e.contextId === contextId ? { ...e, contextId: null, context: null } : e,
      ),
      metadataModalEditId:
        state.metadataModalEditId === contextId ? null : state.metadataModalEditId,
    }));
    if (projectId) {
      void get().loadProjectContexts(projectId);
      if (activeCategoryId) {
        void get().refreshActiveCategoryStream(projectId, activeCategoryId);
      }
    }
  },

  createAndSelectEntryType: async (input: NewEntryTypeInput) => {
    const created = await tauriClient.createEntryType(input);
    const targetCategoryId = created.categoryId ?? input.categoryId;
    if (targetCategoryId) {
      const entryTypes = await tauriClient.listEntryTypes(targetCategoryId);
      set((state) => ({
        entryTypes,
        selectedEntryTypeId: created.id,
        selectedEntryTypeByCategory: {
          ...state.selectedEntryTypeByCategory,
          [targetCategoryId]: created.id,
        },
        metadataModalKind: null,
        metadataModalEditId: null,
      }));
    } else {
      set({
        entryTypes: [...get().entryTypes, created],
        selectedEntryTypeId: created.id,
        metadataModalKind: null,
        metadataModalEditId: null,
      });
    }
    return created;
  },

  updateEntryTypeItem: async (input, projectId, activeCategoryId) => {
    const updated = await tauriClient.updateEntryType(input);
    const targetCategoryId = updated.categoryId ?? activeCategoryId;
    const entryTypes = targetCategoryId
      ? await tauriClient.listEntryTypes(targetCategoryId)
      : get().entryTypes.map((t) => (t.id === updated.id ? updated : t));
    set({
      entryTypes,
      entries: get().entries.map((e) =>
        e.entryTypeId === updated.id ? { ...e, entryType: updated } : e,
      ),
      pinnedEntries: get().pinnedEntries.map((e) =>
        e.entryTypeId === updated.id ? { ...e, entryType: updated } : e,
      ),
      metadataModalKind: null,
      metadataModalEditId: null,
    });
    if (projectId && activeCategoryId) {
      void get().refreshActiveCategoryStream(projectId, activeCategoryId);
    }
    return updated;
  },

  deleteEntryTypeItem: async (typeId, projectId, activeCategoryId) => {
    await tauriClient.deleteEntryType(typeId);
    const entryTypes = activeCategoryId
      ? await tauriClient.listEntryTypes(activeCategoryId)
      : get().entryTypes.filter((t) => t.id !== typeId);
    const nextSelected =
      get().selectedEntryTypeId === typeId ? null : get().selectedEntryTypeId;
    set((state) => ({
      entryTypes,
      selectedEntryTypeId: nextSelected,
      selectedEntryTypeByCategory: activeCategoryId
        ? { ...state.selectedEntryTypeByCategory, [activeCategoryId]: nextSelected }
        : state.selectedEntryTypeByCategory,
      entries: state.entries.map((e) =>
        e.entryTypeId === typeId ? { ...e, entryTypeId: null, entryType: null } : e,
      ),
      pinnedEntries: state.pinnedEntries.map((e) =>
        e.entryTypeId === typeId ? { ...e, entryTypeId: null, entryType: null } : e,
      ),
      metadataModalEditId:
        state.metadataModalEditId === typeId ? null : state.metadataModalEditId,
    }));
    if (projectId && activeCategoryId) {
      void get().refreshActiveCategoryStream(projectId, activeCategoryId);
    }
  },

  sendEntry: async (projectId: string, categoryId: string) => {
    const { draftBody, stagedFilePaths, selectedContextId, selectedEntryTypeId } = get();
    const cleanedBody = draftBody.trimEnd();
    if (!cleanedBody.trim() && stagedFilePaths.length === 0) {
      return;
    }

    const payload: NewEntryInput = {
      projectId,
      categoryId,
      contextId: selectedContextId,
      entryTypeId: selectedEntryTypeId,
      bodyMarkdown: cleanedBody,
      attachmentSourcePaths: stagedFilePaths,
    };

    try {
      await tauriClient.createEntry(payload);
      const [entries, backlinks, projectTopics] = await Promise.all([
        tauriClient.listEntries(categoryId),
        tauriClient.listCategoryBacklinks(categoryId),
        tauriClient.listProjectTopics(projectId),
      ]);
      /* The composer stays usable while the entry is saved: clear only what was sent, so text
      typed or files staged meanwhile survive, and show the reloaded stream only when its
      channel is still the open one */
      const current = get();
      const isSameChannel =
        useProjectStore.getState().activeCategoryId === categoryId;
      set({
        ...(isSameChannel ? { entries, backlinks, projectTopics } : {}),
        draftBody: current.draftBody === draftBody ? "" : current.draftBody,
        stagedFilePaths: current.stagedFilePaths.filter(
          (path) => !stagedFilePaths.includes(path),
        ),
        streamError: null,
      });
      useProjectStore.getState().setCategoryEntryCount(categoryId, entries.length);
    } catch (err) {
      set({ streamError: extractErrorMessage(err) });
    }
  },

  startEditingEntry: (entryId) => set({ editingEntryId: entryId }),

  saveEditedEntry: async (input: UpdateEntryInput) => {
    try {
      const updated = await tauriClient.updateEntry({
        ...input,
        bodyMarkdown: input.bodyMarkdown.trimEnd(),
      });
      const [entries, pinnedEntries, backlinks, projectTopics] = await Promise.all([
        tauriClient.listEntries(updated.categoryId),
        tauriClient.listPinnedEntries(updated.categoryId),
        tauriClient.listCategoryBacklinks(updated.categoryId),
        tauriClient.listProjectTopics(updated.projectId),
      ]);
      set({
        entries,
        pinnedEntries,
        backlinks,
        projectTopics,
        editingEntryId: null,
        streamError: null,
      });
    } catch (err) {
      set({ streamError: extractErrorMessage(err) });
    }
  },

  togglePinEntry: async (entry: Entry) => {
    try {
      await tauriClient.setEntryPinned(entry.id, !entry.isPinned);
      const [entries, pinnedEntries] = await Promise.all([
        tauriClient.listEntries(entry.categoryId),
        tauriClient.listPinnedEntries(entry.categoryId),
      ]);
      set({ entries, pinnedEntries, streamError: null });
    } catch (err) {
      set({ streamError: extractErrorMessage(err) });
    }
  },

  deleteEntry: async (projectId: string, categoryId: string, entryId: string) => {
    try {
      await tauriClient.deleteEntry(entryId);
      const [entries, pinnedEntries, backlinks, projectTopics] = await Promise.all([
        tauriClient.listEntries(categoryId),
        tauriClient.listPinnedEntries(categoryId),
        tauriClient.listCategoryBacklinks(categoryId),
        tauriClient.listProjectTopics(projectId),
      ]);
      set({
        entries,
        pinnedEntries,
        backlinks,
        projectTopics,
        streamError: null,
      });
      useProjectStore.getState().setCategoryEntryCount(categoryId, entries.length);
    } catch (err) {
      set({ streamError: extractErrorMessage(err) });
    }
  },

  switchEntryTaskColumn: async (entryId: string, targetColumnId: string) => {
    try {
      const updated = await tauriClient.setEntryKanbanColumn(entryId, targetColumnId);
      set({
        entries: get().entries.map((e) => (e.id === updated.id ? updated : e)),
        pinnedEntries: get().pinnedEntries.map((e) =>
          e.id === updated.id ? updated : e,
        ),
        streamError: null,
      });
    } catch (err) {
      set({ streamError: extractErrorMessage(err) });
    }
  },

  linkEntryToTask: async (entryId: string, taskId: string | null) => {
    try {
      const updated = await tauriClient.linkEntryToKanbanTask(entryId, taskId);
      set({
        entries: get().entries.map((e) => (e.id === updated.id ? updated : e)),
        pinnedEntries: get().pinnedEntries.map((e) =>
          e.id === updated.id ? updated : e,
        ),
        streamError: null,
      });
    } catch (err) {
      set({ streamError: extractErrorMessage(err) });
    }
  },

  revealAttachment: async (storedVaultPath: string) => {
    try {
      await tauriClient.revealVaultFileInExplorer(storedVaultPath);
    } catch (err) {
      set({ streamError: extractErrorMessage(err) });
    }
  },

  clearStreamError: () => set({ streamError: null }),
}));
