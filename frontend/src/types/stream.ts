// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Category stream, Context, Type, Attachment, Backlink, Topic, and linked Kanban status interfaces */

import type { KanbanPriority } from "./kanban";

export interface EntryContext {
  id: string;
  projectId: string | null;
  categoryId: string | null;
  name: string;
  symbol: string;
  colorPreset: string;
  colorHex: string;
  sortOrder: number;
  createdAt: number;
  updatedAt: number;
}

export interface NewContextInput {
  projectId: string | null;
  categoryId: string | null;
  name: string;
  symbol: string;
  colorPreset: string;
  colorHex: string;
}

export interface UpdateContextInput {
  id: string;
  name: string;
  symbol: string;
  colorPreset: string;
  colorHex: string;
  sortOrder: number;
}

export interface EntryType {
  id: string;
  projectId: string | null;
  categoryId: string | null;
  name: string;
  symbol: string;
  colorPreset: string;
  colorHex: string;
  sortOrder: number;
  createdAt: number;
  updatedAt: number;
}

export interface NewEntryTypeInput {
  projectId: string | null;
  categoryId: string | null;
  name: string;
  symbol: string;
  colorPreset: string;
  colorHex: string;
}

export interface UpdateEntryTypeInput {
  id: string;
  name: string;
  symbol: string;
  colorPreset: string;
  colorHex: string;
  sortOrder: number;
}

export interface Attachment {
  id: string;
  entryId: string;
  projectId: string;
  originalFileName: string;
  storedVaultPath: string;
  extension: string;
  byteSize: number;
  blake3Hash: string;
  createdAt: number;
}

export interface Backlink {
  id: string;
  projectId: string;
  sourceEntryId: string;
  sourceCategoryId: string;
  sourceCategoryName: string | null;
  sourceEntryExcerpt: string | null;
  targetCategoryId: string | null;
  targetCategoryName: string;
  targetNameNormalized: string;
  createdAt: number;
}

export interface Topic {
  id: string;
  projectId: string;
  tagNormalized: string;
  displayTag: string;
  entryCount: number;
  createdAt: number;
}

export interface EntryLinkedTask {
  taskId: string;
  title: string;
  columnId: string;
  columnSlug: string;
  columnName: string;
  columnColorHex: string;
  isDoneColumn: boolean;
  priority: KanbanPriority;
}

export interface Entry {
  id: string;
  projectId: string;
  categoryId: string;
  contextId: string | null;
  context: EntryContext | null;
  entryTypeId: string | null;
  entryType: EntryType | null;
  bodyMarkdown: string;
  vaultFilePath: string;
  isPinned: boolean;
  pinnedAt: number | null;
  attachments: Attachment[];
  topics: string[];
  outgoingLinks: string[];
  linkedTask: EntryLinkedTask | null;
  createdAt: number;
  updatedAt: number;
}

export interface NewEntryInput {
  projectId: string;
  categoryId: string;
  contextId: string | null;
  entryTypeId: string | null;
  bodyMarkdown: string;
  attachmentSourcePaths: string[];
}

export interface UpdateEntryInput {
  id: string;
  contextId: string | null;
  entryTypeId: string | null;
  bodyMarkdown: string;
}

export interface MetadataColorChoice {
  id: string;
  label: string;
  hex: string;
}
