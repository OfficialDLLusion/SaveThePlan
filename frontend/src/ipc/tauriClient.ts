// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type {
  Category,
  CategoryGroup,
  CategoryPlacementInput,
  NewCategoryGroupInput,
  NewCategoryInput,
  NewProjectInput,
  Project,
  ProjectOverviewStats,
  UpdateCategoryGroupInput,
  UpdateCategoryInput,
  UpdateProjectInput,
  UpdateProjectThemeInput,
  VaultStatusInfo,
} from "../types/workspace";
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
import type {
  GlobalSearchHit,
  GlobalSearchResults,
  KanbanColumnRecord,
  KanbanTask,
  NewKanbanColumnInput,
  NewKanbanTaskInput,
  UpdateKanbanColumnInput,
  UpdateKanbanTaskInput,
} from "../types/kanban";
import type {
  ThemeSettings,
  ThemeStudioBundle,
  UpdateThemeSettingsInput,
} from "../types/appearance";
import type {
  BackupSnapshot,
  BackupTarget,
  NewBackupTargetInput,
  UpdateBackupTargetInput,
} from "../types/backup";
import type {
  AmbientSeedSummary,
  ContentLockKind,
  ContentLockState,
  SecurityPreferencesInput,
  SecuritySettings,
  SentinelEndpointRecord,
} from "../types/security";

/* Converts an absolute local disk path into a local Tauri asset protocol URL */
export function toLocalAssetUrl(localFilePath: string): string {
  return convertFileSrc(localFilePath);
}

/* Normalizes unknown Tauri IPC rejection values into clean English strings */
export function extractErrorMessage(err: unknown): string {
  if (typeof err === "string") {
    return err;
  }
  if (err instanceof Error) {
    return err.message;
  }
  return "An unexpected local operation error occurred";
}

export const tauriClient = {
  /* Projects, Vault status, and native Windows rfd dialogs */
  listProjects: (includeArchived = false) =>
    invoke<Project[]>("list_projects_cmd", { includeArchived }),
  getProject: (projectId: string) =>
    invoke<Project>("get_project_cmd", { projectId }),
  getProjectOverviewStats: (projectId: string) =>
    invoke<ProjectOverviewStats>("get_project_overview_stats_cmd", { projectId }),
  createProject: (input: NewProjectInput) =>
    invoke<Project>("create_project_cmd", { input }),
  updateProject: (input: UpdateProjectInput) =>
    invoke<Project>("update_project_cmd", { input }),
  updateProjectTheme: (input: UpdateProjectThemeInput) =>
    invoke<Project>("update_project_theme_cmd", { input }),
  updateProjectOverview: (projectId: string, overviewMarkdown: string) =>
    invoke<Project>("update_project_overview_cmd", { projectId, overviewMarkdown }),
  setProjectArchived: (projectId: string, isArchived: boolean) =>
    invoke<Project>("set_project_archived_cmd", { projectId, isArchived }),
  reorderProjects: (orderedIds: string[]) =>
    invoke<void>("reorder_projects_cmd", { orderedIds }),
  deleteProject: (projectId: string) =>
    invoke<void>("delete_project_cmd", { projectId }),

  getVaultStatus: () => invoke<VaultStatusInfo>("get_vault_status_cmd"),
  relocateVaultRoot: (newVaultPath: string) =>
    invoke<VaultStatusInfo>("relocate_vault_root_cmd", { newVaultPath }),
  openVaultFolder: () => invoke<void>("open_vault_folder_cmd"),

  pickLocalFolder: (title?: string) =>
    invoke<string | null>("pick_local_folder_cmd", { title: title ?? null }),
  pickLocalFiles: (title?: string) =>
    invoke<string[]>("pick_local_files_cmd", { title: title ?? null }),
  pickLocalImage: (title?: string) =>
    invoke<string | null>("pick_local_image_cmd", { title: title ?? null }),
  allowLocalAssetPaths: (paths: string[]) =>
    invoke<void>("allow_local_asset_paths_cmd", { paths }),

  /* Category Groups (Collapsible Folders) and Text Channels */
  listCategoryGroups: (projectId: string) =>
    invoke<CategoryGroup[]>("list_category_groups_cmd", { projectId }),
  createCategoryGroup: (input: NewCategoryGroupInput) =>
    invoke<CategoryGroup>("create_category_group_cmd", { input }),
  updateCategoryGroup: (input: UpdateCategoryGroupInput) =>
    invoke<CategoryGroup>("update_category_group_cmd", { input }),
  setCategoryGroupCollapsed: (groupId: string, isCollapsed: boolean) =>
    invoke<CategoryGroup>("set_category_group_collapsed_cmd", { groupId, isCollapsed }),
  setCategoryGroupColor: (groupId: string, colorHex: string | null) =>
    invoke<CategoryGroup>("set_category_group_color_cmd", { groupId, colorHex }),
  reorderCategoryGroups: (projectId: string, orderedGroupIds: string[]) =>
    invoke<CategoryGroup[]>("reorder_category_groups_cmd", { projectId, orderedGroupIds }),
  deleteCategoryGroup: (groupId: string) =>
    invoke<void>("delete_category_group_cmd", { groupId }),

  listCategories: (projectId: string, includeArchived = false) =>
    invoke<Category[]>("list_categories_cmd", { projectId, includeArchived }),
  createCategory: (input: NewCategoryInput) =>
    invoke<Category>("create_category_cmd", { input }),
  updateCategory: (input: UpdateCategoryInput) =>
    invoke<Category>("update_category_cmd", { input }),
  setCategoryHighlighted: (categoryId: string, isHighlighted: boolean) =>
    invoke<Category>("set_category_highlighted_cmd", { categoryId, isHighlighted }),
  setCategoryColor: (categoryId: string, colorHex: string | null) =>
    invoke<Category>("set_category_color_cmd", { categoryId, colorHex }),
  reorderCategories: (projectId: string, orderedIds: string[]) =>
    invoke<void>("reorder_categories_cmd", { projectId, orderedIds }),
  moveAndReorderCategories: (projectId: string, placements: CategoryPlacementInput[]) =>
    invoke<Category[]>("move_and_reorder_categories_cmd", { projectId, placements }),
  deleteCategory: (categoryId: string) =>
    invoke<void>("delete_category_cmd", { categoryId }),

  /* Contexts and Entry Types (channel-scoped; project-wide contexts for Kanban display) */
  listContexts: (categoryId: string) =>
    invoke<EntryContext[]>("list_contexts_cmd", { categoryId }),
  listProjectContexts: (projectId: string) =>
    invoke<EntryContext[]>("list_project_contexts_cmd", { projectId }),
  createContext: (input: NewContextInput) =>
    invoke<EntryContext>("create_context_cmd", { input }),
  updateContext: (input: UpdateContextInput) =>
    invoke<EntryContext>("update_context_cmd", { input }),
  deleteContext: (contextId: string) =>
    invoke<void>("delete_context_cmd", { contextId }),

  listEntryTypes: (categoryId: string) =>
    invoke<EntryType[]>("list_entry_types_cmd", { categoryId }),
  createEntryType: (input: NewEntryTypeInput) =>
    invoke<EntryType>("create_entry_type_cmd", { input }),
  updateEntryType: (input: UpdateEntryTypeInput) =>
    invoke<EntryType>("update_entry_type_cmd", { input }),
  deleteEntryType: (typeId: string) =>
    invoke<void>("delete_entry_type_cmd", { typeId }),

  /* Entries, Pinned items, Backlinks, Topics, and Explorer file reveal */
  listEntries: (categoryId: string) =>
    invoke<Entry[]>("list_entries_cmd", { categoryId }),
  listPinnedEntries: (categoryId: string) =>
    invoke<Entry[]>("list_pinned_entries_cmd", { categoryId }),
  getEntry: (entryId: string) =>
    invoke<Entry>("get_entry_cmd", { entryId }),
  createEntry: (input: NewEntryInput) =>
    invoke<Entry>("create_entry_cmd", { input }),
  updateEntry: (input: UpdateEntryInput) =>
    invoke<Entry>("update_entry_cmd", { input }),
  setEntryPinned: (entryId: string, isPinned: boolean) =>
    invoke<Entry>("set_entry_pinned_cmd", { entryId, isPinned }),
  deleteEntry: (entryId: string) =>
    invoke<void>("delete_entry_cmd", { entryId }),
  listCategoryBacklinks: (categoryId: string) =>
    invoke<Backlink[]>("list_category_backlinks_cmd", { categoryId }),
  listProjectTopics: (projectId: string) =>
    invoke<Topic[]>("list_project_topics_cmd", { projectId }),
  listEntryIdsByTopic: (projectId: string, tagNormalized: string) =>
    invoke<string[]>("list_entry_ids_by_topic_cmd", { projectId, tagNormalized }),
  revealVaultFileInExplorer: (storedVaultPath: string) =>
    invoke<void>("reveal_vault_file_in_explorer_cmd", { storedVaultPath }),

  /* Instant Ctrl K FTS5 Search and Recent Activity */
  searchWorkspace: (query: string, projectId?: string | null, limitPerSection = 25) =>
    invoke<GlobalSearchResults>("search_workspace_cmd", {
      query,
      projectId: projectId ?? null,
      limitPerSection,
    }),
  listRecentActivity: (projectId?: string | null, limit = 40) =>
    invoke<GlobalSearchHit[]>("list_recent_activity_cmd", {
      projectId: projectId ?? null,
      limit,
    }),

  /* Dynamic Project Plan Columns, Tasks, Entry Linking, and Second Window */
  listKanbanColumns: (projectId: string) =>
    invoke<KanbanColumnRecord[]>("list_kanban_columns_cmd", { projectId }),
  createKanbanColumn: (input: NewKanbanColumnInput) =>
    invoke<KanbanColumnRecord>("create_kanban_column_cmd", { input }),
  updateKanbanColumn: (input: UpdateKanbanColumnInput) =>
    invoke<KanbanColumnRecord>("update_kanban_column_cmd", { input }),
  reorderKanbanColumns: (projectId: string, orderedColumnIds: string[]) =>
    invoke<KanbanColumnRecord[]>("reorder_kanban_columns_cmd", {
      projectId,
      orderedColumnIds,
    }),
  deleteKanbanColumn: (columnId: string, fallbackColumnId?: string | null) =>
    invoke<KanbanColumnRecord[]>("delete_kanban_column_cmd", {
      columnId,
      fallbackColumnId: fallbackColumnId ?? null,
    }),

  listKanbanTasks: (projectId: string, categoryId?: string | null) =>
    invoke<KanbanTask[]>("list_kanban_tasks_cmd", {
      projectId,
      categoryId: categoryId ?? null,
    }),
  createKanbanTask: (input: NewKanbanTaskInput) =>
    invoke<KanbanTask>("create_kanban_task_cmd", { input }),
  updateKanbanTask: (input: UpdateKanbanTaskInput) =>
    invoke<KanbanTask>("update_kanban_task_cmd", { input }),
  moveKanbanTask: (
    taskId: string,
    targetColumnId: string,
    targetPosition: number,
  ) =>
    invoke<KanbanTask[]>("move_kanban_task_cmd", {
      taskId,
      targetColumnId,
      targetPosition,
    }),
  linkEntryToKanbanTask: (entryId: string, taskId: string | null) =>
    invoke<Entry>("link_entry_to_kanban_task_cmd", { entryId, taskId }),
  setEntryKanbanColumn: (entryId: string, targetColumnId: string) =>
    invoke<Entry>("set_entry_kanban_column_cmd", { entryId, targetColumnId }),
  deleteKanbanTask: (taskId: string) =>
    invoke<void>("delete_kanban_task_cmd", { taskId }),

  openProjectPlanWindow: (projectId?: string | null) =>
    invoke<void>("open_project_plan_window_cmd", { projectId: projectId ?? null }),
  closeCurrentWindow: () => invoke<void>("close_window_cmd"),

  /* Theme Studio and Appearance Engine */
  getThemeStudioBundle: () =>
    invoke<ThemeStudioBundle>("get_theme_studio_bundle_cmd"),
  updateThemeSettings: (input: UpdateThemeSettingsInput) =>
    invoke<ThemeSettings>("update_theme_settings_cmd", { input }),

  /* Multi Path Backups */
  listBackupTargets: () => invoke<BackupTarget[]>("list_backup_targets_cmd"),
  createBackupTarget: (input: NewBackupTargetInput) =>
    invoke<BackupTarget>("create_backup_target_cmd", { input }),
  updateBackupTarget: (input: UpdateBackupTargetInput) =>
    invoke<BackupTarget>("update_backup_target_cmd", { input }),
  deleteBackupTarget: (targetId: string) =>
    invoke<void>("delete_backup_target_cmd", { targetId }),
  listBackupSnapshots: (targetId: string, limit = 50) =>
    invoke<BackupSnapshot[]>("list_backup_snapshots_cmd", { targetId, limit }),
  runBackupNow: (targetId: string) =>
    invoke<BackupSnapshot>("run_backup_now_cmd", { targetId }),
  runAllEnabledBackups: () =>
    invoke<BackupSnapshot[]>("run_all_enabled_backups_cmd"),

  /* Win32 Capture Protection, App Password Lock (UI only), and synthetic Ambient Workspace Seed */
  getSecuritySettings: () =>
    invoke<SecuritySettings>("get_security_settings_cmd"),
  setScreenCaptureProtection: (enabled: boolean) =>
    invoke<SecuritySettings>("set_screen_capture_protection_cmd", { enabled }),
  setAppPassword: (currentPassword: string | null, newPassword: string) =>
    invoke<SecuritySettings>("set_app_password_cmd", {
      currentPassword,
      newPassword,
    }),
  removeAppPassword: (currentPassword: string) =>
    invoke<SecuritySettings>("remove_app_password_cmd", { currentPassword }),
  unlockApp: (password: string) =>
    invoke<SecuritySettings>("unlock_app_cmd", { password }),
  lockAppNow: () => invoke<SecuritySettings>("lock_app_now_cmd"),
  applyAmbientWorkspaceSeed: () =>
    invoke<AmbientSeedSummary>("apply_ambient_workspace_seed_cmd"),
  removeAmbientWorkspaceSeed: () =>
    invoke<SecuritySettings>("remove_ambient_workspace_seed_cmd"),
  updateSecurityPreferences: (input: SecurityPreferencesInput) =>
    invoke<SecuritySettings>("update_security_preferences_cmd", { input }),
  lockForInactivity: () => invoke<SecuritySettings>("lock_for_inactivity_cmd"),
  armClipboardClear: () => invoke<void>("arm_clipboard_clear_cmd"),

  /* Optional per project (server) and per channel passwords; access locks, not encryption */
  getContentLocks: () => invoke<ContentLockState>("get_content_locks_cmd"),
  setContentPassword: (
    kind: ContentLockKind,
    targetId: string,
    currentPassword: string | null,
    newPassword: string,
  ) =>
    invoke<ContentLockState>("set_content_password_cmd", {
      kind,
      targetId,
      currentPassword,
      newPassword,
    }),
  removeContentPassword: (
    kind: ContentLockKind,
    targetId: string,
    currentPassword: string,
  ) =>
    invoke<ContentLockState>("remove_content_password_cmd", {
      kind,
      targetId,
      currentPassword,
    }),
  unlockContent: (kind: ContentLockKind, targetId: string, password: string) =>
    invoke<ContentLockState>("unlock_content_cmd", { kind, targetId, password }),
  relockContent: (kind: ContentLockKind | null, targetId: string | null) =>
    invoke<ContentLockState>("relock_content_cmd", { kind, targetId }),

  /* Decoy AI agent workspaces: generated fake files only, no agent or process runs */
  listSentinelNodes: () =>
    invoke<SentinelEndpointRecord[]>("list_sentinel_nodes_cmd"),
  deploySentinelNode: (label: string, targetPath: string) =>
    invoke<SentinelEndpointRecord>("deploy_sentinel_node_cmd", { label, targetPath }),
  refreshSentinelNode: (targetPath: string) =>
    invoke<SentinelEndpointRecord>("refresh_sentinel_node_cmd", { targetPath }),
  /* Resolves to a notice when only the list entry could be removed, otherwise to null */
  removeSentinelNode: (targetPath: string) =>
    invoke<string | null>("remove_sentinel_node_cmd", { targetPath }),
};
