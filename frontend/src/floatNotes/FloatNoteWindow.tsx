// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* The frame of a floating note window: title bar (drag area, view switch, transparency, pin,
duplicate, menu, minimize, close), the active view, the status bar and the drop overlay.
Transparency only affects the window's backgrounds; text and images stay fully visible. */

import React, { useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  CloseIcon,
  MinimizeWindowIcon,
  MoreHorizontalIcon,
  PinIcon,
} from "../components/icons/LocalIcons";
import { LOCALE_OPTIONS, useI18n } from "../i18n";
import { toLocalAssetUrl } from "../ipc/tauriClient";
import { CanvasView } from "./CanvasView";
import {
  CanvasIcon,
  DuplicateIcon,
  NoteIcon,
  OpacityIcon,
  PluginViewGlyph,
  WorkbenchIcon,
} from "./FloatIcons";
import { floatNotesClient } from "./floatNotesClient";
import { countWords } from "./NoteTextEditor";
import { PluginView, type PluginDropHandler } from "./PluginView";
import { findPluginView, localizedText, usePluginList } from "./usePluginList";
import { useFloatNoteStore } from "./useFloatNoteStore";
import { WorkbenchView } from "./WorkbenchView";
import {
  FLOAT_OPACITY_MAX,
  FLOAT_OPACITY_MIN,
  parsePluginViewMode,
  pluginViewMode,
  type FloatNoteImage,
} from "./types";

/* Pasted images larger than this are refused before they are read (backend limit: 30 MiB) */
const PASTE_IMAGE_MAX_BYTES = 30 * 1024 * 1024;
const IMAGE_FILE_PATTERN = /\.(png|jpe?g|gif|webp|bmp)$/i;

interface FloatNoteWindowProps {
  isClosing: boolean;
  onClose: () => void;
}

export const FloatNoteWindow: React.FC<FloatNoteWindowProps> = ({ isClosing, onClose }) => {
  const { t, locale } = useI18n();
  const note = useFloatNoteStore((s) => s.note);
  const loadError = useFloatNoteStore((s) => s.loadError);
  const title = useFloatNoteStore((s) => s.draft.title);
  const body = useFloatNoteStore((s) => s.draft.body);
  const saveState = useFloatNoteStore((s) => s.saveState);
  const saveError = useFloatNoteStore((s) => s.saveError);
  const mirrorWarning = useFloatNoteStore((s) => s.mirrorWarning);
  const lastSavedAt = useFloatNoteStore((s) => s.lastSavedAt);
  const actionError = useFloatNoteStore((s) => s.actionError);
  const setTitle = useFloatNoteStore((s) => s.setTitle);
  const setPinned = useFloatNoteStore((s) => s.setPinned);
  const setOpacity = useFloatNoteStore((s) => s.setOpacity);
  const setViewMode = useFloatNoteStore((s) => s.setViewMode);
  const reload = useFloatNoteStore((s) => s.reload);
  const addImagesFromPaths = useFloatNoteStore((s) => s.addImagesFromPaths);
  const addImageBytes = useFloatNoteStore((s) => s.addImageBytes);
  const pickImages = useFloatNoteStore((s) => s.pickImages);
  const setActionError = useFloatNoteStore((s) => s.setActionError);

  const { plugins } = usePluginList(note !== null);
  const [isDropHover, setIsDropHover] = useState(false);
  const [openPopover, setOpenPopover] = useState<"opacity" | "menu" | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [lightbox, setLightbox] = useState<FloatNoteImage | null>(null);
  const [now, setNow] = useState(Date.now());
  const pluginDropRef = useRef<PluginDropHandler | null>(null);

  const viewMode = note?.viewMode ?? "workbench";
  const pluginRef = parsePluginViewMode(viewMode);
  const pluginView = pluginRef ? findPluginView(plugins, pluginRef.pluginId, pluginRef.viewId) : null;
  const opacity = note?.opacityPercent ?? 100;

  /* Relative "saved ... ago" text refreshes on its own */
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 5000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    if (!actionError) {
      return;
    }
    const timer = window.setTimeout(() => setActionError(null), 6000);
    return () => window.clearTimeout(timer);
  }, [actionError, setActionError]);

  useEffect(() => {
    document.title = title.trim() || t("float.untitled");
  }, [title, t]);

  /* Files dropped from Explorer become images of this note */
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setIsDropHover(true);
        } else if (payload.type === "leave") {
          setIsDropHover(false);
        } else if (payload.type === "drop") {
          setIsDropHover(false);
          const paths = payload.paths.filter((p) => IMAGE_FILE_PATTERN.test(p.trim()));
          if (paths.length === 0) {
            if (payload.paths.length > 0) {
              setActionError(t("float.dropOnlyImages"));
            }
            return;
          }
          const scale = window.devicePixelRatio || 1;
          const clientX = payload.position.x / scale;
          const clientY = payload.position.y / scale;
          void addImagesFromPaths(paths).then((added) => {
            if (added.length > 0 && pluginDropRef.current) {
              pluginDropRef.current(
                added.map((img) => img.id),
                clientX,
                clientY,
              );
            }
          });
        }
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {
        /* Outside the Tauri webview */
      });
    return () => {
      disposed = true;
      if (unlisten) {
        unlisten();
      }
    };
  }, [addImagesFromPaths, setActionError, t]);

  /* Pasted images are stored with the note; pasted text goes into the text as usual */
  const handlePaste = (e: React.ClipboardEvent<HTMLElement>) => {
    const files = Array.from(e.clipboardData.files).filter((f) => f.type.startsWith("image/"));
    if (files.length === 0) {
      return;
    }
    e.preventDefault();
    void (async () => {
      for (const file of files) {
        if (file.size > PASTE_IMAGE_MAX_BYTES) {
          setActionError(t("float.imageTooLarge"));
          continue;
        }
        const bytes = new Uint8Array(await file.arrayBuffer());
        const ext = file.type.split("/")[1]?.replace("jpeg", "jpg") ?? "png";
        const name = file.name && file.name !== "image.png" ? file.name : `${t("float.pastedImageName")}.${ext}`;
        await addImageBytes(name, bytes);
      }
    })();
  };

  const handlePick = () => {
    void pickImages(t("float.pickImagesTitle"));
  };

  const savedText = useMemo(() => {
    if (saveState === "saving") {
      return t("float.statusSaving");
    }
    if (saveState === "pending") {
      return t("float.statusPending");
    }
    if (saveState === "error") {
      return t("float.statusError");
    }
    if (lastSavedAt === null) {
      return t("float.statusSaved");
    }
    const seconds = Math.max(0, Math.round((now - lastSavedAt) / 1000));
    const intl = LOCALE_OPTIONS.find((o) => o.code === locale)?.intlLocale ?? "en-US";
    const rtf = new Intl.RelativeTimeFormat(intl, { numeric: "auto", style: "short" });
    const ago =
      seconds < 60
        ? rtf.format(-Math.max(seconds, 1), "second")
        : seconds < 3600
          ? rtf.format(-Math.round(seconds / 60), "minute")
          : rtf.format(-Math.round(seconds / 3600), "hour");
    return t("float.statusSavedAgo", { time: ago });
  }, [saveState, lastSavedAt, now, locale, t]);

  const shellStyle = {
    "--float-alpha": String(opacity / 100),
  } as React.CSSProperties;

  const views: { mode: string; label: string; icon: React.ReactNode }[] = [
    { mode: "workbench", label: t("float.viewWorkbench"), icon: <WorkbenchIcon size={13} /> },
    { mode: "canvas", label: t("float.viewCanvas"), icon: <CanvasIcon size={13} /> },
    ...plugins.flatMap((p) =>
      p.manifest.floatNoteViews.map((v) => ({
        mode: pluginViewMode({ pluginId: p.manifest.id, viewId: v.id }),
        label: localizedText(v.title, locale),
        icon: <PluginViewGlyph icon={v.icon} size={13} />,
      })),
    ),
  ];

  const closePopovers = () => {
    setOpenPopover(null);
    setConfirmDelete(false);
  };

  let content: React.ReactNode;
  if (loadError && !note) {
    content = (
      <div className="float-message">
        <div>{t("float.loadFailed", { message: loadError })}</div>
        <button type="button" className="float-btn" onClick={() => void reload()}>
          {t("float.retry")}
        </button>
      </div>
    );
  } else if (!note) {
    content = <div className="float-message is-muted">{t("float.loading")}</div>;
  } else if (pluginRef) {
    content = pluginView ? (
      <PluginView
        key={viewMode}
        pluginId={pluginRef.pluginId}
        viewId={pluginRef.viewId}
        entry={pluginView.manifest.entry}
        dropHandlerRef={pluginDropRef}
      />
    ) : (
      <div className="float-message">
        <div>{t("float.pluginMissing")}</div>
        <button type="button" className="float-btn" onClick={() => void setViewMode("workbench")}>
          {t("float.viewWorkbench")}
        </button>
      </div>
    );
  } else if (viewMode === "canvas") {
    content = <CanvasView onPaste={handlePaste} onShowImage={setLightbox} />;
  } else {
    content = (
      <WorkbenchView onPaste={handlePaste} onPickImages={handlePick} onShowImage={setLightbox} />
    );
  }

  const statusTone =
    saveState === "error" ? " is-error" : mirrorWarning ? " is-warning" : "";

  return (
    <div
      className={`float-shell${note?.isPinned ? " is-pinned" : ""}${opacity < 70 ? " is-see-through" : ""}`}
      style={shellStyle}
      onPointerDown={(e) => {
        if (openPopover && !(e.target as HTMLElement).closest(".float-popover, .float-pop-anchor")) {
          closePopovers();
        }
      }}
    >
      <header className="float-titlebar" data-tauri-drag-region>
        <span className="float-title-icon" data-tauri-drag-region>
          <NoteIcon size={14} />
        </span>
        <input
          className="float-title-input"
          value={title}
          placeholder={t("float.untitled")}
          aria-label={t("float.titleLabel")}
          maxLength={200}
          onChange={(e) => setTitle(e.target.value)}
          disabled={!note}
        />
        <div className="float-titlebar-spacer" data-tauri-drag-region />

        <div className="float-view-switch" role="tablist" aria-label={t("float.viewSwitch")}>
          {views.map((v) => (
            <button
              key={v.mode}
              type="button"
              role="tab"
              aria-selected={viewMode === v.mode}
              className={`float-icon-btn${viewMode === v.mode ? " is-active" : ""}`}
              title={v.label}
              aria-label={v.label}
              disabled={!note}
              onClick={() => void setViewMode(v.mode)}
            >
              {v.icon}
            </button>
          ))}
        </div>

        <div className="float-pop-anchor">
          <button
            type="button"
            className={`float-icon-btn${openPopover === "opacity" ? " is-active" : ""}`}
            title={t("float.opacity")}
            aria-label={t("float.opacity")}
            aria-expanded={openPopover === "opacity"}
            disabled={!note}
            onClick={() => setOpenPopover(openPopover === "opacity" ? null : "opacity")}
          >
            <OpacityIcon size={13} />
          </button>
          {openPopover === "opacity" && (
            <div className="float-popover is-opacity" role="dialog" aria-label={t("float.opacity")}>
              <label className="float-opacity-row">
                <span>{t("float.opacity")}</span>
                <strong>{opacity} %</strong>
              </label>
              <input
                type="range"
                min={FLOAT_OPACITY_MIN}
                max={FLOAT_OPACITY_MAX}
                step={5}
                value={opacity}
                aria-label={t("float.opacity")}
                onChange={(e) => void setOpacity(Number(e.target.value), false)}
              />
              <div className="float-opacity-hint">{t("float.opacityHint")}</div>
            </div>
          )}
        </div>

        <button
          type="button"
          className={`float-icon-btn${note?.isPinned ? " is-active" : ""}`}
          title={note?.isPinned ? t("float.unpin") : t("float.pin")}
          aria-label={note?.isPinned ? t("float.unpin") : t("float.pin")}
          aria-pressed={Boolean(note?.isPinned)}
          disabled={!note}
          onClick={() => void setPinned(!note?.isPinned)}
        >
          <PinIcon size={13} />
        </button>

        <div className="float-pop-anchor">
          <button
            type="button"
            className={`float-icon-btn${openPopover === "menu" ? " is-active" : ""}`}
            title={t("float.more")}
            aria-label={t("float.more")}
            aria-expanded={openPopover === "menu"}
            onClick={() => {
              setConfirmDelete(false);
              setOpenPopover(openPopover === "menu" ? null : "menu");
            }}
          >
            <MoreHorizontalIcon size={13} />
          </button>
          {openPopover === "menu" && (
            <div className="float-popover is-menu" role="menu">
              <div className="float-menu-views">
                {views.map((v) => (
                  <button
                    key={v.mode}
                    type="button"
                    role="menuitemradio"
                    aria-checked={viewMode === v.mode}
                    className={`float-menu-item${viewMode === v.mode ? " is-active" : ""}`}
                    disabled={!note}
                    onClick={() => {
                      closePopovers();
                      void setViewMode(v.mode);
                    }}
                  >
                    {v.icon}
                    <span>{v.label}</span>
                  </button>
                ))}
                <div className="float-menu-sep" />
              </div>
              <button
                type="button"
                role="menuitem"
                className="float-menu-item"
                disabled={!note}
                onClick={() => {
                  closePopovers();
                  void floatNotesClient.duplicateCurrentWindow().catch(() => {
                    setActionError(t("float.duplicateFailed"));
                  });
                }}
              >
                <DuplicateIcon size={13} />
                <span>{t("float.duplicate")}</span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="float-menu-item"
                onClick={() => {
                  closePopovers();
                  void floatNotesClient.openNote(null).catch(() => {
                    setActionError(t("float.newNoteFailed"));
                  });
                }}
              >
                <NoteIcon size={13} />
                <span>{t("float.newNote")}</span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="float-menu-item"
                onClick={() => {
                  closePopovers();
                  void floatNotesClient.focusMainWindow();
                }}
              >
                <WorkbenchIcon size={13} />
                <span>{t("float.showMain")}</span>
              </button>
              <div className="float-menu-sep" />
              {confirmDelete ? (
                <div className="float-menu-confirm">
                  <div>{t("float.deleteConfirm")}</div>
                  <div className="float-menu-confirm-actions">
                    <button type="button" className="float-btn" onClick={() => setConfirmDelete(false)}>
                      {t("common.cancel")}
                    </button>
                    <button
                      type="button"
                      className="float-btn is-danger"
                      onClick={() => {
                        const id = note?.id;
                        closePopovers();
                        if (id) {
                          void floatNotesClient.deleteNote(id).catch(() => {
                            setActionError(t("float.deleteFailed"));
                          });
                        }
                      }}
                    >
                      {t("common.delete")}
                    </button>
                  </div>
                </div>
              ) : (
                <button
                  type="button"
                  role="menuitem"
                  className="float-menu-item is-danger"
                  disabled={!note}
                  onClick={() => setConfirmDelete(true)}
                >
                  <CloseIcon size={12} />
                  <span>{t("float.deleteNote")}</span>
                </button>
              )}
            </div>
          )}
        </div>

        <button
          type="button"
          className="float-icon-btn"
          title={t("float.minimize")}
          aria-label={t("float.minimize")}
          onClick={() => void getCurrentWindow().minimize()}
        >
          <MinimizeWindowIcon size={11} />
        </button>
        <button
          type="button"
          className="float-icon-btn is-close"
          title={t("float.close")}
          aria-label={t("float.close")}
          onClick={onClose}
        >
          <CloseIcon size={12} />
        </button>
      </header>

      <main className="float-content">{content}</main>

      {!pluginRef && (
        <footer className="float-status">
          <span
            className={`float-status-save${statusTone}`}
            title={saveError ?? mirrorWarning ?? undefined}
          >
            <span className="float-status-dot" aria-hidden="true" />
            {mirrorWarning && saveState === "saved" ? t("float.statusMirror") : savedText}
          </span>
          <span className="float-status-stats">
            {t("float.statsImages", { count: note?.images.length ?? 0 })} ·{" "}
            {t("float.statsWords", { count: countWords(body) })}
          </span>
        </footer>
      )}

      {isDropHover && (
        <div className="float-drop-overlay" aria-hidden="true">
          <div className="float-drop-card">{t("float.dropTitle")}</div>
        </div>
      )}

      {lightbox && (
        <div className="float-lightbox" role="dialog" onClick={() => setLightbox(null)}>
          <img src={toLocalAssetUrl(lightbox.filePath)} alt={lightbox.name} draggable={false} />
          <div className="float-lightbox-name">{lightbox.name}</div>
        </div>
      )}

      {actionError && (
        <div className="float-toast" role="alert" onClick={() => setActionError(null)}>
          {actionError}
        </div>
      )}

      {isClosing && <div className="float-closing">{t("float.closeSaving")}</div>}
    </div>
  );
};
