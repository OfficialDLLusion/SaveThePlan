// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useMemo, useRef, useState } from "react";
import { useI18n } from "../../i18n";
import { extractErrorMessage } from "../../ipc/tauriClient";
import { useDeleteConfirmStore } from "../../stores/useDeleteConfirmStore";
import { useKanbanStore } from "../../stores/useKanbanStore";
import { useProjectStore } from "../../stores/useProjectStore";
import { useStreamStore } from "../../stores/useStreamStore";
import { EntryCard } from "./EntryCard";

interface EntryListProps {
  projectId: string;
  categoryId: string;
  categoryName: string;
}

export const EntryList: React.FC<EntryListProps> = ({
  projectId,
  categoryId,
  categoryName,
}) => {
  const { t } = useI18n();

  const entries = useStreamStore((s) => s.entries);
  const contexts = useStreamStore((s) => s.contexts);
  const entryTypes = useStreamStore((s) => s.entryTypes);
  const filterQuery = useStreamStore((s) => s.inChannelFilterQuery);
  const activeTopicFilter = useStreamStore((s) => s.activeTopicFilter);
  const editingEntryId = useStreamStore((s) => s.editingEntryId);
  const jumpToEntryId = useStreamStore((s) => s.jumpToEntryId);
  const jumpToEntryNonce = useStreamStore((s) => s.jumpToEntryNonce);

  const startEditingEntry = useStreamStore((s) => s.startEditingEntry);
  const saveEditedEntry = useStreamStore((s) => s.saveEditedEntry);
  const togglePinEntry = useStreamStore((s) => s.togglePinEntry);
  const deleteEntry = useStreamStore((s) => s.deleteEntry);
  const switchEntryTaskColumn = useStreamStore((s) => s.switchEntryTaskColumn);
  const linkEntryToTask = useStreamStore((s) => s.linkEntryToTask);
  const refreshActiveCategoryStream = useStreamStore(
    (s) => s.refreshActiveCategoryStream,
  );
  const setActiveTopicFilter = useStreamStore((s) => s.setActiveTopicFilter);
  const revealAttachment = useStreamStore((s) => s.revealAttachment);
  const clearJumpToEntry = useStreamStore((s) => s.clearJumpToEntry);

  const selectCategoryByName = useProjectStore((s) => s.selectCategoryByName);
  const setStageMode = useProjectStore((s) => s.setStageMode);
  const kanbanLoadedProjectId = useKanbanStore((s) => s.loadedProjectId);
  const rawKanbanColumns = useKanbanStore((s) => s.columns);
  const promoteEntryToKanban = useKanbanStore((s) => s.promoteEntryToKanban);
  const requestDeleteConfirm = useDeleteConfirmStore((s) => s.requestDeleteConfirm);

  const kanbanColumns =
    kanbanLoadedProjectId === projectId ? rawKanbanColumns : [];

  const scrollRef = useRef<HTMLDivElement | null>(null);
  const highlightTimerRef = useRef<number | null>(null);
  const [highlightedEntryId, setHighlightedEntryId] = useState<string | null>(
    null,
  );

  const visibleEntries = useMemo(() => {
    const q = filterQuery.trim().toLowerCase();
    const topicLower = activeTopicFilter?.toLowerCase() ?? null;

    return entries.filter((entry) => {
      if (topicLower) {
        const hasTopic = entry.topics.some(
          (tp) => tp.toLowerCase() === topicLower,
        );
        if (!hasTopic) {
          return false;
        }
      }

      if (!q) {
        return true;
      }

      if (entry.bodyMarkdown.toLowerCase().includes(q)) {
        return true;
      }
      if (entry.context?.name.toLowerCase().includes(q)) {
        return true;
      }
      if (entry.entryType?.name.toLowerCase().includes(q)) {
        return true;
      }
      if (entry.topics.some((tp) => tp.toLowerCase().includes(q))) {
        return true;
      }
      if (entry.linkedTask?.title.toLowerCase().includes(q)) {
        return true;
      }
      if (
        entry.attachments.some((a) =>
          a.originalFileName.toLowerCase().includes(q),
        )
      ) {
        return true;
      }
      return false;
    });
  }, [entries, filterQuery, activeTopicFilter]);

  /* Scroll to bottom on normal stream updates unless a jump-to-message request is active */
  useEffect(() => {
    if (
      scrollRef.current &&
      !filterQuery &&
      !activeTopicFilter &&
      !jumpToEntryId
    ) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [entries.length, categoryId, filterQuery, activeTopicFilter, jumpToEntryId]);

  /* Jump to pinned or linked message and highlight it briefly */
  useEffect(() => {
    if (!jumpToEntryId) {
      return;
    }
    const container = scrollRef.current;
    if (!container) {
      return;
    }
    const escapedId =
      typeof CSS !== "undefined" && typeof CSS.escape === "function"
        ? CSS.escape(jumpToEntryId)
        : jumpToEntryId.replace(/"/g, '\\"');
    const targetEl = container.querySelector<HTMLElement>(
      `[data-entry-id="${escapedId}"]`,
    );
    if (!targetEl) {
      return;
    }
    targetEl.scrollIntoView({ behavior: "smooth", block: "center" });
    setHighlightedEntryId(jumpToEntryId);
    clearJumpToEntry();

    if (highlightTimerRef.current !== null) {
      window.clearTimeout(highlightTimerRef.current);
    }
    highlightTimerRef.current = window.setTimeout(() => {
      setHighlightedEntryId(null);
      highlightTimerRef.current = null;
    }, 2000);
  }, [jumpToEntryId, jumpToEntryNonce, visibleEntries.length, clearJumpToEntry]);

  useEffect(() => {
    return () => {
      if (highlightTimerRef.current !== null) {
        window.clearTimeout(highlightTimerRef.current);
      }
    };
  }, []);

  if (entries.length === 0) {
    return (
      <div className="entry-stream-scroll" ref={scrollRef}>
        <div className="empty-state-box">
          <h3 className="empty-state-title">
            {t("stream.emptyTitle", { channel: categoryName })}
          </h3>
          <p className="empty-state-desc">{t("stream.emptyDesc")}</p>
        </div>
      </div>
    );
  }

  if (visibleEntries.length === 0) {
    return (
      <div className="entry-stream-scroll" ref={scrollRef}>
        <div className="empty-state-box">
          <h3 className="empty-state-title">{t("stream.noMatchesTitle")}</h3>
          <p className="empty-state-desc">{t("stream.noMatchesDesc")}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="entry-stream-scroll" ref={scrollRef}>
      {visibleEntries.map((entry) => (
        <EntryCard
          key={entry.id}
          entry={entry}
          contexts={contexts}
          entryTypes={entryTypes}
          kanbanColumns={kanbanColumns}
          isEditing={editingEntryId === entry.id}
          isJumpHighlighted={highlightedEntryId === entry.id}
          onStartEdit={() => startEditingEntry(entry.id)}
          onCancelEdit={() => startEditingEntry(null)}
          onSaveEdit={(contextId, entryTypeId, bodyMarkdown) =>
            saveEditedEntry({
              id: entry.id,
              contextId,
              entryTypeId,
              bodyMarkdown,
            })
          }
          onPromoteToKanban={async (targetColumnId) => {
            try {
              await promoteEntryToKanban(entry, targetColumnId ?? null);
              await refreshActiveCategoryStream(projectId, categoryId);
            } catch (err) {
              useStreamStore.setState({ streamError: extractErrorMessage(err) });
            }
          }}
          onSwitchLinkedTaskColumn={(targetColId) => {
            void switchEntryTaskColumn(entry.id, targetColId);
          }}
          onUnlinkTask={() => {
            void linkEntryToTask(entry.id, null);
          }}
          onOpenProjectPlan={() => setStageMode("kanban")}
          onTogglePin={() => {
            void togglePinEntry(entry);
          }}
          onDelete={() => {
            const preview =
              entry.bodyMarkdown.trim().replace(/\s+/g, " ").slice(0, 56) ||
              entry.attachments[0]?.originalFileName ||
              `# ${categoryName}`;
            requestDeleteConfirm({
              title: t("deleteConfirm.entryTitle"),
              targetName: preview.length >= 56 ? `${preview}...` : preview,
              description: t("deleteConfirm.entryDesc"),
              confirmLabel: t("deleteConfirm.entryConfirm"),
              severity: "standard",
              onConfirm: () => deleteEntry(projectId, categoryId, entry.id),
            });
          }}
          onNavigateCategoryName={(name) => {
            selectCategoryByName(name);
          }}
          onSelectTopic={(topic) => setActiveTopicFilter(topic)}
          onRevealAttachment={(storedVaultPath) => {
            void revealAttachment(storedVaultPath);
          }}
        />
      ))}
    </div>
  );
};
