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
import { useProjectStore } from "../../stores/useProjectStore";
import { useStreamStore } from "../../stores/useStreamStore";
import { CloseIcon } from "../icons/LocalIcons";

export const BacklinksDrawer: React.FC = () => {
  const { t } = useI18n();

  const backlinks = useStreamStore((s) => s.backlinks);
  const closeSideDrawer = useStreamStore((s) => s.closeSideDrawer);
  const selectCategory = useProjectStore((s) => s.selectCategory);

  return (
    <aside
      className="side-drawer"
      aria-label={t("backlinks.title", { count: backlinks.length })}
    >
      <div className="side-drawer-header">
        <span>{t("backlinks.title", { count: backlinks.length })}</span>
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
        {backlinks.length === 0 ? (
          <p className="form-helper">{t("backlinks.empty")}</p>
        ) : (
          backlinks.map((link) => (
            <button
              key={link.id}
              type="button"
              className="drawer-card is-clickable"
              onClick={() => selectCategory(link.sourceCategoryId)}
            >
              <div
                style={{
                  fontSize: "11.5px",
                  fontWeight: 700,
                  color: "var(--accent)",
                  marginBottom: "4px",
                }}
              >
                {t("backlinks.from", {
                  name: link.sourceCategoryName ?? "",
                })}
              </div>
              <div style={{ fontSize: "12.5px", color: "var(--text-secondary)" }}>
                {link.sourceEntryExcerpt ?? ""}
              </div>
            </button>
          ))
        )}
      </div>
    </aside>
  );
};
