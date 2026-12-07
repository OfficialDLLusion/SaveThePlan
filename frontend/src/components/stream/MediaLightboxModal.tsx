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
import { extractErrorMessage, tauriClient } from "../../ipc/tauriClient";
import { useLightboxStore } from "../../stores/useLightboxStore";
import { formatBytesCompact } from "../../utils/mediaClassification";
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  CloseIcon,
  FolderVaultIcon,
  PlayIcon,
} from "../icons/LocalIcons";
import { DismissibleError } from "../shell/DismissibleError";

/* Full screen local media lightbox viewer supporting images and HTML5 videos */

export const MediaLightboxModal: React.FC = () => {
  const { t } = useI18n();

  const isOpen = useLightboxStore((s) => s.isOpen);
  const items = useLightboxStore((s) => s.items);
  const activeIndex = useLightboxStore((s) => s.activeIndex);
  const closeLightbox = useLightboxStore((s) => s.closeLightbox);
  const stepLightbox = useLightboxStore((s) => s.stepLightbox);
  const selectLightboxIndex = useLightboxStore((s) => s.selectLightboxIndex);

  /* Shown inside the viewer, because the stream error banner sits behind this overlay */
  const [revealError, setRevealError] = useState<string | null>(null);

  useEffect(() => {
    setRevealError(null);
  }, [isOpen, items, activeIndex]);

  useEffect(() => {
    if (!isOpen) {
      return;
    }
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        closeLightbox();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        stepLightbox(-1);
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        stepLightbox(1);
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [isOpen, closeLightbox, stepLightbox]);

  if (!isOpen || items.length === 0) {
    return null;
  }

  const current = items[activeIndex] ?? items[0];

  const handleReveal = async (filePath: string) => {
    setRevealError(null);
    try {
      await tauriClient.revealVaultFileInExplorer(filePath);
    } catch (err) {
      setRevealError(extractErrorMessage(err));
    }
  };

  return (
    <div
      className="media-lightbox-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label={current.fileName}
      onClick={closeLightbox}
      onContextMenu={(e) => e.preventDefault()}
    >
      <header
        className="media-lightbox-topbar"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="media-lightbox-meta">
          <span className="media-lightbox-filename">{current.fileName}</span>
          {current.byteSize !== null && (
            <span className="media-lightbox-size tabular-nums">
              {formatBytesCompact(current.byteSize)}
            </span>
          )}
          {items.length > 1 && (
            <span className="media-lightbox-counter tabular-nums">
              {activeIndex + 1} / {items.length}
            </span>
          )}
        </div>

        <div className="media-lightbox-actions">
          {current.vaultPath && (
            <button
              type="button"
              className="btn-secondary"
              onClick={() => {
                if (current.vaultPath) {
                  void handleReveal(current.vaultPath);
                }
              }}
            >
              <FolderVaultIcon size={14} />
              <span>{t("lightbox.revealInExplorer")}</span>
            </button>
          )}

          <button
            type="button"
            className="icon-action-btn"
            style={{ width: "30px", height: "30px" }}
            aria-label={t("lightbox.closeViewer")}
            onClick={closeLightbox}
          >
            <CloseIcon size={16} />
          </button>
        </div>
      </header>

      {revealError && (
        <DismissibleError
          message={revealError}
          onDismiss={() => setRevealError(null)}
          style={{ margin: "8px 16px 0", flexShrink: 0 }}
        />
      )}

      <div
        className="media-lightbox-stage"
        onClick={(e) => {
          if (e.target === e.currentTarget) {
            closeLightbox();
          }
        }}
      >
        {items.length > 1 && (
          <button
            type="button"
            className="media-lightbox-nav is-prev"
            aria-label={t("lightbox.prevMedia")}
            onClick={(e) => {
              e.stopPropagation();
              stepLightbox(-1);
            }}
          >
            <ArrowLeftIcon size={18} />
          </button>
        )}

        {current.kind === "video" ? (
          <video
            key={current.url}
            src={current.url}
            className="media-lightbox-video"
            controls
            autoPlay
            playsInline
            onClick={(e) => e.stopPropagation()}
          />
        ) : (
          <img
            key={current.url}
            src={current.url}
            alt={current.fileName}
            className="media-lightbox-img"
            onClick={(e) => e.stopPropagation()}
          />
        )}

        {items.length > 1 && (
          <button
            type="button"
            className="media-lightbox-nav is-next"
            aria-label={t("lightbox.nextMedia")}
            onClick={(e) => {
              e.stopPropagation();
              stepLightbox(1);
            }}
          >
            <ArrowRightIcon size={18} />
          </button>
        )}
      </div>

      {items.length > 1 && (
        <footer
          className="media-lightbox-strip"
          onClick={(e) => e.stopPropagation()}
        >
          {items.map((item, idx) => (
            <button
              key={item.id}
              type="button"
              className={`media-strip-thumb ${idx === activeIndex ? "is-active" : ""}`}
              title={item.fileName}
              onClick={() => selectLightboxIndex(idx)}
            >
              {item.kind === "image" ? (
                <img src={item.url} alt={item.fileName} />
              ) : (
                <span className="media-strip-video-badge">
                  <PlayIcon size={13} />
                </span>
              )}
            </button>
          ))}
        </footer>
      )}
    </div>
  );
};
