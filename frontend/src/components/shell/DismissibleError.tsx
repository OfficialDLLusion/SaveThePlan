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
import { CloseIcon } from "../icons/LocalIcons";

/* Dismissible error banner for backend refusals, for example a delete blocked by a file in use */

interface DismissibleErrorProps {
  message: string;
  onDismiss: () => void;
  style?: React.CSSProperties;
}

export const DismissibleError: React.FC<DismissibleErrorProps> = ({
  message,
  onDismiss,
  style,
}) => {
  const { t } = useI18n();

  return (
    <div
      className="form-error dismissible-error"
      role="alert"
      style={style}
      onClick={(e) => e.stopPropagation()}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      <span>{message}</span>
      <button
        type="button"
        className="icon-action-btn"
        aria-label={t("common.dismissError")}
        onClick={onDismiss}
      >
        <CloseIcon size={13} />
      </button>
    </div>
  );
};
