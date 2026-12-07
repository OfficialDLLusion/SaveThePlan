// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React from "react";
import { useI18n } from "../../i18n";
import { toLocalAssetUrl } from "../../ipc/tauriClient";
import { useBackupStore } from "../../stores/useBackupStore";
import { useContextMenuStore } from "../../stores/useContextMenuStore";
import { useDeleteConfirmStore } from "../../stores/useDeleteConfirmStore";
import {
  type PointerDropTarget,
  startPointerDragSession,
  useDragStore,
} from "../../stores/useDragStore";
import { useProjectStore } from "../../stores/useProjectStore";
import {
  isProjectClosed,
  useSecurityStore,
} from "../../stores/useSecurityStore";
import { useSettingsStore } from "../../stores/useSettingsStore";
import { useThemeStore } from "../../stores/useThemeStore";
import {
  buildProjectBadgeGradient,
  pickReadableForeground,
} from "../../theme/applyThemeVariables";
import type { Project } from "../../types/workspace";
import {
  BackupDriveIcon,
  FolderSearchIcon,
  LockClosedIcon,
  PaletteIcon,
  PlusIcon,
  SettingsGearIcon,
  ShieldLockIcon,
} from "../icons/LocalIcons";

export const ProjectRail: React.FC = () => {
  const { t } = useI18n();
  const projects = useProjectStore((s) => s.projects);
  const activeProjectId = useProjectStore((s) => s.activeProjectId);
  const isAllProjectsModalOpen = useProjectStore((s) => s.isAllProjectsModalOpen);
  const selectProject = useProjectStore((s) => s.selectProject);
  const openAllProjectsModal = useProjectStore((s) => s.openAllProjectsModal);
  const openCreateProjectModal = useProjectStore((s) => s.openCreateProjectModal);
  const openEditProjectModal = useProjectStore((s) => s.openEditProjectModal);
  const reorderProjects = useProjectStore((s) => s.reorderProjects);
  const archiveProject = useProjectStore((s) => s.archiveProject);
  const deleteProject = useProjectStore((s) => s.deleteProject);

  const openThemeStudio = useThemeStore((s) => s.openThemeStudio);
  const openBackupModal = useBackupStore((s) => s.openBackupModal);
  const openSecurityModal = useSecurityStore((s) => s.openSecurityModal);
  const contentLocks = useSecurityStore((s) => s.contentLocks);
  const openContentLockDialog = useSecurityStore((s) => s.openContentLockDialog);
  const relockContent = useSecurityStore((s) => s.relockContent);
  const openSettings = useSettingsStore((s) => s.openSettings);
  const openContextMenu = useContextMenuStore((s) => s.openContextMenu);
  const requestDeleteConfirm = useDeleteConfirmStore((s) => s.requestDeleteConfirm);
  const hoverTarget = useDragStore((s) => s.hoverTarget);

  const isProtected = useSecurityStore(
    (s) => s.securitySettings?.isWindowProtectedLive ?? false,
  );

  const commitProjectDrop = (draggedId: string, target: PointerDropTarget) => {
    if (target.targetKind !== "project" || target.targetId === draggedId) {
      return;
    }
    const without = projects.map((p) => p.id).filter((id) => id !== draggedId);
    const idx = without.indexOf(target.targetId);
    if (idx < 0) {
      return;
    }
    const insertAt = target.edge === "before" ? idx : idx + 1;
    without.splice(insertAt, 0, draggedId);
    void reorderProjects(without);
  };

  const handleProjectContextMenu = (
    e: React.MouseEvent<HTMLElement>,
    project: Project,
  ) => {
    e.preventDefault();
    e.stopPropagation();
    const isActive = project.id === activeProjectId;

    openContextMenu(
      e.clientX,
      e.clientY,
      [
        {
          id: "open_project",
          label: t("sidebar.openProject"),
          checked: isActive,
          onSelect: () => {
            void selectProject(project.id);
          },
        },
        {
          id: "server_appearance",
          label: t("sidebar.serverAppearance"),
          separatorBefore: true,
          onSelect: () => {
            void (async () => {
              if (!isActive) {
                await selectProject(project.id);
              }
              openThemeStudio("project");
            })();
          },
        },
        {
          id: "edit_project",
          label: t("sidebar.editProject"),
          onSelect: () => openEditProjectModal(project),
        },
        {
          id: "archive_project",
          label: t("sidebar.archiveProject"),
          onSelect: () => {
            void archiveProject(project.id);
          },
        },
        {
          id: "project_password",
          label: t("contentLock.menuItem"),
          separatorBefore: true,
          onSelect: () =>
            openContentLockDialog({
              kind: "project",
              targetId: project.id,
              name: project.name,
            }),
        },
        ...(contentLocks.unlockedProjectIds.includes(project.id)
          ? [
              {
                id: "project_relock",
                label: t("contentLock.lockNow"),
                onSelect: () => {
                  void relockContent("project", project.id);
                },
              },
            ]
          : []),
        {
          id: "delete_project",
          label: t("sidebar.deleteProject"),
          danger: true,
          separatorBefore: true,
          onSelect: () => {
            requestDeleteConfirm({
              title: t("deleteConfirm.projectTitle"),
              targetName: project.name,
              description: t("deleteConfirm.projectDesc", {
                name: project.name,
              }),
              confirmLabel: t("deleteConfirm.projectConfirm"),
              severity: "critical",
              onConfirm: () => deleteProject(project.id),
            });
          },
        },
      ],
      project.name,
    );
  };

  const handleRailBackgroundContextMenu = (e: React.MouseEvent<HTMLElement>) => {
    e.preventDefault();
    openContextMenu(
      e.clientX,
      e.clientY,
      [
        {
          id: "all_projects_ctx",
          label: t("rail.allProjects"),
          onSelect: openAllProjectsModal,
        },
        {
          id: "create_project",
          label: t("rail.createProject"),
          onSelect: openCreateProjectModal,
        },
        {
          id: "appearance",
          label: t("rail.appearance"),
          separatorBefore: true,
          onSelect: () => openThemeStudio("global"),
        },
        {
          id: "backups",
          label: t("rail.backups"),
          onSelect: () => {
            void openBackupModal();
          },
        },
        {
          id: "security",
          label: t("rail.security"),
          onSelect: () => {
            void openSecurityModal();
          },
        },
        {
          id: "settings",
          label: t("rail.settings"),
          separatorBefore: true,
          onSelect: () => openSettings(),
        },
      ],
      t("rail.workspace"),
    );
  };

  return (
    <aside
      className="project-rail"
      aria-label={t("rail.allProjects")}
      onContextMenu={handleRailBackgroundContextMenu}
    >
      <div className="rail-projects-scroll">
        <button
          type="button"
          className={`rail-all-projects-btn ${isAllProjectsModalOpen ? "is-active" : ""}`}
          title={t("rail.allProjectsTooltip")}
          aria-label={t("rail.allProjects")}
          onClick={openAllProjectsModal}
        >
          <FolderSearchIcon size={18} />
        </button>

        <div className="rail-divider" />

        {projects.map((project) => {
          const isActive = project.id === activeProjectId;
          const hasPassword = contentLocks.lockedProjectIds.includes(project.id);
          const isClosed = isProjectClosed(contentLocks, project.id);
          const isDropBefore =
            hoverTarget?.targetKind === "project" &&
            hoverTarget.targetId === project.id &&
            hoverTarget.edge === "before";
          const isDropAfter =
            hoverTarget?.targetKind === "project" &&
            hoverTarget.targetId === project.id &&
            hoverTarget.edge === "after";

          return (
            <div
              key={project.id}
              data-drop-project-id={project.id}
              className={`rail-item-wrapper ${isDropBefore ? "is-drop-before" : ""} ${isDropAfter ? "is-drop-after" : ""}`}
            >
              {isActive && <span className="rail-active-pill" />}
              <button
                type="button"
                className={`rail-project-btn ${isActive ? "is-active" : ""}`}
                style={{
                  background: project.iconImagePath
                    ? "transparent"
                    : buildProjectBadgeGradient(project.iconBgHex),
                  color: pickReadableForeground(project.iconBgHex),
                }}
                title={t("rail.projectTooltip", { name: project.name })}
                onPointerDown={(e) => {
                  startPointerDragSession(
                    e,
                    {
                      kind: "project",
                      itemId: project.id,
                      label: project.name,
                    },
                    (target) => commitProjectDrop(project.id, target),
                  );
                }}
                onContextMenu={(e) => handleProjectContextMenu(e, project)}
                onClick={() => {
                  void selectProject(project.id);
                }}
              >
                {project.iconImagePath ? (
                  <img
                    src={toLocalAssetUrl(project.iconImagePath)}
                    alt={project.name}
                    className="rail-project-img"
                  />
                ) : (
                  <span>{project.initials}</span>
                )}
              </button>
              {hasPassword && (
                <span
                  className={`rail-lock-badge ${isClosed ? "" : "is-open"}`}
                  title={t("contentLock.badgeTooltip")}
                >
                  <LockClosedIcon size={9} />
                </span>
              )}
            </div>
          );
        })}

        <button
          type="button"
          className="rail-add-btn"
          title={t("rail.createProject")}
          aria-label={t("rail.createProject")}
          onClick={openCreateProjectModal}
        >
          <PlusIcon size={16} />
        </button>
      </div>

      <div className="rail-bottom-tools">
        <button
          type="button"
          className="rail-tool-btn"
          title={t("rail.appearance")}
          aria-label={t("rail.appearance")}
          onClick={() => openThemeStudio("project")}
        >
          <PaletteIcon size={16} />
        </button>

        <button
          type="button"
          className="rail-tool-btn"
          title={t("rail.backups")}
          aria-label={t("rail.backups")}
          onClick={() => {
            void openBackupModal();
          }}
        >
          <BackupDriveIcon size={16} />
        </button>

        <button
          type="button"
          className={`rail-tool-btn ${isProtected ? "is-protected" : ""}`}
          title={t("rail.security")}
          aria-label={t("rail.security")}
          onClick={() => {
            void openSecurityModal();
          }}
        >
          <ShieldLockIcon size={16} />
        </button>

        <button
          type="button"
          className="rail-tool-btn"
          title={t("rail.settings")}
          aria-label={t("rail.settings")}
          onClick={() => openSettings()}
        >
          <SettingsGearIcon size={16} />
        </button>
      </div>
    </aside>
  );
};
