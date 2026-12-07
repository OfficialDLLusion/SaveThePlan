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
import { useDeleteConfirmStore } from "../../stores/useDeleteConfirmStore";
import { AlertTriangleIcon, CloseIcon, TrashIcon } from "../icons/LocalIcons";

export const ConfirmDeleteModal: React.FC = () => {
  const { t } = useI18n();

  const pendingRequest = useDeleteConfirmStore((s) => s.pendingRequest);
  const isExecuting = useDeleteConfirmStore((s) => s.isExecuting);
  const cancelDeleteConfirm = useDeleteConfirmStore((s) => s.cancelDeleteConfirm);
  const confirmPendingDelete = useDeleteConfirmStore((s) => s.confirmPendingDelete);

  const [muteSessionChecked, setMuteSessionChecked] = useState(false);

  useEffect(() => {
    if (pendingRequest) {
      setMuteSessionChecked(false);
    }
  }, [pendingRequest]);

  if (!pendingRequest) {
    return null;
  }

  const isCritical = pendingRequest.severity === "critical";

  return (
    <div
      className="modal-backdrop"
      style={{ zIndex: 580 }}
      onClick={cancelDeleteConfirm}
    >
      <div
        className={`modal-card delete-confirm-card ${isCritical ? "is-critical" : ""}`}
        style={{ maxWidth: "430px" }}
        role="alertdialog"
        aria-modal="true"
        aria-label={pendingRequest.title}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: "9px" }}>
            <span className="delete-warning-badge">
              <AlertTriangleIcon size={16} />
            </span>
            <h2 className="modal-title">{pendingRequest.title}</h2>
          </div>

          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.cancel")}
            disabled={isExecuting}
            onClick={cancelDeleteConfirm}
          >
            <CloseIcon size={15} />
          </button>
        </div>

        <div className="modal-body" style={{ gap: "12px" }}>
          <div className="delete-target-callout">
            <span className="delete-target-label">
              {t("deleteConfirm.target")}
            </span>
            <span className="delete-target-name">{pendingRequest.targetName}</span>
          </div>

          <p
            style={{
              fontSize: "12.5px",
              lineHeight: 1.5,
              color: "var(--text-secondary)",
            }}
          >
            {pendingRequest.description}
          </p>

          <label className="delete-session-mute-row">
            <input
              type="checkbox"
              checked={muteSessionChecked}
              disabled={isExecuting}
              onChange={(e) => setMuteSessionChecked(e.target.checked)}
            />
            <span>{t("deleteConfirm.muteSession")}</span>
          </label>
        </div>

        <div className="modal-footer">
          <button
            type="button"
            className="btn-secondary"
            disabled={isExecuting}
            onClick={cancelDeleteConfirm}
          >
            {t("common.cancel")}
          </button>

          <button
            type="button"
            className="btn-danger-solid"
            disabled={isExecuting}
            autoFocus
            onClick={() => {
              void confirmPendingDelete(muteSessionChecked);
            }}
          >
            <TrashIcon size={13} />
            <span>
              {isExecuting
                ? t("common.deleting")
                : pendingRequest.confirmLabel ?? t("deleteConfirm.defaultConfirm")}
            </span>
          </button>
        </div>
      </div>
    </div>
  );
};
