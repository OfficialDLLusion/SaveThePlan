// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useRef, useState } from "react";
import { useI18n } from "../../i18n";
import {
  type ContextMenuEntry,
  useContextMenuStore,
} from "../../stores/useContextMenuStore";
import { useDeleteConfirmStore } from "../../stores/useDeleteConfirmStore";
import {
  type PointerDropTarget,
  startPointerDragSession,
  useDragStore,
} from "../../stores/useDragStore";
import { useProjectStore } from "../../stores/useProjectStore";
import {
  isCategoryClosed,
  useSecurityStore,
} from "../../stores/useSecurityStore";
import { useThemeStore } from "../../stores/useThemeStore";
import { hexToRgba } from "../../theme/applyThemeVariables";
import type {
  Category,
  CategoryGroup,
  CategoryPlacementInput,
} from "../../types/workspace";
import {
  ArchiveIcon,
  ChevronDownIcon,
  ChevronRightIcon,
  EditIcon,
  ExternalWindowIcon,
  FolderVaultIcon,
  KanbanIcon,
  LockClosedIcon,
  MoreHorizontalIcon,
  OverviewIcon,
  PaletteIcon,
  PlusIcon,
  RestoreIcon,
  StarHighlightIcon,
  TrashIcon,
} from "../icons/LocalIcons";
import { DismissibleError } from "../shell/DismissibleError";

const SIDEBAR_MIN_WIDTH = 190;
const SIDEBAR_MAX_WIDTH = 440;
const SIDEBAR_DEFAULT_WIDTH = 256;

export const ProjectSidebar: React.FC = () => {
  const { t } = useI18n();

  const projects = useProjectStore((s) => s.projects);
  const activeProjectId = useProjectStore((s) => s.activeProjectId);
  const categoryGroups = useProjectStore((s) => s.categoryGroups);
  const categories = useProjectStore((s) => s.categories);
  const archivedCategories = useProjectStore((s) => s.archivedCategories);
  const activeCategoryId = useProjectStore((s) => s.activeCategoryId);
  const stageMode = useProjectStore((s) => s.stageMode);

  const setStageMode = useProjectStore((s) => s.setStageMode);
  const selectCategory = useProjectStore((s) => s.selectCategory);
  const openProjectPlanWindow = useProjectStore((s) => s.openProjectPlanWindow);
  const openEditProjectModal = useProjectStore((s) => s.openEditProjectModal);
  const archiveProject = useProjectStore((s) => s.archiveProject);
  const deleteProject = useProjectStore((s) => s.deleteProject);

  const openCreateCategoryModal = useProjectStore((s) => s.openCreateCategoryModal);
  const openCreateCategoryGroupModal = useProjectStore(
    (s) => s.openCreateCategoryGroupModal,
  );
  const openEditCategoryModal = useProjectStore((s) => s.openEditCategoryModal);
  const openEditCategoryGroupModal = useProjectStore(
    (s) => s.openEditCategoryGroupModal,
  );
  const toggleCategoryGroupCollapsed = useProjectStore(
    (s) => s.toggleCategoryGroupCollapsed,
  );
  const toggleCategoryHighlighted = useProjectStore(
    (s) => s.toggleCategoryHighlighted,
  );
  const reorderCategoryGroups = useProjectStore((s) => s.reorderCategoryGroups);
  const archiveCategory = useProjectStore((s) => s.archiveCategory);
  const unarchiveCategory = useProjectStore((s) => s.unarchiveCategory);
  const deleteCategory = useProjectStore((s) => s.deleteCategory);
  const deleteCategoryGroup = useProjectStore((s) => s.deleteCategoryGroup);
  const moveAndReorderCategories = useProjectStore(
    (s) => s.moveAndReorderCategories,
  );
  const openVaultInExplorer = useProjectStore((s) => s.openVaultInExplorer);
  const errorMessage = useProjectStore((s) => s.errorMessage);
  const clearError = useProjectStore((s) => s.clearError);

  const themeSettings = useThemeStore((s) => s.settings);
  const openThemeStudio = useThemeStore((s) => s.openThemeStudio);
  const previewSidebarWidthPx = useThemeStore((s) => s.previewSidebarWidthPx);
  const patchThemeSettings = useThemeStore((s) => s.patchThemeSettings);

  const openContextMenu = useContextMenuStore((s) => s.openContextMenu);
  const requestDeleteConfirm = useDeleteConfirmStore((s) => s.requestDeleteConfirm);
  const hoverTarget = useDragStore((s) => s.hoverTarget);

  const contentLocks = useSecurityStore((s) => s.contentLocks);
  const openContentLockDialog = useSecurityStore((s) => s.openContentLockDialog);
  const relockContent = useSecurityStore((s) => s.relockContent);

  const [isArchivedExpanded, setIsArchivedExpanded] = useState(false);
  const [isResizing, setIsResizing] = useState(false);
  const resizeStartXRef = useRef(0);
  const resizeStartWidthRef = useRef(SIDEBAR_DEFAULT_WIDTH);
  const latestWidthRef = useRef(SIDEBAR_DEFAULT_WIDTH);

  const activeProject = projects.find((p) => p.id === activeProjectId) ?? null;

  const handleResizePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) {
      return;
    }
    e.preventDefault();
    e.stopPropagation();

    const startWidth = themeSettings.sidebarWidthPx;
    resizeStartXRef.current = e.clientX;
    resizeStartWidthRef.current = startWidth;
    latestWidthRef.current = startWidth;
    setIsResizing(true);

    const targetEl = e.currentTarget;
    targetEl.setPointerCapture(e.pointerId);

    const onPointerMove = (moveEvent: PointerEvent) => {
      const delta = moveEvent.clientX - resizeStartXRef.current;
      const next = Math.round(
        Math.min(
          SIDEBAR_MAX_WIDTH,
          Math.max(SIDEBAR_MIN_WIDTH, resizeStartWidthRef.current + delta),
        ),
      );
      latestWidthRef.current = next;
      previewSidebarWidthPx(next);
    };

    const cleanup = () => {
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("pointercancel", onPointerUp);
      setIsResizing(false);
      if (targetEl.hasPointerCapture(e.pointerId)) {
        targetEl.releasePointerCapture(e.pointerId);
      }
    };

    const onPointerUp = () => {
      cleanup();
      const finalWidth = latestWidthRef.current;
      if (finalWidth !== startWidth) {
        void patchThemeSettings({ sidebarWidthPx: finalWidth });
      }
    };

    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerUp);
  };

  const handleResizeDoubleClick = () => {
    previewSidebarWidthPx(SIDEBAR_DEFAULT_WIDTH);
    void patchThemeSettings({ sidebarWidthPx: SIDEBAR_DEFAULT_WIDTH });
  };

  const resizeHandle = (
    <div
      className={`sidebar-resize-handle ${isResizing ? "is-resizing" : ""}`}
      role="separator"
      aria-orientation="vertical"
      aria-label={t("sidebar.resizeTooltip")}
      title={t("sidebar.resizeTooltip")}
      onPointerDown={handleResizePointerDown}
      onDoubleClick={handleResizeDoubleClick}
    />
  );

  /* Refusals of project, channel, and vault actions, for example a delete blocked by an open file */
  const errorBanner = errorMessage ? (
    <DismissibleError
      message={errorMessage}
      onDismiss={clearError}
      style={{ margin: "6px 8px 0" }}
    />
  ) : null;

  if (!activeProject) {
    return (
      <aside className="project-sidebar">
        <div className="sidebar-project-header">
          <div>
            <div className="sidebar-project-name">{t("sidebar.noActiveProject")}</div>
            <div className="sidebar-project-subtitle">{t("sidebar.localWorkspace")}</div>
          </div>
        </div>
        {errorBanner}
        <div className="empty-state-box">
          <p className="empty-state-desc">{t("sidebar.emptyHint")}</p>
        </div>
        <div className="sidebar-vault-footer">
          <button
            type="button"
            className="vault-footer-btn"
            onClick={() => {
              void openVaultInExplorer();
            }}
          >
            <span style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
              <FolderVaultIcon size={14} />
              <span>{t("sidebar.localVault")}</span>
            </span>
            <span style={{ fontSize: "10.5px", color: "var(--text-muted)" }}>
              {t("common.open")}
            </span>
          </button>
        </div>
        {resizeHandle}
      </aside>
    );
  }

  const ungroupedChannels = categories.filter((c) => c.groupId === null);

  const buildPlacementsFromBuckets = (
    draggedId: string,
    destinationGroupId: string | null,
    anchorChannelId: string | null,
    anchorEdge: "before" | "after" | "inside",
  ): CategoryPlacementInput[] => {
    const moving = categories.find((c) => c.id === draggedId);
    if (!moving) {
      return [];
    }

    const bucketKeys: Array<string | null> = [
      null,
      ...categoryGroups.map((g) => g.id),
    ];

    const placements: CategoryPlacementInput[] = [];

    for (const bucketGrpId of bucketKeys) {
      const existingInBucket = categories.filter(
        (c) => c.groupId === bucketGrpId && c.id !== draggedId,
      );

      if (bucketGrpId === destinationGroupId) {
        const nextBucket = [...existingInBucket];
        if (anchorChannelId && anchorEdge !== "inside") {
          const anchorIdx = nextBucket.findIndex((c) => c.id === anchorChannelId);
          if (anchorIdx >= 0) {
            const insertIdx = anchorEdge === "before" ? anchorIdx : anchorIdx + 1;
            nextBucket.splice(insertIdx, 0, { ...moving, groupId: destinationGroupId });
          } else {
            nextBucket.push({ ...moving, groupId: destinationGroupId });
          }
        } else {
          nextBucket.push({ ...moving, groupId: destinationGroupId });
        }

        nextBucket.forEach((cat, idx) => {
          placements.push({
            id: cat.id,
            groupId: destinationGroupId,
            sortOrder: idx,
          });
        });
      } else {
        existingInBucket.forEach((cat, idx) => {
          placements.push({
            id: cat.id,
            groupId: bucketGrpId,
            sortOrder: idx,
          });
        });
      }
    }

    return placements;
  };

  const moveChannelDirect = (
    channelId: string,
    destinationGroupId: string | null,
    anchorChannelId: string | null = null,
    anchorEdge: "before" | "after" | "inside" = "inside",
  ) => {
    if (!activeProjectId) {
      return;
    }
    const placements = buildPlacementsFromBuckets(
      channelId,
      destinationGroupId,
      anchorChannelId,
      anchorEdge,
    );
    if (placements.length === 0) {
      return;
    }
    void moveAndReorderCategories(activeProjectId, placements);

    if (destinationGroupId) {
      const targetGroup = categoryGroups.find((g) => g.id === destinationGroupId);
      if (targetGroup && targetGroup.isCollapsed) {
        void toggleCategoryGroupCollapsed(targetGroup);
      }
    }
  };

  const commitChannelDrop = (draggedId: string, target: PointerDropTarget) => {
    if (target.targetKind === "channel") {
      moveChannelDirect(
        draggedId,
        target.secondaryId,
        target.targetId,
        target.edge,
      );
    } else if (target.targetKind === "group_zone") {
      moveChannelDirect(draggedId, target.targetId, null, "inside");
    } else if (target.targetKind === "root_zone") {
      moveChannelDirect(draggedId, null, null, "inside");
    }
  };

  const commitGroupDrop = (draggedGroupId: string, target: PointerDropTarget) => {
    if (
      !activeProjectId ||
      target.targetKind !== "group_header" ||
      target.targetId === draggedGroupId
    ) {
      return;
    }
    const without = categoryGroups
      .map((g) => g.id)
      .filter((id) => id !== draggedGroupId);
    const idx = without.indexOf(target.targetId);
    if (idx < 0) {
      return;
    }
    const insertIdx = target.edge === "before" ? idx : idx + 1;
    without.splice(insertIdx, 0, draggedGroupId);
    void reorderCategoryGroups(activeProjectId, without);
  };

  const confirmDeleteChannel = (cat: Category) => {
    requestDeleteConfirm({
      title: t("deleteConfirm.channelTitle"),
      targetName: `# ${cat.name}`,
      description: t("deleteConfirm.channelDesc", { name: cat.name }),
      confirmLabel: t("deleteConfirm.channelConfirm"),
      severity: "critical",
      onConfirm: () => deleteCategory(cat.id),
    });
  };

  const confirmDeleteGroup = (grp: CategoryGroup) => {
    requestDeleteConfirm({
      title: t("deleteConfirm.groupTitle"),
      targetName: grp.name,
      description: t("deleteConfirm.groupDesc", { name: grp.name }),
      confirmLabel: t("deleteConfirm.groupConfirm"),
      severity: "critical",
      onConfirm: () => deleteCategoryGroup(grp.id),
    });
  };

  /* Streamlined server header menu containing only the 4 essential server actions */
  const openProjectHeaderMenu = (x: number, y: number) => {
    openContextMenu(
      x,
      y,
      [
        {
          id: "server_theme",
          label: t("sidebar.serverAppearance"),
          onSelect: () => openThemeStudio("project"),
        },
        {
          id: "edit_proj",
          label: t("sidebar.editProject"),
          onSelect: () => openEditProjectModal(activeProject),
        },
        {
          id: "arch_proj",
          label: t("sidebar.archiveProject"),
          onSelect: () => {
            void archiveProject(activeProject.id);
          },
        },
        {
          id: "proj_password",
          label: t("contentLock.menuItem"),
          onSelect: () =>
            openContentLockDialog({
              kind: "project",
              targetId: activeProject.id,
              name: activeProject.name,
            }),
        },
        ...(contentLocks.unlockedProjectIds.includes(activeProject.id)
          ? [
              {
                id: "proj_relock",
                label: t("contentLock.lockNow"),
                onSelect: () => {
                  void relockContent("project", activeProject.id);
                },
              },
            ]
          : []),
        {
          id: "del_proj",
          label: t("sidebar.deleteProject"),
          danger: true,
          separatorBefore: true,
          onSelect: () => {
            requestDeleteConfirm({
              title: t("deleteConfirm.projectTitle"),
              targetName: activeProject.name,
              description: t("deleteConfirm.projectDesc", {
                name: activeProject.name,
              }),
              confirmLabel: t("deleteConfirm.projectConfirm"),
              severity: "critical",
              onConfirm: () => deleteProject(activeProject.id),
            });
          },
        },
      ],
      activeProject.name,
    );
  };

  const handleChannelContextMenu = (
    e: React.MouseEvent<HTMLElement>,
    cat: Category,
  ) => {
    e.preventDefault();
    e.stopPropagation();

    const moveEntries: ContextMenuEntry[] =
      categoryGroups.length > 0
        ? [
            {
              id: "move_root",
              label: t("categoryModal.ungrouped"),
              separatorBefore: true,
              checked: cat.groupId === null,
              onSelect: () => {
                if (cat.groupId !== null) {
                  moveChannelDirect(cat.id, null);
                }
              },
            },
            ...categoryGroups.map((grp) => ({
              id: `move_grp_${grp.id}`,
              label: grp.name,
              checked: cat.groupId === grp.id,
              onSelect: () => {
                if (cat.groupId !== grp.id) {
                  moveChannelDirect(cat.id, grp.id);
                }
              },
            })),
          ]
        : [];

    openContextMenu(
      e.clientX,
      e.clientY,
      [
        {
          id: "highlight_chan",
          label: cat.isHighlighted
            ? t("sidebar.removeHighlight")
            : t("sidebar.highlightChannel"),
          checked: cat.isHighlighted,
          onSelect: () => {
            void toggleCategoryHighlighted(cat);
          },
        },
        {
          id: "rename_chan",
          label: t("sidebar.renameChannel"),
          onSelect: () => openEditCategoryModal(cat),
        },
        {
          id: "archive_chan",
          label: t("sidebar.archiveChannel"),
          onSelect: () => {
            void archiveCategory(cat);
          },
        },
        {
          id: "chan_password",
          label: t("contentLock.menuItem"),
          separatorBefore: true,
          onSelect: () =>
            openContentLockDialog({
              kind: "category",
              targetId: cat.id,
              name: cat.name,
            }),
        },
        ...(contentLocks.unlockedCategoryIds.includes(cat.id)
          ? [
              {
                id: "chan_relock",
                label: t("contentLock.lockNow"),
                onSelect: () => {
                  void relockContent("category", cat.id);
                },
              },
            ]
          : []),
        ...moveEntries,
        {
          id: "delete_chan",
          label: t("sidebar.deleteChannel"),
          danger: true,
          separatorBefore: true,
          onSelect: () => confirmDeleteChannel(cat),
        },
      ],
      `# ${cat.name}`,
    );
  };

  const handleGroupContextMenu = (
    e: React.MouseEvent<HTMLElement>,
    grp: CategoryGroup,
  ) => {
    e.preventDefault();
    e.stopPropagation();
    openContextMenu(
      e.clientX,
      e.clientY,
      [
        {
          id: "toggle_collapse",
          label: grp.isCollapsed
            ? t("sidebar.expandGroup")
            : t("sidebar.collapseGroup"),
          onSelect: () => {
            void toggleCategoryGroupCollapsed(grp);
          },
        },
        {
          id: "add_chan_in_grp",
          label: t("sidebar.addChannelInGroup"),
          onSelect: () => openCreateCategoryModal(grp.id),
        },
        {
          id: "rename_grp",
          label: t("sidebar.renameGroup"),
          onSelect: () => openEditCategoryGroupModal(grp),
        },
        {
          id: "delete_grp",
          label: t("sidebar.deleteGroup"),
          danger: true,
          separatorBefore: true,
          onSelect: () => confirmDeleteGroup(grp),
        },
      ],
      grp.name,
    );
  };

  const handleSidebarEmptyContextMenu = (e: React.MouseEvent<HTMLElement>) => {
    e.preventDefault();
    openContextMenu(
      e.clientX,
      e.clientY,
      [
        {
          id: "new_chan_bg",
          label: t("sidebar.newChannel"),
          onSelect: () => openCreateCategoryModal(null),
        },
        {
          id: "new_grp_bg",
          label: t("sidebar.newGroup"),
          onSelect: openCreateCategoryGroupModal,
        },
      ],
      t("sidebar.channels"),
    );
  };

  const renderChannelRow = (cat: Category) => {
    const isSelected = stageMode === "category" && activeCategoryId === cat.id;
    const isDropBefore =
      hoverTarget?.targetKind === "channel" &&
      hoverTarget.targetId === cat.id &&
      hoverTarget.edge === "before";
    const isDropAfter =
      hoverTarget?.targetKind === "channel" &&
      hoverTarget.targetId === cat.id &&
      hoverTarget.edge === "after";

    const parentGroupColor = cat.groupId
      ? categoryGroups.find((g) => g.id === cat.groupId)?.colorHex ?? null
      : null;
    const effectiveChannelColor = cat.colorHex ?? parentGroupColor;

    const channelTintStyle: React.CSSProperties | undefined = effectiveChannelColor
      ? ({
          "--channel-tint": effectiveChannelColor,
          "--channel-tint-soft": hexToRgba(effectiveChannelColor, 0.14),
          "--channel-tint-border": hexToRgba(effectiveChannelColor, 0.44),
        } as React.CSSProperties)
      : undefined;

    return (
      <div
        key={cat.id}
        data-drop-channel-id={cat.id}
        data-drop-channel-group-id={cat.groupId ?? ""}
        className={`sidebar-category-row ${isSelected ? "is-active" : ""} ${cat.isHighlighted ? "is-highlighted" : ""} ${isDropBefore ? "is-drop-before" : ""} ${isDropAfter ? "is-drop-after" : ""}`}
        style={channelTintStyle}
        onPointerDown={(e) => {
          startPointerDragSession(
            e,
            {
              kind: "channel",
              itemId: cat.id,
              label: `# ${cat.name}`,
            },
            (target) => commitChannelDrop(cat.id, target),
          );
        }}
        onContextMenu={(e) => handleChannelContextMenu(e, cat)}
        onClick={() => selectCategory(cat.id)}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            minWidth: 0,
            overflow: "hidden",
          }}
        >
          <span
            className="sidebar-category-symbol"
            style={
              effectiveChannelColor
                ? { color: effectiveChannelColor }
                : undefined
            }
          >
            #
          </span>
          <span
            style={{
              whiteSpace: "nowrap",
              overflow: "hidden",
              textOverflow: "ellipsis",
            }}
          >
            {cat.name}
          </span>
          {contentLocks.lockedCategoryIds.includes(cat.id) && (
            <span
              className={`sidebar-channel-lock ${isCategoryClosed(contentLocks, cat.id) ? "is-closed" : ""}`}
              title={t("contentLock.badgeTooltip")}
            >
              <LockClosedIcon size={11} />
            </span>
          )}
        </div>

        <span className="sidebar-channel-trailing">
          {cat.isHighlighted && (
            <span
              className="sidebar-highlight-star"
              title={t("sidebar.highlightedTooltip")}
              style={{
                color: effectiveChannelColor ?? "var(--accent)",
              }}
            >
              <StarHighlightIcon size={11} filled={true} />
            </span>
          )}

          {themeSettings.showChannelEntryCounts && cat.entryCount > 0 && (
            <span className="sidebar-channel-count">{cat.entryCount}</span>
          )}

          <span
            className="sidebar-row-hover-tools"
            data-no-drag="true"
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              className="icon-action-btn"
              style={{ width: "22px", height: "22px" }}
              title={t("sidebar.renameChannel")}
              aria-label={t("sidebar.renameChannel")}
              onClick={() => openEditCategoryModal(cat)}
            >
              <EditIcon size={12.5} />
            </button>
            <button
              type="button"
              className="icon-action-btn is-danger"
              style={{ width: "22px", height: "22px" }}
              title={t("sidebar.deleteChannel")}
              aria-label={t("sidebar.deleteChannel")}
              onClick={() => confirmDeleteChannel(cat)}
            >
              <TrashIcon size={12.5} />
            </button>
          </span>
        </span>
      </div>
    );
  };

  const isRootZoneHovered = hoverTarget?.targetKind === "root_zone";
  const hasActiveServerTheme =
    themeSettings.serverThemesEnabled &&
    Boolean(
      activeProject.themePresetId ||
        activeProject.themeAccentHex ||
        activeProject.themeCornerStyle ||
        activeProject.themeGradientMode,
    );

  return (
    <aside
      className="project-sidebar"
      aria-label={activeProject.name}
      onContextMenu={handleSidebarEmptyContextMenu}
    >
      <div
        className="sidebar-project-header"
        onContextMenu={(e) => {
          e.preventDefault();
          e.stopPropagation();
          openProjectHeaderMenu(e.clientX, e.clientY);
        }}
      >
        <div style={{ minWidth: 0 }}>
          <div className="sidebar-project-name">{activeProject.name}</div>
          <div className="sidebar-project-subtitle">
            {hasActiveServerTheme
              ? t("sidebar.customServerTheme")
              : t("sidebar.globalTheme")}
          </div>
        </div>

        <div style={{ display: "inline-flex", alignItems: "center", gap: "3px" }}>
          <button
            type="button"
            className="icon-action-btn"
            title={t("sidebar.serverAppearance")}
            aria-label={t("sidebar.serverAppearance")}
            onClick={() => openThemeStudio("project")}
          >
            <PaletteIcon size={15} />
          </button>

          <button
            type="button"
            className="icon-action-btn"
            aria-label={activeProject.name}
            onClick={(e) => {
              e.stopPropagation();
              const rect = e.currentTarget.getBoundingClientRect();
              openProjectHeaderMenu(rect.left, rect.bottom + 4);
            }}
          >
            <MoreHorizontalIcon size={15} />
          </button>
        </div>
      </div>

      {errorBanner}

      <div className="sidebar-nav-cards">
        <div style={{ display: "flex", alignItems: "center", gap: "4px" }}>
          <button
            type="button"
            style={{ flex: 1 }}
            className={`sidebar-nav-card ${stageMode === "kanban" ? "is-active" : ""}`}
            onClick={() => setStageMode("kanban")}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              openContextMenu(
                e.clientX,
                e.clientY,
                [
                  {
                    id: "open_plan_inline",
                    label: t("sidebar.openPlanHere"),
                    checked: stageMode === "kanban",
                    onSelect: () => setStageMode("kanban"),
                  },
                  {
                    id: "open_plan_second_win",
                    label: t("sidebar.openPlanWindow"),
                    onSelect: () => {
                      void openProjectPlanWindow(activeProject.id);
                    },
                  },
                ],
                t("sidebar.projectPlan"),
              );
            }}
          >
            <KanbanIcon size={15} />
            <span>{t("sidebar.projectPlan")}</span>
          </button>
          <button
            type="button"
            className="icon-action-btn sidebar-nav-ext-btn"
            title={t("sidebar.openPlanWindow")}
            aria-label={t("sidebar.openPlanWindow")}
            onClick={() => {
              void openProjectPlanWindow(activeProject.id);
            }}
          >
            <ExternalWindowIcon size={14} />
          </button>
        </div>

        <button
          type="button"
          className={`sidebar-nav-card ${stageMode === "overview" ? "is-active" : ""}`}
          onClick={() => setStageMode("overview")}
        >
          <OverviewIcon size={15} />
          <span>{t("sidebar.overview")}</span>
        </button>
      </div>

      <div className="sidebar-section-header" data-drop-root-zone="true">
        <span>{t("sidebar.channels")}</span>
        <div style={{ display: "flex", alignItems: "center", gap: "2px" }}>
          <button
            type="button"
            className="icon-action-btn"
            style={{ width: "24px", height: "24px" }}
            title={t("sidebar.newGroup")}
            aria-label={t("sidebar.newGroup")}
            onClick={openCreateCategoryGroupModal}
          >
            <FolderVaultIcon size={14} />
          </button>
          <button
            type="button"
            className="icon-action-btn"
            style={{ width: "24px", height: "24px" }}
            title={t("sidebar.newChannel")}
            aria-label={t("sidebar.newChannel")}
            onClick={() => openCreateCategoryModal(null)}
          >
            <PlusIcon size={15} />
          </button>
        </div>
      </div>

      <div className="sidebar-categories-list">
        {categories.length === 0 &&
        categoryGroups.length === 0 &&
        archivedCategories.length === 0 ? (
          <div style={{ padding: "8px 6px", fontSize: "12px", color: "var(--text-muted)" }}>
            {t("sidebar.noChannelsYet")}
          </div>
        ) : (
          <>
            <div
              data-drop-root-zone="true"
              className={`sidebar-root-dropzone ${isRootZoneHovered ? "is-drop-target" : ""}`}
            >
              {ungroupedChannels.map(renderChannelRow)}
            </div>

            {categoryGroups.map((grp) => {
              const groupChannels = categories.filter((c) => c.groupId === grp.id);
              const isGroupZoneHovered =
                hoverTarget?.targetKind === "group_zone" &&
                hoverTarget.targetId === grp.id;
              const isGroupDropBefore =
                hoverTarget?.targetKind === "group_header" &&
                hoverTarget.targetId === grp.id &&
                hoverTarget.edge === "before";
              const isGroupDropAfter =
                hoverTarget?.targetKind === "group_header" &&
                hoverTarget.targetId === grp.id &&
                hoverTarget.edge === "after";

              return (
                <div
                  key={grp.id}
                  data-drop-group-zone-id={grp.id}
                  className={`sidebar-group-block ${isGroupZoneHovered ? "is-drop-target" : ""}`}
                >
                  <div
                    data-drop-group-header-id={grp.id}
                    className={`sidebar-group-header ${isGroupDropBefore ? "is-drop-before" : ""} ${isGroupDropAfter ? "is-drop-after" : ""}`}
                    onPointerDown={(e) => {
                      startPointerDragSession(
                        e,
                        {
                          kind: "group",
                          itemId: grp.id,
                          label: grp.name,
                        },
                        (target) => commitGroupDrop(grp.id, target),
                      );
                    }}
                    onContextMenu={(e) => handleGroupContextMenu(e, grp)}
                    onClick={() => {
                      void toggleCategoryGroupCollapsed(grp);
                    }}
                  >
                    <span
                      style={{
                        display: "inline-flex",
                        alignItems: "center",
                        gap: "5px",
                        minWidth: 0,
                        overflow: "hidden",
                        color: grp.colorHex ?? undefined,
                      }}
                    >
                      {grp.isCollapsed ? (
                        <ChevronRightIcon size={11} />
                      ) : (
                        <ChevronDownIcon size={11} />
                      )}
                      {grp.colorHex && (
                        <span
                          style={{
                            width: "6px",
                            height: "6px",
                            borderRadius: "50%",
                            backgroundColor: grp.colorHex,
                            flexShrink: 0,
                          }}
                        />
                      )}
                      <span
                        style={{
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                        }}
                      >
                        {grp.name}
                      </span>
                    </span>

                    <span
                      className="sidebar-row-hover-tools"
                      data-no-drag="true"
                      onClick={(e) => e.stopPropagation()}
                    >
                      <button
                        type="button"
                        className="icon-action-btn"
                        style={{ width: "20px", height: "20px" }}
                        title={t("sidebar.addChannelInGroup")}
                        onClick={() => openCreateCategoryModal(grp.id)}
                      >
                        <PlusIcon size={12} />
                      </button>
                      <button
                        type="button"
                        className="icon-action-btn"
                        style={{ width: "20px", height: "20px" }}
                        title={t("sidebar.renameGroup")}
                        onClick={() => openEditCategoryGroupModal(grp)}
                      >
                        <EditIcon size={11.5} />
                      </button>
                      <button
                        type="button"
                        className="icon-action-btn is-danger"
                        style={{ width: "20px", height: "20px" }}
                        title={t("sidebar.deleteGroup")}
                        onClick={() => confirmDeleteGroup(grp)}
                      >
                        <TrashIcon size={11.5} />
                      </button>
                    </span>
                  </div>

                  {!grp.isCollapsed && groupChannels.map(renderChannelRow)}
                </div>
              );
            })}

            {archivedCategories.length > 0 && (
              <div className="sidebar-archived-section">
                <button
                  type="button"
                  className="sidebar-archived-toggle"
                  onClick={() => setIsArchivedExpanded((prev) => !prev)}
                >
                  <span style={{ display: "inline-flex", alignItems: "center", gap: "5px" }}>
                    {isArchivedExpanded ? (
                      <ChevronDownIcon size={11} />
                    ) : (
                      <ChevronRightIcon size={11} />
                    )}
                    <ArchiveIcon size={12} />
                    <span>
                      {t("sidebar.archivedChannels", {
                        count: archivedCategories.length,
                      })}
                    </span>
                  </span>
                </button>

                {isArchivedExpanded && (
                  <div className="sidebar-archived-list">
                    {archivedCategories.map((cat) => {
                      const isSelected =
                        stageMode === "category" && activeCategoryId === cat.id;
                      return (
                        <div
                          key={cat.id}
                          className={`sidebar-category-row is-archived ${isSelected ? "is-active" : ""}`}
                          onClick={() => selectCategory(cat.id)}
                          onContextMenu={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            openContextMenu(
                              e.clientX,
                              e.clientY,
                              [
                                {
                                  id: "restore_chan",
                                  label: t("sidebar.restoreChannel"),
                                  onSelect: () => {
                                    void unarchiveCategory(cat);
                                  },
                                },
                                {
                                  id: "delete_arch_chan",
                                  label: t("sidebar.deleteChannel"),
                                  danger: true,
                                  separatorBefore: true,
                                  onSelect: () => confirmDeleteChannel(cat),
                                },
                              ],
                              `# ${cat.name}`,
                            );
                          }}
                        >
                          <div
                            style={{
                              display: "flex",
                              alignItems: "center",
                              minWidth: 0,
                              overflow: "hidden",
                            }}
                          >
                            <span className="sidebar-category-symbol">#</span>
                            <span
                              style={{
                                whiteSpace: "nowrap",
                                overflow: "hidden",
                                textOverflow: "ellipsis",
                              }}
                            >
                              {cat.name}
                            </span>
                          </div>

                          <span
                            className="sidebar-channel-trailing"
                            onClick={(e) => e.stopPropagation()}
                          >
                            {themeSettings.showChannelEntryCounts && cat.entryCount > 0 && (
                              <span className="sidebar-channel-count">{cat.entryCount}</span>
                            )}
                            <span className="sidebar-row-hover-tools">
                              <button
                                type="button"
                                className="icon-action-btn"
                                style={{ width: "22px", height: "22px" }}
                                title={t("sidebar.restoreChannel")}
                                aria-label={t("sidebar.restoreChannel")}
                                onClick={() => {
                                  void unarchiveCategory(cat);
                                }}
                              >
                                <RestoreIcon size={12.5} />
                              </button>
                              <button
                                type="button"
                                className="icon-action-btn is-danger"
                                style={{ width: "22px", height: "22px" }}
                                title={t("sidebar.deleteChannel")}
                                aria-label={t("sidebar.deleteChannel")}
                                onClick={() => confirmDeleteChannel(cat)}
                              >
                                <TrashIcon size={12.5} />
                              </button>
                            </span>
                          </span>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            )}
          </>
        )}
      </div>

      <div className="sidebar-vault-footer">
        <button
          type="button"
          className="vault-footer-btn"
          title={t("sidebar.openVaultTooltip")}
          onClick={() => {
            void openVaultInExplorer();
          }}
        >
          <span style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
            <FolderVaultIcon size={14} />
            <span>{t("sidebar.localVault")}</span>
          </span>
          <span style={{ fontSize: "10.5px", color: "var(--text-muted)" }}>
            {t("common.open")}
          </span>
        </button>
      </div>

      {resizeHandle}
    </aside>
  );
};
