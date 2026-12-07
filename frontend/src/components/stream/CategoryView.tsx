// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect } from "react";
import { useI18n } from "../../i18n";
import { useContextMenuStore } from "../../stores/useContextMenuStore";
import { useProjectStore } from "../../stores/useProjectStore";
import { useStreamStore } from "../../stores/useStreamStore";
import {
  ArchiveIcon,
  BacklinkIcon,
  CloseIcon,
  PinIcon,
  RestoreIcon,
  SearchIcon,
  StarHighlightIcon,
} from "../icons/LocalIcons";
import { BacklinksDrawer } from "./BacklinksDrawer";
import { EntryComposer } from "./EntryComposer";
import { EntryList } from "./EntryList";
import { PinnedEntriesDrawer } from "./PinnedEntriesDrawer";

export const CategoryView: React.FC = () => {
  const { t } = useI18n();

  const activeProjectId = useProjectStore((s) => s.activeProjectId);
  const categories = useProjectStore((s) => s.categories);
  const archivedCategories = useProjectStore((s) => s.archivedCategories);
  const activeCategoryId = useProjectStore((s) => s.activeCategoryId);
  const openEditCategoryModal = useProjectStore((s) => s.openEditCategoryModal);
  const toggleCategoryHighlighted = useProjectStore(
    (s) => s.toggleCategoryHighlighted,
  );
  const unarchiveCategory = useProjectStore((s) => s.unarchiveCategory);
  const openProjectPlanWindow = useProjectStore((s) => s.openProjectPlanWindow);

  const entries = useStreamStore((s) => s.entries);
  const pinnedEntries = useStreamStore((s) => s.pinnedEntries);
  const backlinks = useStreamStore((s) => s.backlinks);
  const filterQuery = useStreamStore((s) => s.inChannelFilterQuery);
  const activeTopicFilter = useStreamStore((s) => s.activeTopicFilter);
  const openDrawer = useStreamStore((s) => s.openDrawer);
  const streamError = useStreamStore((s) => s.streamError);

  const loadCategoryStream = useStreamStore((s) => s.loadCategoryStream);
  const setInChannelFilterQuery = useStreamStore(
    (s) => s.setInChannelFilterQuery,
  );
  const setActiveTopicFilter = useStreamStore((s) => s.setActiveTopicFilter);
  const toggleSideDrawer = useStreamStore((s) => s.toggleSideDrawer);
  const clearStreamError = useStreamStore((s) => s.clearStreamError);

  const openContextMenu = useContextMenuStore((s) => s.openContextMenu);

  const activeCategory =
    categories.find((c) => c.id === activeCategoryId) ??
    archivedCategories.find((c) => c.id === activeCategoryId) ??
    null;

  useEffect(() => {
    if (activeProjectId && activeCategoryId) {
      void loadCategoryStream(activeProjectId, activeCategoryId);
    }
  }, [activeProjectId, activeCategoryId, loadCategoryStream]);

  if (!activeProjectId || !activeCategory) {
    return (
      <div className="empty-state-box">
        <h2 className="empty-state-title">{t("stream.selectOrCreate")}</h2>
        <p className="empty-state-desc">{t("stream.selectOrCreateDesc")}</p>
      </div>
    );
  }

  return (
    <section className="category-view" aria-label={activeCategory.name}>
      <header
        className="category-header"
        onContextMenu={(e) => {
          e.preventDefault();
          openContextMenu(
            e.clientX,
            e.clientY,
            [
              {
                id: "highlight_active_channel",
                label: activeCategory.isHighlighted
                  ? t("sidebar.removeHighlight")
                  : t("sidebar.highlightChannel"),
                checked: activeCategory.isHighlighted,
                onSelect: () => {
                  void toggleCategoryHighlighted(activeCategory);
                },
              },
              {
                id: "edit_active_channel",
                label: t("sidebar.renameChannel"),
                onSelect: () => openEditCategoryModal(activeCategory),
              },
              {
                id: "toggle_pinned_drawer",
                label: t("stream.pinned"),
                separatorBefore: true,
                checked: openDrawer === "pinned",
                onSelect: () => toggleSideDrawer("pinned"),
              },
              {
                id: "toggle_backlinks_drawer",
                label: t("stream.backlinks"),
                checked: openDrawer === "backlinks",
                onSelect: () => toggleSideDrawer("backlinks"),
              },
              {
                id: "open_plan_win",
                label: t("sidebar.openPlanWindow"),
                separatorBefore: true,
                onSelect: () => {
                  void openProjectPlanWindow(activeProjectId);
                },
              },
            ],
            `# ${activeCategory.name}`,
          );
        }}
      >
        <div className="category-header-left">
          <span className="category-header-hash">#</span>
          <h1 className="category-header-title">{activeCategory.name}</h1>
          {activeCategory.isHighlighted && (
            <span
              title={t("sidebar.highlightedTooltip")}
              style={{
                color: "var(--accent)",
                display: "inline-flex",
                alignItems: "center",
              }}
            >
              <StarHighlightIcon size={13} filled={true} />
            </span>
          )}
          <span className="category-entry-count">
            · {entries.length}{" "}
            {entries.length === 1
              ? t("stream.entrySingular")
              : t("stream.entryPlural")}
          </span>
        </div>

        <div className="category-header-right">
          <button
            type="button"
            className={`header-pill-btn ${openDrawer === "backlinks" ? "is-active" : ""}`}
            onClick={() => toggleSideDrawer("backlinks")}
          >
            <BacklinkIcon size={13} />
            <span>{t("stream.backlinks")}</span>
            <span className="tabular-nums">({backlinks.length})</span>
          </button>

          <button
            type="button"
            className={`header-pill-btn ${openDrawer === "pinned" ? "is-active" : ""}`}
            onClick={() => toggleSideDrawer("pinned")}
          >
            <PinIcon size={13} />
            <span>{t("stream.pinned")}</span>
            <span className="tabular-nums">({pinnedEntries.length})</span>
          </button>

          <div className="header-filter-box">
            <SearchIcon size={13} />
            <input
              type="text"
              className="header-filter-input"
              placeholder={t("stream.filterPlaceholder")}
              value={filterQuery}
              onChange={(e) => setInChannelFilterQuery(e.target.value)}
            />
            {filterQuery && (
              <button
                type="button"
                className="icon-action-btn"
                style={{ width: "18px", height: "18px" }}
                aria-label={t("stream.clearFilter")}
                onClick={() => setInChannelFilterQuery("")}
              >
                <CloseIcon size={11} />
              </button>
            )}
          </div>
        </div>
      </header>

      {activeCategory.isArchived && (
        <div className="archived-channel-banner">
          <span style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
            <ArchiveIcon size={13} />
            <span>
              {t("common.archived")} · #{activeCategory.name}
            </span>
          </span>
          <button
            type="button"
            className="btn-secondary"
            style={{ height: "25px", fontSize: "11.5px" }}
            onClick={() => {
              void unarchiveCategory(activeCategory);
            }}
          >
            <RestoreIcon size={12} />
            <span>{t("sidebar.restoreChannel")}</span>
          </button>
        </div>
      )}

      {activeTopicFilter && (
        <div className="active-filter-bar">
          <span>
            {t("stream.filteringByTopic", { topic: activeTopicFilter })}
          </span>
          <button
            type="button"
            className="composer-mini-btn"
            onClick={() => setActiveTopicFilter(null)}
          >
            {t("stream.clearFilter")}
          </button>
        </div>
      )}

      {streamError && (
        <div
          className="form-error"
          style={{
            margin: "8px 14px 0",
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
          }}
        >
          <span>{streamError}</span>
          <button
            type="button"
            className="icon-action-btn"
            onClick={clearStreamError}
          >
            <CloseIcon size={13} />
          </button>
        </div>
      )}

      <div className="category-body-split">
        <EntryList
          projectId={activeProjectId}
          categoryId={activeCategory.id}
          categoryName={activeCategory.name}
        />

        {openDrawer === "backlinks" && <BacklinksDrawer />}
        {openDrawer === "pinned" && <PinnedEntriesDrawer />}
      </div>

      <EntryComposer
        projectId={activeProjectId}
        categoryId={activeCategory.id}
        categoryName={activeCategory.name}
      />
    </section>
  );
};
