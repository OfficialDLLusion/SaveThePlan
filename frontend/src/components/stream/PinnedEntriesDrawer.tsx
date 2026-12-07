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
import { useStreamStore } from "../../stores/useStreamStore";
import { CloseIcon, PinIcon } from "../icons/LocalIcons";

export const PinnedEntriesDrawer: React.FC = () => {
  const { t, formatShortDate } = useI18n();

  const pinnedEntries = useStreamStore((s) => s.pinnedEntries);
  const togglePinEntry = useStreamStore((s) => s.togglePinEntry);
  const closeSideDrawer = useStreamStore((s) => s.closeSideDrawer);
  const requestJumpToEntry = useStreamStore((s) => s.requestJumpToEntry);

  return (
    <aside
      className="side-drawer"
      aria-label={t("pinned.title", { count: pinnedEntries.length })}
    >
      <div className="side-drawer-header">
        <span>{t("pinned.title", { count: pinnedEntries.length })}</span>
        <button
          type="button"
          className="icon-action-btn"
          aria-label={t("common.close")}
          onClick={closeSideDrawer}
        >
          <CloseIcon size={15} />
        </button>
      </div>

      <div className="side-drawer-body">
        {pinnedEntries.length === 0 ? (
          <p className="form-helper">{t("pinned.empty")}</p>
        ) : (
          pinnedEntries.map((entry) => (
            <div
              key={entry.id}
              className="drawer-card is-clickable"
              role="button"
              tabIndex={0}
              title={t("pinned.jumpTooltip")}
              onClick={() => requestJumpToEntry(entry.id)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  requestJumpToEntry(entry.id);
                }
              }}
            >
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  marginBottom: "6px",
                }}
              >
                <span style={{ fontSize: "11px", color: "var(--text-muted)" }}>
                  {formatShortDate(entry.createdAt)}
                </span>
                <button
                  type="button"
                  className="icon-action-btn is-pinned"
                  title={t("entry.unpinEntry")}
                  onClick={(e) => {
                    e.stopPropagation();
                    void togglePinEntry(entry);
                  }}
                >
                  <PinIcon size={13} />
                </button>
              </div>
              <div
                style={{
                  fontSize: "12.5px",
                  color: "var(--text-primary)",
                  whiteSpace: "pre-wrap",
                }}
              >
                {entry.bodyMarkdown}
              </div>
            </div>
          ))
        )}
      </div>
    </aside>
  );
};
