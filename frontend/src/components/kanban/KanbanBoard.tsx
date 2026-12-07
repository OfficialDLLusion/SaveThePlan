// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useState } from "react";
import { useI18n } from "../../i18n";
import { extractErrorMessage } from "../../ipc/tauriClient";
import { useContextMenuStore } from "../../stores/useContextMenuStore";
import { useDeleteConfirmStore } from "../../stores/useDeleteConfirmStore";
import type { PointerDropTarget } from "../../stores/useDragStore";
import { useKanbanStore } from "../../stores/useKanbanStore";
import { useProjectStore } from "../../stores/useProjectStore";
import { useStreamStore } from "../../stores/useStreamStore";
import type {
  KanbanPriority,
  KanbanTask,
  UpdateKanbanTaskInput,
} from "../../types/kanban";
import { CloseIcon, ExternalWindowIcon, PlusIcon } from "../icons/LocalIcons";
import { KanbanColumn } from "./KanbanColumn";

interface KanbanBoardProps {
  isStandaloneWindow?: boolean;
}

export const KanbanBoard: React.FC<KanbanBoardProps> = ({
  isStandaloneWindow = false,
}) => {
  const { t } = useI18n();

  const projects = useProjectStore((s) => s.projects);
  const activeProjectId = useProjectStore((s) => s.activeProjectId);
  const categories = useProjectStore((s) => s.categories);
  const selectCategory = useProjectStore((s) => s.selectCategory);
  const openProjectPlanWindow = useProjectStore((s) => s.openProjectPlanWindow);

  const contexts = useStreamStore((s) => s.projectContexts);

  const columns = useKanbanStore((s) => s.columns);
  const tasks = useKanbanStore((s) => s.tasks);
  const categoryFilterId = useKanbanStore((s) => s.categoryFilterId);
  const kanbanError = useKanbanStore((s) => s.kanbanError);
  const loadProjectTasks = useKanbanStore((s) => s.loadProjectTasks);
  const setCategoryFilter = useKanbanStore((s) => s.setCategoryFilter);
  const createColumn = useKanbanStore((s) => s.createColumn);
  const updateColumn = useKanbanStore((s) => s.updateColumn);
  const reorderColumns = useKanbanStore((s) => s.reorderColumns);
  const deleteColumn = useKanbanStore((s) => s.deleteColumn);
  const createTask = useKanbanStore((s) => s.createTask);
  const updateTask = useKanbanStore((s) => s.updateTask);
  const moveTask = useKanbanStore((s) => s.moveTask);
  const deleteTask = useKanbanStore((s) => s.deleteTask);
  const clearKanbanError = useKanbanStore((s) => s.clearKanbanError);

  const openContextMenu = useContextMenuStore((s) => s.openContextMenu);
  const requestDeleteConfirm = useDeleteConfirmStore((s) => s.requestDeleteConfirm);

  const [addingColumn, setAddingColumn] = useState(false);
  const [newColumnName, setNewColumnName] = useState("");
  const [newColumnDone, setNewColumnDone] = useState(false);
  const [quickAddColumnId, setQuickAddColumnId] = useState<string | null>(null);

  const activeProject = projects.find((p) => p.id === activeProjectId) ?? null;

  /* Refusals on the board go directly to the inline error banner */
  const reportKanbanError = (err: unknown) => {
    useKanbanStore.setState({ kanbanError: extractErrorMessage(err) });
  };

  useEffect(() => {
    setQuickAddColumnId(null);
    setAddingColumn(false);
    if (activeProjectId) {
      void loadProjectTasks(activeProjectId, null);
    }
  }, [activeProjectId, loadProjectTasks]);

  if (!activeProject || !activeProjectId) {
    return (
      <div className="empty-state-box">
        <h2 className="empty-state-title">{t("kanban.noActiveProject")}</h2>
        <p className="empty-state-desc">{t("kanban.noActiveProjectDesc")}</p>
      </div>
    );
  }

  const handleAddColumnSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newColumnName.trim();
    if (!trimmed) {
      return;
    }
    try {
      await createColumn({
        projectId: activeProjectId,
        name: trimmed,
        colorHex: newColumnDone ? "#4EA373" : "#D8B252",
        isDoneColumn: newColumnDone,
      });
      setNewColumnName("");
      setNewColumnDone(false);
      setAddingColumn(false);
    } catch (err) {
      reportKanbanError(err);
    }
  };

  const handleShiftColumn = (columnId: string, delta: -1 | 1) => {
    const idx = columns.findIndex((c) => c.id === columnId);
    const targetIdx = idx + delta;
    if (idx < 0 || targetIdx < 0 || targetIdx >= columns.length) {
      return;
    }
    const nextOrder = columns.map((c) => c.id);
    const [moved] = nextOrder.splice(idx, 1);
    nextOrder.splice(targetIdx, 0, moved);
    void reorderColumns(activeProjectId, nextOrder);
  };

  const commitColumnPointerDrop = (
    draggedColumnId: string,
    target: PointerDropTarget,
  ) => {
    if (
      target.targetKind !== "kanban_column" ||
      target.targetId === draggedColumnId
    ) {
      return;
    }
    const without = columns
      .map((c) => c.id)
      .filter((id) => id !== draggedColumnId);
    const idx = without.indexOf(target.targetId);
    if (idx < 0) {
      return;
    }
    const insertAt = target.edge === "before" ? idx : idx + 1;
    without.splice(insertAt, 0, draggedColumnId);
    void reorderColumns(activeProjectId, without);
  };

  const commitTaskPointerDrop = (
    draggedTaskId: string,
    target: PointerDropTarget,
  ) => {
    if (target.targetKind === "kanban_task") {
      const destColId = target.secondaryId;
      if (!destColId) {
        return;
      }
      const destTasksWithout = tasks
        .filter((tk) => tk.columnId === destColId && tk.id !== draggedTaskId)
        .map((tk) => tk.id);
      const anchorIdx = destTasksWithout.indexOf(target.targetId);
      const insertPos =
        anchorIdx < 0
          ? destTasksWithout.length
          : target.edge === "before"
            ? anchorIdx
            : anchorIdx + 1;
      void moveTask(draggedTaskId, destColId, insertPos);
      return;
    }

    if (target.targetKind === "kanban_column") {
      const destColId = target.targetId;
      const destCount = tasks.filter(
        (tk) => tk.columnId === destColId && tk.id !== draggedTaskId,
      ).length;
      void moveTask(draggedTaskId, destColId, destCount);
    }
  };

  const handleSubmitQuickAdd = async (columnId: string, rawTitle: string) => {
    const cleanTitle = rawTitle.trim();
    if (!cleanTitle) {
      return;
    }
    try {
      await createTask({
        projectId: activeProjectId,
        columnId,
        categoryId: categoryFilterId,
        sourceEntryId: null,
        contextId: null,
        title: cleanTitle,
        description: null,
        priority: "normal",
      });
      setQuickAddColumnId(null);
    } catch (err) {
      reportKanbanError(err);
    }
  };

  const handleSaveTaskEdit = async (input: UpdateKanbanTaskInput) => {
    try {
      await updateTask(input);
    } catch (err) {
      reportKanbanError(err);
      throw err;
    }
  };

  const handleChangeTaskPriority = (
    task: KanbanTask,
    priority: KanbanPriority,
  ) => {
    if (task.priority === priority) {
      return;
    }
    void updateTask({
      id: task.id,
      columnId: task.columnId,
      categoryId: task.categoryId,
      contextId: task.contextId,
      title: task.title,
      description: task.description,
      status: task.status,
      priority,
      position: task.position,
    }).catch(reportKanbanError);
  };

  return (
    <section
      className="kanban-stage"
      aria-label={t("kanban.titleSuffix")}
      onContextMenu={(e) => {
        e.preventDefault();
        openContextMenu(
          e.clientX,
          e.clientY,
          [
            {
              id: "board_new_task",
              label: t("kanban.newTask"),
              onSelect: () => setQuickAddColumnId(columns[0]?.id ?? null),
            },
            {
              id: "board_new_col",
              label: t("kanban.addColumn"),
              onSelect: () => setAddingColumn(true),
            },
            ...(!isStandaloneWindow
              ? [
                  {
                    id: "board_open_win",
                    label: t("sidebar.openPlanWindow"),
                    separatorBefore: true,
                    onSelect: () => {
                      void openProjectPlanWindow(activeProjectId);
                    },
                  },
                ]
              : []),
          ],
          t("kanban.titleSuffix"),
        );
      }}
    >
      <header className="kanban-topbar">
        <div className="kanban-title-group">
          <div className="kanban-title-row">
            <h1 className="kanban-main-title">
              {activeProject.name} · {t("kanban.titleSuffix")}
            </h1>
            <span className="badge-green-local">
              {t("kanban.serverPlanBadge")}
            </span>
          </div>
          <p className="kanban-subtitle">
            {t("kanban.statsSummary", {
              cols: columns.length,
              tasks: tasks.length,
            })}
          </p>
        </div>

        <div className="kanban-controls-right">
          <select
            className="kanban-filter-select"
            aria-label={t("kanban.allChannels")}
            value={categoryFilterId ?? ""}
            onChange={(e) => {
              const nextCatId = e.target.value || null;
              void setCategoryFilter(activeProjectId, nextCatId);
            }}
          >
            <option value="">{t("kanban.allChannels")}</option>
            {categories.map((cat) => (
              <option key={cat.id} value={cat.id}>
                # {cat.name}
              </option>
            ))}
          </select>

          <button
            type="button"
            className="btn-secondary"
            onClick={() => setAddingColumn((prev) => !prev)}
          >
            <PlusIcon size={13} />
            <span>{t("kanban.addColumn")}</span>
          </button>

          {!isStandaloneWindow && (
            <button
              type="button"
              className="btn-secondary"
              title={t("sidebar.openPlanWindow")}
              onClick={() => {
                void openProjectPlanWindow(activeProjectId);
              }}
            >
              <ExternalWindowIcon size={13} />
              <span>{t("kanban.openInWindow")}</span>
            </button>
          )}

          <button
            type="button"
            className="btn-primary-gold"
            onClick={() => setQuickAddColumnId(columns[0]?.id ?? null)}
          >
            <PlusIcon size={13} />
            <span>{t("kanban.newTask")}</span>
          </button>
        </div>
      </header>

      {addingColumn && (
        <form
          onSubmit={handleAddColumnSubmit}
          style={{
            margin: "8px 14px 0",
            padding: "8px 12px",
            borderRadius: "var(--radius-sm)",
            background: "var(--grad-card)",
            border: "1px solid var(--border-subtle)",
            display: "flex",
            alignItems: "center",
            flexWrap: "wrap",
            gap: "8px",
          }}
        >
          <input
            type="text"
            className="form-input"
            style={{ flex: 1, minWidth: "190px", height: "28px" }}
            placeholder={t("kanban.newColPlaceholder")}
            value={newColumnName}
            onChange={(e) => setNewColumnName(e.target.value)}
            autoFocus
          />
          <label
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: "6px",
              fontSize: "11.5px",
              color: "var(--text-secondary)",
              cursor: "pointer",
            }}
          >
            <input
              type="checkbox"
              checked={newColumnDone}
              onChange={(e) => setNewColumnDone(e.target.checked)}
            />
            <span>{t("kanban.marksCompleted")}</span>
          </label>
          <button type="submit" className="btn-primary-gold" style={{ height: "28px" }}>
            {t("kanban.createColumn")}
          </button>
          <button
            type="button"
            className="btn-secondary"
            style={{ height: "28px" }}
            onClick={() => setAddingColumn(false)}
          >
            {t("common.cancel")}
          </button>
        </form>
      )}

      {kanbanError && (
        <div
          className="form-error"
          style={{
            margin: "8px 14px 0",
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
          }}
        >
          <span>{kanbanError}</span>
          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.dismissError")}
            onClick={clearKanbanError}
          >
            <CloseIcon size={13} />
          </button>
        </div>
      )}

      <div
        className="kanban-columns-grid"
        style={{
          gridTemplateColumns: `repeat(${Math.max(1, columns.length)}, minmax(256px, 1fr))`,
          overflowX: "auto",
        }}
      >
        {columns.map((col, colIndex) => {
          const colTasks = tasks.filter((tk) => tk.columnId === col.id);
          const prevCol = colIndex > 0 ? columns[colIndex - 1] : null;
          const nextCol =
            colIndex + 1 < columns.length ? columns[colIndex + 1] : null;

          return (
            <KanbanColumn
              key={col.id}
              column={col}
              allColumns={columns}
              canMoveColumnLeft={colIndex > 0}
              canMoveColumnRight={colIndex + 1 < columns.length}
              canDeleteColumn={columns.length > 1}
              prevColumn={prevCol}
              nextColumn={nextCol}
              tasks={colTasks}
              categories={categories}
              contexts={contexts}
              isStandaloneWindow={isStandaloneWindow}
              isQuickAdding={quickAddColumnId === col.id}
              onStartQuickAdd={(cid) => setQuickAddColumnId(cid)}
              onCancelQuickAdd={() => setQuickAddColumnId(null)}
              onSubmitQuickAdd={handleSubmitQuickAdd}
              onRenameColumn={(cid, nextName) => {
                void updateColumn({ id: cid, name: nextName }).catch(reportKanbanError);
              }}
              onToggleDoneColumn={(c) => {
                void updateColumn({
                  id: c.id,
                  name: c.name,
                  colorHex: !c.isDoneColumn ? "#4EA373" : "#D8B252",
                  isDoneColumn: !c.isDoneColumn,
                }).catch(reportKanbanError);
              }}
              onShiftColumnLeft={() => handleShiftColumn(col.id, -1)}
              onShiftColumnRight={() => handleShiftColumn(col.id, 1)}
              onDeleteColumn={() => {
                requestDeleteConfirm({
                  title: t("deleteConfirm.columnTitle"),
                  targetName: col.name,
                  description: t("deleteConfirm.columnDesc", {
                    name: col.name,
                    count: colTasks.length,
                  }),
                  confirmLabel: t("deleteConfirm.columnConfirm"),
                  severity: "standard",
                  onConfirm: () => deleteColumn(activeProjectId, col.id, null),
                });
              }}
              onCommitColumnDrop={commitColumnPointerDrop}
              onCommitTaskDrop={commitTaskPointerDrop}
              onSaveTaskEdit={handleSaveTaskEdit}
              onChangeTaskPriority={handleChangeTaskPriority}
              onDeleteTask={(taskId) => {
                const targetTask = tasks.find((tk) => tk.id === taskId);
                requestDeleteConfirm({
                  title: t("deleteConfirm.taskTitle"),
                  targetName: targetTask?.title ?? t("search.kindTask"),
                  description: t("deleteConfirm.taskDesc"),
                  confirmLabel: t("deleteConfirm.taskConfirm"),
                  severity: "standard",
                  onConfirm: () => deleteTask(activeProjectId, taskId),
                });
              }}
              onMoveTask={(taskId, nextColId, pos) => {
                void moveTask(taskId, nextColId, pos);
              }}
              onJumpToCategory={(catId) => {
                if (!isStandaloneWindow) {
                  selectCategory(catId);
                }
              }}
            />
          );
        })}
      </div>
    </section>
  );
};
