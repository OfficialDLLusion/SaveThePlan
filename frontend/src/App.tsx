// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ThemeStudioModal } from "./components/appearance/ThemeStudioModal";
import { BackupManagerModal } from "./components/backups/BackupManagerModal";
import { KanbanBoard } from "./components/kanban/KanbanBoard";
import { ProjectOverview } from "./components/overview/ProjectOverview";
import { AllProjectsModal } from "./components/rail/AllProjectsModal";
import { ProjectModal } from "./components/rail/ProjectModal";
import { ProjectRail } from "./components/rail/ProjectRail";
import { GlobalSearchModal } from "./components/search/GlobalSearchModal";
import { AppLockScreen } from "./components/security/AppLockScreen";
import { ContentLockGate } from "./components/security/ContentLockGate";
import { ContentLockModal } from "./components/security/ContentLockModal";
import { SecurityCenterModal } from "./components/security/SecurityCenterModal";
import { SecurityRuntime } from "./components/security/SecurityRuntime";
import { SettingsModal } from "./components/settings/SettingsModal";
import { ConfirmDeleteModal } from "./components/shell/ConfirmDeleteModal";
import { FluentContextMenu } from "./components/shell/FluentContextMenu";
import { PointerDragGhost } from "./components/shell/PointerDragGhost";
import { WindowTopBar } from "./components/shell/WindowTopBar";
import { CategoryModal } from "./components/sidebar/CategoryModal";
import { ProjectSidebar } from "./components/sidebar/ProjectSidebar";
import { CategoryView } from "./components/stream/CategoryView";
import { MediaLightboxModal } from "./components/stream/MediaLightboxModal";
import { MetadataManagerModal } from "./components/stream/MetadataManagerModal";
import { floatNotesClient } from "./floatNotes/floatNotesClient";
import { useI18n } from "./i18n";
import { tauriClient } from "./ipc/tauriClient";
import { useBackupStore } from "./stores/useBackupStore";
import { useContextMenuStore } from "./stores/useContextMenuStore";
import {
  DELETE_MUTE_SYNC_EVENT,
  useDeleteConfirmStore,
} from "./stores/useDeleteConfirmStore";
import { useKanbanStore } from "./stores/useKanbanStore";
import { useLightboxStore } from "./stores/useLightboxStore";
import { useProjectStore } from "./stores/useProjectStore";
import { useSearchStore } from "./stores/useSearchStore";
import {
  isCategoryClosed,
  isProjectClosed,
  useSecurityStore,
} from "./stores/useSecurityStore";
import { useSettingsStore } from "./stores/useSettingsStore";
import { useStreamStore } from "./stores/useStreamStore";
import { useThemeStore } from "./stores/useThemeStore";
import type { WorkspaceSyncEvent } from "./types/security";
import { initUiZoom, resetUiZoom, stepUiZoom } from "./utils/uiZoom";

/* Floating notes that were open when the app was closed come back once the workspace is
unlocked. The backend does this only once per start, so a second call does nothing. */
function restoreFloatNoteWindows(isProjectPlanWindow: boolean): void {
  if (isProjectPlanWindow) {
    return;
  }
  void floatNotesClient.restoreOpenWindows().catch(() => {
    /* Not fatal: the notes stay available in the Notes menu */
  });
}

export const App: React.FC = () => {
  const { t } = useI18n();
  const queryParams = useMemo(() => new URLSearchParams(window.location.search), []);
  const isProjectPlanWindow = queryParams.get("window") === "project_plan";
  const initialQueryProjectId = queryParams.get("projectId");

  const projects = useProjectStore((s) => s.projects);
  const activeProjectId = useProjectStore((s) => s.activeProjectId);
  const activeCategoryId = useProjectStore((s) => s.activeCategoryId);
  const categoryGroups = useProjectStore((s) => s.categoryGroups);
  const categories = useProjectStore((s) => s.categories);
  const archivedCategories = useProjectStore((s) => s.archivedCategories);
  const stageMode = useProjectStore((s) => s.stageMode);
  const initializeWorkspace = useProjectStore((s) => s.initializeWorkspace);
  const refreshWorkspaceSilently = useProjectStore((s) => s.refreshWorkspaceSilently);
  const selectProject = useProjectStore((s) => s.selectProject);
  const selectCategory = useProjectStore((s) => s.selectCategory);
  const closeAllProjectsModal = useProjectStore((s) => s.closeAllProjectsModal);
  const closeProjectModal = useProjectStore((s) => s.closeProjectModal);
  const closeCategoryModal = useProjectStore((s) => s.closeCategoryModal);

  const loadProjectContexts = useStreamStore((s) => s.loadProjectContexts);
  const loadChannelMetadata = useStreamStore((s) => s.loadChannelMetadata);
  const refreshActiveCategoryStream = useStreamStore(
    (s) => s.refreshActiveCategoryStream,
  );
  const addStagedFilePaths = useStreamStore((s) => s.addStagedFilePaths);
  const closeMetadataModal = useStreamStore((s) => s.closeMetadataModal);

  const initializeTheme = useThemeStore((s) => s.initializeTheme);
  const syncActiveContext = useThemeStore((s) => s.syncActiveContext);
  const closeThemeStudio = useThemeStore((s) => s.closeThemeStudio);

  const openSearchModal = useSearchStore((s) => s.openSearchModal);
  const closeSearchModal = useSearchStore((s) => s.closeSearchModal);

  const closeBackupModal = useBackupStore((s) => s.closeBackupModal);

  const resetKanbanForProject = useKanbanStore((s) => s.resetForProject);
  const loadProjectTasks = useKanbanStore((s) => s.loadProjectTasks);
  const loadProjectColumnsOnly = useKanbanStore((s) => s.loadProjectColumnsOnly);

  const securitySettings = useSecurityStore((s) => s.securitySettings);
  const initializeSecurity = useSecurityStore((s) => s.initializeSecurity);
  const refreshSecuritySettings = useSecurityStore((s) => s.refreshSecuritySettings);
  const closeSecurityModal = useSecurityStore((s) => s.closeSecurityModal);
  const contentLocks = useSecurityStore((s) => s.contentLocks);
  const closeContentLockDialog = useSecurityStore((s) => s.closeContentLockDialog);
  const closeSettings = useSettingsStore((s) => s.closeSettings);

  const closeContextMenu = useContextMenuStore((s) => s.closeContextMenu);
  const closeLightbox = useLightboxStore((s) => s.closeLightbox);
  const cancelDeleteConfirm = useDeleteConfirmStore((s) => s.cancelDeleteConfirm);
  const setSuppressForSession = useDeleteConfirmStore(
    (s) => s.setSuppressForSession,
  );

  const [isOsFileHovering, setIsOsFileHovering] = useState(false);

  const isAppLocked = Boolean(
    securitySettings?.passwordLockEnabled && securitySettings?.isAppLocked,
  );

  /* Password protected server or channel that was not opened in this session */
  const isActiveProjectClosed = isProjectClosed(contentLocks, activeProjectId);
  const isActiveCategoryClosed =
    stageMode === "category" && isCategoryClosed(contentLocks, activeCategoryId);

  useEffect(() => {
    initUiZoom();
    void initializeTheme();
    void (async () => {
      const sec = await initializeSecurity();
      if (!sec || !sec.isAppLocked) {
        await initializeWorkspace(initialQueryProjectId);
        restoreFloatNoteWindows(isProjectPlanWindow);
      }
    })();
  }, [
    initializeTheme,
    initializeSecurity,
    initializeWorkspace,
    initialQueryProjectId,
    isProjectPlanWindow,
  ]);

  /* Sync 3-layer Appearance Engine (Global -> Per-Server Design -> Per-Category Color Theme) */
  useEffect(() => {
    const activeProject =
      projects.find((p) => p.id === activeProjectId) ?? null;

    let effectiveCategoryColor: string | null = null;
    if (!isProjectPlanWindow && stageMode === "category" && activeCategoryId) {
      const activeCat =
        categories.find((c) => c.id === activeCategoryId) ??
        archivedCategories.find((c) => c.id === activeCategoryId) ??
        null;
      const parentGroup = activeCat?.groupId
        ? categoryGroups.find((g) => g.id === activeCat.groupId) ?? null
        : null;
      effectiveCategoryColor =
        activeCat?.colorHex ?? parentGroup?.colorHex ?? null;
    }

    syncActiveContext({
      project: activeProject,
      categoryColorHex: effectiveCategoryColor,
    });
  }, [
    projects,
    activeProjectId,
    categories,
    archivedCategories,
    categoryGroups,
    activeCategoryId,
    stageMode,
    isProjectPlanWindow,
    syncActiveContext,
  ]);

  useEffect(() => {
    if (isAppLocked) {
      return;
    }
    resetKanbanForProject(activeProjectId);
    /* A closed server gets its data once its password was entered (this effect runs again) */
    if (activeProjectId && !isActiveProjectClosed) {
      void loadProjectContexts(activeProjectId);
      void loadProjectColumnsOnly(activeProjectId);
    }
  }, [
    activeProjectId,
    isAppLocked,
    isActiveProjectClosed,
    resetKanbanForProject,
    loadProjectContexts,
    loadProjectColumnsOnly,
  ]);

  /* Native Windows Explorer file drag and drop into active channel composer */
  useEffect(() => {
    if (isProjectPlanWindow || isAppLocked) {
      setIsOsFileHovering(false);
      return;
    }

    let unlistenDrop: (() => void) | null = null;

    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setIsOsFileHovering(true);
        } else if (payload.type === "leave") {
          setIsOsFileHovering(false);
        } else if (payload.type === "drop") {
          setIsOsFileHovering(false);
          const droppedPaths = payload.paths.filter((p) => p.trim().length > 0);
          if (droppedPaths.length === 0) {
            return;
          }

          void (async () => {
            try {
              await tauriClient.allowLocalAssetPaths(droppedPaths);
            } catch {
              /* Non fatal: the backend grants preview access to dropped files only, never folders */
            }

            const projState = useProjectStore.getState();
            if (projState.stageMode !== "category") {
              const targetCat =
                projState.activeCategoryId ?? projState.categories[0]?.id ?? null;
              if (targetCat) {
                selectCategory(targetCat);
              }
            }
            addStagedFilePaths(droppedPaths);
          })();
        }
      })
      .then((fn) => {
        unlistenDrop = fn;
      })
      .catch(() => {
        /* Safe fallback outside Tauri webview */
      });

    return () => {
      if (unlistenDrop) {
        unlistenDrop();
      }
    };
  }, [isProjectPlanWindow, isAppLocked, selectCategory, addStagedFilePaths]);

  /* Event driven cross window live synchronization (zero polling) */
  useEffect(() => {
    /* listen() resolves later than a quick cleanup can run: a listener that arrives after the
    cleanup is removed at once instead of staying registered for the rest of the session */
    let disposed = false;
    const keepOrDrop = (fn: () => void): (() => void) | null => {
      if (disposed) {
        fn();
        return null;
      }
      return fn;
    };
    let unlistenSync: (() => void) | null = null;
    let unlistenSecurity: (() => void) | null = null;
    let unlistenFocusPlan: (() => void) | null = null;
    let unlistenDeleteMute: (() => void) | null = null;

    void listen<WorkspaceSyncEvent>("workspace:sync", (ev) => {
      const payload = ev.payload;
      const projId = useProjectStore.getState().activeProjectId;
      const catId = useProjectStore.getState().activeCategoryId;
      const kanbanFilter = useKanbanStore.getState().categoryFilterId;

      if (payload.scope === "theme") {
        void useThemeStore.getState().initializeTheme();
        return;
      }

      if (payload.scope === "projects" || payload.scope === "categories") {
        void refreshWorkspaceSilently();
      }

      if (payload.scope === "kanban" && projId) {
        if (!payload.projectId || payload.projectId === projId) {
          void loadProjectTasks(projId, kanbanFilter);
        }
      }

      if (payload.scope === "entries" && projId && catId && !isProjectPlanWindow) {
        if (!payload.projectId || payload.projectId === projId) {
          void refreshActiveCategoryStream(projId, catId);
        }
      }

      if (payload.scope === "metadata" && projId) {
        void loadProjectContexts(projId);
        if (catId && (!payload.categoryId || payload.categoryId === catId)) {
          void loadChannelMetadata(projId, catId);
        }
      }
    }).then((fn) => {
      unlistenSync = keepOrDrop(fn);
    });

    void listen("workspace:security_changed", () => {
      void (async () => {
        const prevLocked = Boolean(
          useSecurityStore.getState().securitySettings?.isAppLocked,
        );
        const updated = await refreshSecuritySettings();
        if (prevLocked && updated && !updated.isAppLocked) {
          await initializeWorkspace(initialQueryProjectId);
          restoreFloatNoteWindows(isProjectPlanWindow);
        }
      })();
    }).then((fn) => {
      unlistenSecurity = keepOrDrop(fn);
    });

    void listen<boolean>(DELETE_MUTE_SYNC_EVENT, (ev) => {
      setSuppressForSession(Boolean(ev.payload), false);
    }).then((fn) => {
      unlistenDeleteMute = keepOrDrop(fn);
    });

    if (isProjectPlanWindow) {
      void listen<string | null>("workspace:focus_project_plan", (ev) => {
        if (ev.payload) {
          void selectProject(ev.payload);
        }
      }).then((fn) => {
        unlistenFocusPlan = keepOrDrop(fn);
      });
    }

    return () => {
      disposed = true;
      if (unlistenSync) unlistenSync();
      if (unlistenSecurity) unlistenSecurity();
      if (unlistenDeleteMute) unlistenDeleteMute();
      if (unlistenFocusPlan) unlistenFocusPlan();
    };
  }, [
    isProjectPlanWindow,
    initialQueryProjectId,
    initializeWorkspace,
    refreshWorkspaceSilently,
    refreshSecuritySettings,
    loadProjectTasks,
    refreshActiveCategoryStream,
    loadProjectContexts,
    loadChannelMetadata,
    selectProject,
    setSuppressForSession,
  ]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey) {
        if (
          e.key === "+" ||
          e.key === "=" ||
          e.code === "Equal" ||
          e.code === "NumpadAdd"
        ) {
          e.preventDefault();
          void stepUiZoom(1);
          return;
        }
        if (
          e.key === "-" ||
          e.key === "_" ||
          e.code === "Minus" ||
          e.code === "NumpadSubtract"
        ) {
          e.preventDefault();
          void stepUiZoom(-1);
          return;
        }
        if (e.key === "0" || e.code === "Digit0" || e.code === "Numpad0") {
          e.preventDefault();
          void resetUiZoom();
          return;
        }
      }
      if (isAppLocked) {
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k" && !isProjectPlanWindow) {
        e.preventDefault();
        openSearchModal("search");
      } else if (e.key === "Escape") {
        if (useDeleteConfirmStore.getState().pendingRequest) {
          cancelDeleteConfirm();
          return;
        }
        closeContextMenu();
        closeLightbox();
        closeSearchModal();
        closeAllProjectsModal();
        closeProjectModal();
        closeCategoryModal();
        closeMetadataModal();
        closeThemeStudio();
        closeBackupModal();
        closeSecurityModal();
        closeContentLockDialog();
        closeSettings();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    isAppLocked,
    isProjectPlanWindow,
    openSearchModal,
    cancelDeleteConfirm,
    closeContextMenu,
    closeLightbox,
    closeSearchModal,
    closeAllProjectsModal,
    closeProjectModal,
    closeCategoryModal,
    closeMetadataModal,
    closeThemeStudio,
    closeBackupModal,
    closeSecurityModal,
    closeContentLockDialog,
    closeSettings,
  ]);

  /* Suppress native WebView browser menu outside editable inputs */
  const handleShellContextMenu = (e: React.MouseEvent<HTMLElement>) => {
    const target = e.target as HTMLElement | null;
    if (target && target.closest("input, textarea")) {
      return;
    }
    e.preventDefault();
  };

  const activeCategoryName =
    categories.find((c) => c.id === activeCategoryId)?.name ??
    categories[0]?.name ??
    "Channel";

  const activeProjectName =
    projects.find((p) => p.id === activeProjectId)?.name ?? "";
  const activeCategoryLabel =
    categories.find((c) => c.id === activeCategoryId)?.name ??
    archivedCategories.find((c) => c.id === activeCategoryId)?.name ??
    "";

  const projectGate =
    activeProjectId && isActiveProjectClosed ? (
      <ContentLockGate
        kind="project"
        targetId={activeProjectId}
        name={activeProjectName}
        onUnlocked={() => {
          void selectProject(activeProjectId);
        }}
      />
    ) : null;

  if (isAppLocked) {
    return (
      <div className="app-shell" onContextMenu={handleShellContextMenu}>
        <WindowTopBar
          isProjectPlanWindow={isProjectPlanWindow}
          isAppLocked={true}
        />
        <AppLockScreen
          onUnlocked={() => {
            void initializeWorkspace(initialQueryProjectId);
          }}
        />
      </div>
    );
  }

  if (isProjectPlanWindow) {
    return (
      <div className="app-shell" onContextMenu={handleShellContextMenu}>
        <WindowTopBar isProjectPlanWindow={true} isAppLocked={false} />
        <div className="workspace-body">
          <main className="main-stage">
            {projectGate ?? <KanbanBoard isStandaloneWindow={true} />}
          </main>
        </div>
        <SecurityRuntime />
        <FluentContextMenu />
        <ConfirmDeleteModal />
        <PointerDragGhost />
      </div>
    );
  }

  return (
    <div className="app-shell" onContextMenu={handleShellContextMenu}>
      <WindowTopBar isProjectPlanWindow={false} isAppLocked={false} />

      <div className="workspace-body">
        <ProjectRail />
        <ProjectSidebar />

        <main className="main-stage">
          {projectGate ??
            (isActiveCategoryClosed && activeCategoryId ? (
              <ContentLockGate
                kind="category"
                targetId={activeCategoryId}
                name={activeCategoryLabel}
                onUnlocked={() => {
                  /* CategoryView mounts now and loads the channel stream */
                }}
              />
            ) : (
              <>
                {stageMode === "kanban" && <KanbanBoard isStandaloneWindow={false} />}
                {stageMode === "overview" && <ProjectOverview />}
                {stageMode === "category" && <CategoryView />}
              </>
            ))}
        </main>
      </div>

      {isOsFileHovering && (
        <div className="os-drop-overlay" aria-hidden="true">
          <div className="os-drop-card">
            <div className="os-drop-title">
              {t("shell.dropTitle", { channel: activeCategoryName })}
            </div>
            <div className="os-drop-desc">
              {t("shell.dropDesc")}
            </div>
          </div>
        </div>
      )}

      <AllProjectsModal />
      <ProjectModal />
      <CategoryModal />
      <MetadataManagerModal />
      <GlobalSearchModal />
      <ThemeStudioModal />
      <BackupManagerModal />
      <SecurityCenterModal />
      <ContentLockModal />
      <SettingsModal />
      <SecurityRuntime />
      <MediaLightboxModal />
      <FluentContextMenu />
      <ConfirmDeleteModal />
      <PointerDragGhost />
    </div>
  );
};
