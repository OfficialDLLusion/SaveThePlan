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
import { useProjectStore } from "../../stores/useProjectStore";
import { useSearchStore } from "../../stores/useSearchStore";
import { useStreamStore } from "../../stores/useStreamStore";
import type { GlobalSearchHit } from "../../types/kanban";
import {
  CloseIcon,
  HistoryIcon,
  KanbanIcon,
  SearchIcon,
} from "../icons/LocalIcons";

export const GlobalSearchModal: React.FC = () => {
  const { t, formatDateTime } = useI18n();

  const isOpen = useSearchStore((s) => s.isOpen);
  const mode = useSearchStore((s) => s.mode);
  const scopeCurrentProjectOnly = useSearchStore((s) => s.scopeCurrentProjectOnly);
  const query = useSearchStore((s) => s.query);
  const results = useSearchStore((s) => s.results);
  const historyItems = useSearchStore((s) => s.historyItems);
  const searchError = useSearchStore((s) => s.searchError);

  const setMode = useSearchStore((s) => s.setMode);
  const setScopeCurrentProjectOnly = useSearchStore((s) => s.setScopeCurrentProjectOnly);
  const closeSearchModal = useSearchStore((s) => s.closeSearchModal);
  const runQuery = useSearchStore((s) => s.runQuery);
  const loadHistory = useSearchStore((s) => s.loadHistory);

  const activeProjectId = useProjectStore((s) => s.activeProjectId);
  const selectProject = useProjectStore((s) => s.selectProject);
  const selectCategory = useProjectStore((s) => s.selectCategory);
  const setStageMode = useProjectStore((s) => s.setStageMode);

  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const effectiveProjectFilter = scopeCurrentProjectOnly ? activeProjectId : null;

  useEffect(() => {
    if (!isOpen) {
      return;
    }
    setSelectedIndex(0);
    if (mode === "history") {
      void loadHistory(effectiveProjectFilter);
    } else if (query.trim().length > 0) {
      void runQuery(query, effectiveProjectFilter);
    }
    inputRef.current?.focus();
  }, [isOpen, mode, effectiveProjectFilter]);

  const navigableHits: GlobalSearchHit[] = useMemo(() => {
    if (mode === "history") {
      const q = query.trim().toLowerCase();
      if (!q) {
        return historyItems;
      }
      return historyItems.filter(
        (h) =>
          h.titleOrPreview.toLowerCase().includes(q) ||
          h.projectName.toLowerCase().includes(q) ||
          (h.categoryName ?? "").toLowerCase().includes(q),
      );
    }
    if (!results) {
      return [];
    }
    return [...results.entryHits, ...results.kanbanHits];
  }, [mode, query, results, historyItems]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [navigableHits.length, mode]);

  if (!isOpen) {
    return null;
  }

  const jumpToHit = async (hit: GlobalSearchHit) => {
    if (hit.projectId !== activeProjectId) {
      await selectProject(hit.projectId);
    }
    if (hit.kind === "kanban_task") {
      setStageMode("kanban");
    } else if (hit.categoryId) {
      selectCategory(hit.categoryId);
      useStreamStore.getState().requestJumpToEntry(hit.itemId);
    }
    closeSearchModal();
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      closeSearchModal();
      return;
    }
    if (navigableHits.length === 0) {
      return;
    }
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIndex((prev) => (prev + 1) % navigableHits.length);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIndex((prev) =>
        prev === 0 ? navigableHits.length - 1 : prev - 1,
      );
    } else if (e.key === "Enter") {
      e.preventDefault();
      const chosen = navigableHits[selectedIndex];
      if (chosen) {
        void jumpToHit(chosen);
      }
    }
  };

  return (
    <div className="modal-backdrop" onClick={closeSearchModal}>
      <div
        className="modal-card is-xl"
        role="dialog"
        aria-modal="true"
        aria-label={t("search.tabSearch")}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={handleKeyDown}
      >
        <div className="search-input-shell">
          {mode === "history" ? <HistoryIcon size={18} /> : <SearchIcon size={18} />}
          <input
            ref={inputRef}
            type="text"
            className="search-modal-input"
            autoFocus
            placeholder={
              mode === "history"
                ? t("search.placeholderHistory")
                : t("search.placeholderSearch")
            }
            value={query}
            onChange={(e) => {
              const val = e.target.value;
              if (mode === "search") {
                void runQuery(val, effectiveProjectFilter);
              } else {
                useSearchStore.setState({ query: val });
              }
            }}
          />
          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.close")}
            onClick={closeSearchModal}
          >
            <CloseIcon size={16} />
          </button>
        </div>

        <div className="search-tabs-bar">
          <div className="segmented-tabs">
            <button
              type="button"
              className={`segmented-tab-btn ${mode === "search" ? "is-active" : ""}`}
              onClick={() => setMode("search")}
            >
              {t("search.tabSearch")}
            </button>
            <button
              type="button"
              className={`segmented-tab-btn ${mode === "history" ? "is-active" : ""}`}
              onClick={() => setMode("history")}
            >
              {t("search.tabHistory")}
            </button>
          </div>

          {activeProjectId && (
            <div className="segmented-tabs">
              <button
                type="button"
                className={`segmented-tab-btn ${!scopeCurrentProjectOnly ? "is-active" : ""}`}
                onClick={() => setScopeCurrentProjectOnly(false)}
              >
                {t("search.scopeAll")}
              </button>
              <button
                type="button"
                className={`segmented-tab-btn ${scopeCurrentProjectOnly ? "is-active" : ""}`}
                onClick={() => setScopeCurrentProjectOnly(true)}
              >
                {t("search.scopeCurrent")}
              </button>
            </div>
          )}
        </div>

        {searchError && (
          <div className="form-error" style={{ margin: "12px 16px 0" }}>
            {searchError}
          </div>
        )}

        <div className="search-results-list">
          {mode === "search" && !query.trim() ? (
            <div style={{ padding: "28px 12px", textAlign: "center", color: "var(--text-muted)" }}>
              {t("search.emptyPrompt")}
            </div>
          ) : navigableHits.length === 0 ? (
            <div style={{ padding: "28px 12px", textAlign: "center", color: "var(--text-muted)" }}>
              {mode === "history"
                ? t("search.noHistory")
                : t("search.noResults")}
            </div>
          ) : (
            navigableHits.map((hit, idx) => {
              const isSelected = idx === selectedIndex;
              return (
                <button
                  key={`${hit.kind}_${hit.itemId}`}
                  type="button"
                  className={`search-hit-row ${isSelected ? "is-selected" : ""}`}
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={() => {
                    void jumpToHit(hit);
                  }}
                >
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: "10px",
                    }}
                  >
                    <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                      <span
                        className="meta-badge"
                        style={{
                          padding: "1px 7px",
                          fontSize: "10.5px",
                          backgroundColor:
                            hit.kind === "kanban_task"
                              ? "var(--accent-soft)"
                              : "rgba(78, 163, 115, 0.14)",
                          borderColor:
                            hit.kind === "kanban_task"
                              ? "var(--accent-border)"
                              : "rgba(78, 163, 115, 0.42)",
                          color:
                            hit.kind === "kanban_task"
                              ? "var(--accent)"
                              : "var(--success)",
                        }}
                      >
                        {hit.kind === "kanban_task" ? (
                          <>
                            <KanbanIcon size={11} />
                            <span>{t("search.kindTask")}</span>
                          </>
                        ) : (
                          <span>{t("search.kindEntry")}</span>
                        )}
                      </span>

                      <span style={{ fontSize: "12px", fontWeight: 600, color: "var(--text-secondary)" }}>
                        {hit.projectName}
                        {hit.categoryName
                          ? ` · # ${hit.categoryName}`
                          : ` · ${t("sidebar.projectPlan")}`}
                      </span>
                    </div>

                    <span className="tabular-nums" style={{ fontSize: "11px", color: "var(--text-muted)" }}>
                      {formatDateTime(hit.createdAt)}
                    </span>
                  </div>

                  <div style={{ fontSize: "13.5px", fontWeight: 700, color: "var(--text-primary)" }}>
                    {hit.titleOrPreview}
                  </div>

                  {hit.snippet && (
                    <div style={{ fontSize: "12px", color: "var(--text-secondary)", lineHeight: 1.45 }}>
                      {renderHighlightedSnippet(hit.snippet)}
                    </div>
                  )}
                </button>
              );
            })
          )}
        </div>

        <div
          className="modal-footer"
          style={{ justifyContent: "space-between", fontSize: "11.5px", color: "var(--text-muted)" }}
        >
          <span>{t("search.footerHint")}</span>
          <span className="tabular-nums">
            {t("search.itemCount", { count: navigableHits.length })}
          </span>
        </div>
      </div>
    </div>
  );
};

/* The backend marks FTS5 matches with the control characters STX (U+0002) and ETX (U+0003),
which plan text never contains, so ordinary [brackets] are never highlighted */
const SNIPPET_MATCH_START = "\u0002";
const SNIPPET_MATCH_END = "\u0003";

function renderHighlightedSnippet(snippet: string): React.ReactNode[] {
  const parts = snippet.split(/(\u0002[^\u0003]*\u0003)/g);
  return parts.map((part, idx) => {
    if (
      part.startsWith(SNIPPET_MATCH_START) &&
      part.endsWith(SNIPPET_MATCH_END) &&
      part.length > 2
    ) {
      return (
        <mark key={`hl_${idx}`} className="search-snippet-mark">
          {part.slice(1, part.length - 1)}
        </mark>
      );
    }
    return <React.Fragment key={`tx_${idx}`}>{part}</React.Fragment>;
  });
}
