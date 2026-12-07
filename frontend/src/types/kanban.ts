// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Dynamic Project Plan Kanban Board and FTS5 Global Search interfaces */

export type KanbanStatus = string;

export type KanbanPriority = "low" | "normal" | "high" | "urgent";

export interface KanbanColumnRecord {
  id: string;
  projectId: string;
  slug: string;
  name: string;
  colorHex: string;
  isDoneColumn: boolean;
  position: number;
  createdAt: number;
  updatedAt: number;
}

export interface NewKanbanColumnInput {
  projectId: string;
  name: string;
  colorHex?: string | null;
  isDoneColumn?: boolean | null;
}

export interface UpdateKanbanColumnInput {
  id: string;
  name: string;
  colorHex?: string | null;
  isDoneColumn?: boolean | null;
}

export interface KanbanTask {
  id: string;
  projectId: string;
  columnId: string;
  columnName: string;
  columnColorHex: string;
  isDoneColumn: boolean;
  categoryId: string | null;
  categoryName: string | null;
  sourceEntryId: string | null;
  contextId: string | null;
  title: string;
  description: string;
  status: string;
  priority: KanbanPriority;
  position: number;
  vaultFilePath: string;
  completedAt: number | null;
  createdAt: number;
  updatedAt: number;
}

export interface NewKanbanTaskInput {
  projectId: string;
  columnId?: string | null;
  categoryId: string | null;
  sourceEntryId: string | null;
  contextId: string | null;
  title: string;
  description: string | null;
  status?: string | null;
  priority: KanbanPriority | null;
}

export interface UpdateKanbanTaskInput {
  id: string;
  columnId?: string | null;
  categoryId: string | null;
  contextId: string | null;
  title: string;
  description: string;
  status?: string | null;
  priority: KanbanPriority;
  position: number;
}

export type SearchHitKind = "entry" | "kanban_task";

export interface GlobalSearchHit {
  kind: SearchHitKind;
  itemId: string;
  projectId: string;
  projectName: string;
  categoryId: string | null;
  categoryName: string | null;
  titleOrPreview: string;
  snippet: string;
  rankScore: number;
  createdAt: number;
}

export interface GlobalSearchResults {
  query: string;
  entryHits: GlobalSearchHit[];
  kanbanHits: GlobalSearchHit[];
  totalCount: number;
}
