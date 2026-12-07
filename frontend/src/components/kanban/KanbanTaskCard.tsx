// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useState } from "react";
import { useI18n } from "../../i18n";
import {
  type ContextMenuEntry,
  useContextMenuStore,
} from "../../stores/useContextMenuStore";
import {
  type PointerDropTarget,
  startPointerDragSession,
  useDragStore,
} from "../../stores/useDragStore";
import { hexToRgba } from "../../theme/applyThemeVariables";
import type {
  KanbanColumnRecord,
  KanbanPriority,
  KanbanTask,
  UpdateKanbanTaskInput,
} from "../../types/kanban";
import type { EntryContext } from "../../types/stream";
import type { Category } from "../../types/workspace";
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  EditIcon,
  MoreHorizontalIcon,
  TrashIcon,
} from "../icons/LocalIcons";
import { copyTextWithClipboardGuard } from "../../utils/clipboardGuard";

interface KanbanTaskCardProps {
  task: KanbanTask;
  allColumns: KanbanColumnRecord[];
  prevColumn: KanbanColumnRecord | null;
  nextColumn: KanbanColumnRecord | null;
  categories: Category[];
  contexts: EntryContext[];
  isStandaloneWindow: boolean;
  onSaveEdit: (input: UpdateKanbanTaskInput) => Promise<void>;
  onChangePriority: (task: KanbanTask, priority: KanbanPriority) => void;
  onDelete: (taskId: string) => void;
  onMoveColumn: (taskId: string, targetColumnId: string) => void;
  onCommitTaskDrop: (draggedTaskId: string, target: PointerDropTarget) => void;
  onJumpToCategory: (categoryId: string) => void;
}

const PRIORITY_ORDER: KanbanPriority[] = ["urgent", "high", "normal", "low"];

export const KanbanTaskCard: React.FC<KanbanTaskCardProps> = ({
  task,
  allColumns,
  prevColumn,
  nextColumn,
  categories,
  contexts,
  isStandaloneWindow,
  onSaveEdit,
  onChangePriority,
  onDelete,
  onMoveColumn,
  onCommitTaskDrop,
  onJumpToCategory,
}) => {
  const { t } = useI18n();
  const openContextMenu = useContextMenuStore((s) => s.openContextMenu);
  const hoverTarget = useDragStore((s) => s.hoverTarget);

  const priorityLabels: Record<KanbanPriority, string> = {
    low: t("kanban.priorityLow"),
    normal: t("kanban.priorityNormal"),
    high: t("kanban.priorityHigh"),
    urgent: t("kanban.priorityUrgent"),
  };

  const [isEditing, setIsEditing] = useState(false);
  const [draftTitle, setDraftTitle] = useState(task.title);
  const [draftDesc, setDraftDesc] = useState(task.description);
  const [draftColumnId, setDraftColumnId] = useState(task.columnId);
  const [draftPriority, setDraftPriority] = useState<KanbanPriority>(task.priority);
  const [draftCategoryId, setDraftCategoryId] = useState(task.categoryId ?? "");
  const [draftContextId, setDraftContextId] = useState(task.contextId ?? "");
  const [saving, setSaving] = useState(false);

  const beginEdit = () => {
    setDraftTitle(task.title);
    setDraftDesc(task.description);
    setDraftColumnId(task.columnId);
    setDraftPriority(task.priority);
    setDraftCategoryId(task.categoryId ?? "");
    setDraftContextId(task.contextId ?? "");
    setIsEditing(true);
  };

  const submitEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleanTitle = draftTitle.trim();
    if (!cleanTitle || saving) {
      return;
    }
    setSaving(true);
    try {
      await onSaveEdit({
        id: task.id,
        columnId: draftColumnId || task.columnId,
        categoryId: draftCategoryId || null,
        contextId: draftContextId || null,
        title: cleanTitle,
        description: draftDesc,
        priority: draftPriority,
        position: task.position,
      });
      setIsEditing(false);
    } catch {
      /* Error is reported by board banner */
    } finally {
      setSaving(false);
    }
  };

  const matchedCategory = task.categoryId
    ? categories.find((c) => c.id === task.categoryId) ?? null
    : null;
  const matchedContext = task.contextId
    ? contexts.find((c) => c.id === task.contextId) ?? null
    : null;

  const isDropBefore =
    hoverTarget?.targetKind === "kanban_task" &&
    hoverTarget.targetId === task.id &&
    hoverTarget.edge === "before";
  const isDropAfter =
    hoverTarget?.targetKind === "kanban_task" &&
    hoverTarget.targetId === task.id &&
    hoverTarget.edge === "after";

  const openTaskMenuAt = (x: number, y: number) => {
    const items: ContextMenuEntry[] = [
      {
        id: "edit_task",
        label: t("kanban.editTask"),
        onSelect: beginEdit,
      },
      {
        id: "copy_task_title",
        label: t("kanban.copyTaskTitle"),
        onSelect: () => {
          void copyTextWithClipboardGuard(task.title);
        },
      },
    ];

    if (matchedCategory && !isStandaloneWindow) {
      items.push({
        id: "jump_channel",
        label: t("kanban.openChannel", { name: matchedCategory.name }),
        onSelect: () => onJumpToCategory(matchedCategory.id),
      });
    }

    allColumns.forEach((col, idx) => {
      items.push({
        id: `move_task_col_${col.id}`,
        label: col.name,
        separatorBefore: idx === 0,
        sectionLabel: idx === 0 ? t("kanban.moveToColumn") : undefined,
        checked: col.id === task.columnId,
        onSelect: () => {
          if (col.id !== task.columnId) {
            onMoveColumn(task.id, col.id);
          }
        },
      });
    });

    PRIORITY_ORDER.forEach((prio, idx) => {
      items.push({
        id: `set_prio_${prio}`,
        label: priorityLabels[prio],
        separatorBefore: idx === 0,
        sectionLabel: idx === 0 ? t("kanban.priority") : undefined,
        checked: task.priority === prio,
        onSelect: () => onChangePriority(task, prio),
      });
    });

    items.push({
      id: "delete_task",
      label: t("kanban.deleteTask"),
      danger: true,
      separatorBefore: true,
      onSelect: () => onDelete(task.id),
    });

    openContextMenu(x, y, items, task.title);
  };

  if (isEditing) {
    return (
      <article
        className="kanban-card is-editing"
        data-no-drag="true"
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            setIsEditing(false);
          }
        }}
      >
        <form className="kanban-inline-edit" onSubmit={submitEdit}>
          <input
            type="text"
            className="form-input"
            style={{ height: "28px", fontSize: "12.5px", padding: "0 8px" }}
            placeholder={t("kanban.taskTitlePlaceholder")}
            value={draftTitle}
            onChange={(e) => setDraftTitle(e.target.value)}
            autoFocus
          />

          <textarea
            className="form-input"
            style={{
              minHeight: "56px",
              padding: "6px 8px",
              height: "auto",
              fontSize: "11.5px",
              resize: "vertical",
            }}
            placeholder={t("kanban.taskNotesPlaceholder")}
            value={draftDesc}
            onChange={(e) => setDraftDesc(e.target.value)}
          />

          <div className="kanban-inline-edit-grid">
            <select
              className="composer-select"
              aria-label={t("kanban.moveToColumn")}
              value={draftColumnId}
              onChange={(e) => setDraftColumnId(e.target.value)}
            >
              {allColumns.map((col) => (
                <option key={col.id} value={col.id}>
                  {col.name}
                </option>
              ))}
            </select>

            <select
              className="composer-select"
              aria-label={t("kanban.priority")}
              value={draftPriority}
              onChange={(e) =>
                setDraftPriority(e.target.value as KanbanPriority)
              }
            >
              {PRIORITY_ORDER.map((prio) => (
                <option key={prio} value={prio}>
                  {priorityLabels[prio]}
                </option>
              ))}
            </select>

            <select
              className="composer-select"
              aria-label={t("kanban.allChannels")}
              value={draftCategoryId}
              onChange={(e) => setDraftCategoryId(e.target.value)}
            >
              <option value="">{t("kanban.serverwide")}</option>
              {categories.map((cat) => (
                <option key={cat.id} value={cat.id}>
                  # {cat.name}
                </option>
              ))}
            </select>

            <select
              className="composer-select"
              aria-label={t("composer.contextPickerTitle")}
              value={draftContextId}
              onChange={(e) => setDraftContextId(e.target.value)}
            >
              <option value="">{t("kanban.noContext")}</option>
              {contexts.map((ctx) => (
                <option key={ctx.id} value={ctx.id}>
                  {ctx.symbol} {ctx.name}
                </option>
              ))}
            </select>
          </div>

          <div className="kanban-inline-form-actions">
            <button
              type="button"
              className="composer-mini-btn"
              onClick={() => setIsEditing(false)}
            >
              {t("common.cancel")}
            </button>
            <button
              type="submit"
              className="btn-primary-gold"
              style={{ height: "24px", padding: "0 10px", fontSize: "11.5px" }}
              disabled={saving || !draftTitle.trim()}
            >
              {saving ? t("common.saving") : t("common.save")}
            </button>
          </div>
        </form>
      </article>
    );
  }

  return (
    <article
      data-drop-kanban-task-id={task.id}
      data-drop-kanban-task-col-id={task.columnId}
      className={`kanban-card ${isDropBefore ? "is-drop-before" : ""} ${isDropAfter ? "is-drop-after" : ""}`}
      onPointerDown={(e) => {
        startPointerDragSession(
          e,
          {
            kind: "kanban_task",
            itemId: task.id,
            label: task.title,
          },
          (target) => onCommitTaskDrop(task.id, target),
        );
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        openTaskMenuAt(e.clientX, e.clientY);
      }}
      onDoubleClick={beginEdit}
    >
      <div className="kanban-card-header">
        <div className="kanban-card-badges">
          <span className={`priority-pill is-${task.priority}`}>
            {priorityLabels[task.priority]}
          </span>

          {matchedContext && (
            <span
              className="meta-badge"
              style={{
                backgroundColor: hexToRgba(matchedContext.colorHex, 0.16),
                borderColor: hexToRgba(matchedContext.colorHex, 0.45),
                color: matchedContext.colorHex,
                padding: "1px 6px",
                fontSize: "10px",
              }}
            >
              <span>{matchedContext.symbol}</span>
              <span>{matchedContext.name}</span>
            </span>
          )}

          {task.sourceEntryId && (
            <span
              className="meta-badge"
              style={{
                backgroundColor: "var(--bg-input)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-muted)",
                padding: "1px 6px",
                fontSize: "10px",
              }}
            >
              {t("kanban.linkedEntry")}
            </span>
          )}
        </div>

        <div className="kanban-card-tools" data-no-drag="true">
          <button
            type="button"
            className="icon-action-btn"
            style={{ width: "22px", height: "22px" }}
            title={t("kanban.editTask")}
            onClick={beginEdit}
          >
            <EditIcon size={12} />
          </button>
          <button
            type="button"
            className="icon-action-btn is-danger"
            style={{ width: "22px", height: "22px" }}
            title={t("kanban.deleteTask")}
            onClick={() => onDelete(task.id)}
          >
            <TrashIcon size={12} />
          </button>
          <button
            type="button"
            className="icon-action-btn"
            style={{ width: "22px", height: "22px" }}
            title={task.title}
            onClick={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              openTaskMenuAt(rect.left, rect.bottom + 4);
            }}
          >
            <MoreHorizontalIcon size={12} />
          </button>
        </div>
      </div>

      <div className="kanban-card-title">{task.title}</div>

      {task.description.trim().length > 0 && (
        <div className="kanban-card-desc">{task.description}</div>
      )}

      <div className="kanban-card-footer" data-no-drag="true">
        <div>
          {matchedCategory ? (
            <button
              type="button"
              className="kanban-cat-chip"
              title={t("kanban.openChannel", { name: matchedCategory.name })}
              onClick={() => onJumpToCategory(matchedCategory.id)}
            >
              <span>#</span>
              <span>{matchedCategory.name}</span>
            </button>
          ) : task.categoryName ? (
            <span className="kanban-cat-chip"># {task.categoryName}</span>
          ) : (
            <span style={{ fontSize: "10.5px", color: "var(--text-muted)" }}>
              {t("kanban.projectwide")}
            </span>
          )}
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: "2px" }}>
          {prevColumn && (
            <button
              type="button"
              className="icon-action-btn"
              style={{ width: "22px", height: "22px" }}
              title={t("kanban.moveTo", { column: prevColumn.name })}
              onClick={() => onMoveColumn(task.id, prevColumn.id)}
            >
              <ArrowLeftIcon size={13} />
            </button>
          )}
          {nextColumn && (
            <button
              type="button"
              className="icon-action-btn"
              style={{ width: "22px", height: "22px" }}
              title={t("kanban.moveTo", { column: nextColumn.name })}
              onClick={() => onMoveColumn(task.id, nextColumn.id)}
            >
              <ArrowRightIcon size={13} />
            </button>
          )}
        </div>
      </div>
    </article>
  );
};
