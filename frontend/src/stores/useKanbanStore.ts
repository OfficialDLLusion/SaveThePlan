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
import type {
  KanbanColumnRecord,
  KanbanTask,
  NewKanbanColumnInput,
  NewKanbanTaskInput,
  UpdateKanbanColumnInput,
  UpdateKanbanTaskInput,
} from "../types/kanban";
import type { Entry } from "../types/stream";

interface KanbanStoreState {
  loadedProjectId: string | null;
  columns: KanbanColumnRecord[];
  tasks: KanbanTask[];
  categoryFilterId: string | null;
  kanbanError: string | null;

  resetForProject: (projectId: string | null) => void;
  loadProjectTasks: (projectId: string, categoryFilterId?: string | null) => Promise<void>;
  loadProjectColumnsOnly: (projectId: string) => Promise<void>;
  setCategoryFilter: (projectId: string, categoryFilterId: string | null) => Promise<void>;

  createColumn: (input: NewKanbanColumnInput) => Promise<KanbanColumnRecord>;
  updateColumn: (input: UpdateKanbanColumnInput) => Promise<KanbanColumnRecord>;
  reorderColumns: (projectId: string, orderedColumnIds: string[]) => Promise<void>;
  deleteColumn: (
    projectId: string,
    columnId: string,
    fallbackColumnId?: string | null,
  ) => Promise<void>;

  promoteEntryToKanban: (
    entry: Entry,
    targetColumnId?: string | null,
  ) => Promise<KanbanTask>;
  createTask: (input: NewKanbanTaskInput) => Promise<KanbanTask>;
  updateTask: (input: UpdateKanbanTaskInput) => Promise<KanbanTask>;
  moveTask: (taskId: string, targetColumnId: string, position: number) => Promise<void>;
  deleteTask: (projectId: string, taskId: string) => Promise<void>;
  clearKanbanError: () => void;
}

function deriveEntryTaskTitle(bodyMarkdown: string): string {
  const firstNonEmpty =
    bodyMarkdown
      .split("\n")
      .map((line) => line.replace(/^[#>*\s]+/, "").trim())
      .find((line) => line.length > 0) ?? "";

  const cleaned = firstNonEmpty
    .replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_, target: string, alias?: string) =>
      (alias ?? target).trim(),
    )
    .replace(/\s+/g, " ")
    .trim();

  if (!cleaned) {
    return "Follow up on channel entry";
  }
  return cleaned.length > 88 ? `${cleaned.slice(0, 88)}...` : cleaned;
}

export const useKanbanStore = create<KanbanStoreState>()((set, get) => ({
  loadedProjectId: null,
  columns: [],
  tasks: [],
  categoryFilterId: null,
  kanbanError: null,

  resetForProject: (projectId) => {
    if (get().loadedProjectId !== projectId) {
      set({
        loadedProjectId: projectId,
        columns: [],
        tasks: [],
        categoryFilterId: null,
        kanbanError: null,
      });
    }
  },

  loadProjectTasks: async (projectId, categoryFilterId = null) => {
    if (get().loadedProjectId !== projectId) {
      set({
        loadedProjectId: projectId,
        columns: [],
        tasks: [],
        categoryFilterId,
        kanbanError: null,
      });
    }
    try {
      const [columns, tasks] = await Promise.all([
        tauriClient.listKanbanColumns(projectId),
        tauriClient.listKanbanTasks(projectId, categoryFilterId),
      ]);
      if (get().loadedProjectId !== projectId) {
        return;
      }
      set({ loadedProjectId: projectId, columns, tasks, categoryFilterId, kanbanError: null });
    } catch (err) {
      if (get().loadedProjectId !== projectId) {
        return;
      }
      set({ kanbanError: extractErrorMessage(err) });
    }
  },

  loadProjectColumnsOnly: async (projectId) => {
    if (get().loadedProjectId !== projectId) {
      set({
        loadedProjectId: projectId,
        columns: [],
        tasks: [],
        categoryFilterId: null,
      });
    }
    try {
      const columns = await tauriClient.listKanbanColumns(projectId);
      if (get().loadedProjectId !== projectId) {
        return;
      }
      set({ loadedProjectId: projectId, columns });
    } catch {
      /* Silent when transitioning */
    }
  },

  setCategoryFilter: async (projectId, categoryFilterId) => {
    await get().loadProjectTasks(projectId, categoryFilterId);
  },

  createColumn: async (input) => {
    const created = await tauriClient.createKanbanColumn(input);
    const columns = await tauriClient.listKanbanColumns(input.projectId);
    if (get().loadedProjectId === input.projectId) {
      set({ columns, kanbanError: null });
    }
    return created;
  },

  updateColumn: async (input) => {
    const updated = await tauriClient.updateKanbanColumn(input);
    const [columns, tasks] = await Promise.all([
      tauriClient.listKanbanColumns(updated.projectId),
      tauriClient.listKanbanTasks(updated.projectId, get().categoryFilterId),
    ]);
    if (get().loadedProjectId === updated.projectId) {
      set({ columns, tasks, kanbanError: null });
    }
    return updated;
  },

  reorderColumns: async (projectId, orderedColumnIds) => {
    try {
      const columns = await tauriClient.reorderKanbanColumns(
        projectId,
        orderedColumnIds,
      );
      if (get().loadedProjectId === projectId) {
        set({ columns, kanbanError: null });
      }
    } catch (err) {
      set({ kanbanError: extractErrorMessage(err) });
    }
  },

  deleteColumn: async (projectId, columnId, fallbackColumnId = null) => {
    try {
      const columns = await tauriClient.deleteKanbanColumn(
        columnId,
        fallbackColumnId,
      );
      const tasks = await tauriClient.listKanbanTasks(
        projectId,
        get().categoryFilterId,
      );
      if (get().loadedProjectId === projectId) {
        set({ columns, tasks, kanbanError: null });
      }
    } catch (err) {
      set({ kanbanError: extractErrorMessage(err) });
    }
  },

  promoteEntryToKanban: async (entry, targetColumnId = null) => {
    const state = get();
    let projectColumns =
      state.loadedProjectId === entry.projectId ? state.columns : [];
    if (projectColumns.length === 0) {
      projectColumns = await tauriClient.listKanbanColumns(entry.projectId);
    }
    const resolvedColumnId = targetColumnId ?? projectColumns[0]?.id ?? null;

    const created = await tauriClient.createKanbanTask({
      projectId: entry.projectId,
      columnId: resolvedColumnId,
      categoryId: entry.categoryId,
      sourceEntryId: entry.id,
      contextId: entry.contextId,
      title: deriveEntryTaskTitle(entry.bodyMarkdown),
      description: entry.bodyMarkdown || null,
      priority: "normal",
    });

    const [columns, tasks] = await Promise.all([
      tauriClient.listKanbanColumns(entry.projectId),
      tauriClient.listKanbanTasks(entry.projectId, get().categoryFilterId),
    ]);
    if (get().loadedProjectId === entry.projectId || get().loadedProjectId === null) {
      set({
        loadedProjectId: entry.projectId,
        columns,
        tasks,
        kanbanError: null,
      });
    }
    return created;
  },

  createTask: async (input) => {
    const created = await tauriClient.createKanbanTask(input);
    const [columns, tasks] = await Promise.all([
      tauriClient.listKanbanColumns(input.projectId),
      tauriClient.listKanbanTasks(input.projectId, get().categoryFilterId),
    ]);
    if (get().loadedProjectId === input.projectId || get().loadedProjectId === null) {
      set({
        loadedProjectId: input.projectId,
        columns,
        tasks,
        kanbanError: null,
      });
    }
    return created;
  },

  updateTask: async (input) => {
    const updated = await tauriClient.updateKanbanTask(input);
    const tasks = await tauriClient.listKanbanTasks(
      updated.projectId,
      get().categoryFilterId,
    );
    if (get().loadedProjectId === updated.projectId) {
      set({
        tasks,
        kanbanError: null,
      });
    }
    return updated;
  },

  moveTask: async (taskId, targetColumnId, position) => {
    try {
      const allTasks = await tauriClient.moveKanbanTask(
        taskId,
        targetColumnId,
        position,
      );
      const filterId = get().categoryFilterId;
      const visible = filterId
        ? allTasks.filter((t) => t.categoryId === filterId)
        : allTasks;
      set({ tasks: visible, kanbanError: null });
    } catch (err) {
      set({ kanbanError: extractErrorMessage(err) });
    }
  },

  deleteTask: async (projectId, taskId) => {
    try {
      await tauriClient.deleteKanbanTask(taskId);
      const tasks = await tauriClient.listKanbanTasks(projectId, get().categoryFilterId);
      if (get().loadedProjectId === projectId) {
        set({ tasks, kanbanError: null });
      }
    } catch (err) {
      set({ kanbanError: extractErrorMessage(err) });
    }
  },

  clearKanbanError: () => set({ kanbanError: null }),
}));
