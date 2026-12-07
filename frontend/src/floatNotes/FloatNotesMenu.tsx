// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* "Notes" menu in the title bar of the main window: new floating note, every stored note
(click opens or focuses its window), delete, and the plugin manager. */

import React, { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useI18n } from "../i18n";
import { extractErrorMessage } from "../ipc/tauriClient";
import { PlusIcon, TrashIcon } from "../components/icons/LocalIcons";
import { NoteIcon, PlugIcon } from "./FloatIcons";
import { floatNotesClient } from "./floatNotesClient";
import { PluginManagerModal } from "./PluginManagerModal";
import { FLOAT_NOTE_CHANGED_EVENT, type FloatNoteSummary } from "./types";

export const FloatNotesMenu: React.FC = () => {
  const { t, formatRelativeDateTime } = useI18n();
  const [isOpen, setIsOpen] = useState(false);
  const [notes, setNotes] = useState<FloatNoteSummary[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [isPluginManagerOpen, setIsPluginManagerOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement | null>(null);

  const load = useCallback(async () => {
    try {
      setNotes(await floatNotesClient.listNotes());
      setError(null);
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }, []);

  useEffect(() => {
    if (!isOpen) {
      return;
    }
    void load();
    let disposed = false;
    let unlisten: (() => void) | null = null;
    void listen(FLOAT_NOTE_CHANGED_EVENT, () => {
      void load();
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });
    const onPointerDown = (e: PointerEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setIsOpen(false);
        setConfirmDeleteId(null);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setIsOpen(false);
        setConfirmDeleteId(null);
      }
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKey);
    return () => {
      disposed = true;
      if (unlisten) {
        unlisten();
      }
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [isOpen, load]);

  const openNote = async (noteId: string | null) => {
    try {
      await floatNotesClient.openNote(noteId);
      setIsOpen(false);
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  };

  const deleteNote = async (noteId: string) => {
    setConfirmDeleteId(null);
    try {
      await floatNotesClient.deleteNote(noteId);
      await load();
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  };

  return (
    <div className="float-menu-root" ref={rootRef}>
      <button
        type="button"
        className={`topbar-btn${isOpen ? " is-active" : ""}`}
        title={t("float.menuTooltip")}
        aria-haspopup="menu"
        aria-expanded={isOpen}
        onClick={() => setIsOpen((v) => !v)}
      >
        <NoteIcon size={13} />
        <span>{t("float.menuButton")}</span>
      </button>

      {isOpen && (
        <div className="float-menu-dropdown" role="menu">
          <button
            type="button"
            role="menuitem"
            className="float-menu-new"
            onClick={() => void openNote(null)}
          >
            <PlusIcon size={14} />
            <span>{t("float.menuNew")}</span>
          </button>

          {error && <div className="float-menu-error">{error}</div>}

          <div className="float-menu-list">
            {notes.length === 0 && !error && (
              <div className="float-menu-empty">{t("float.menuEmpty")}</div>
            )}
            {notes.map((n) => (
              <div key={n.id} className="float-menu-note">
                {confirmDeleteId === n.id ? (
                  <div className="float-menu-note-confirm">
                    <span>
                      {t("float.menuDeleteConfirm", { title: n.title || t("float.untitled") })}
                    </span>
                    <div>
                      <button type="button" className="btn-secondary" onClick={() => setConfirmDeleteId(null)}>
                        {t("common.cancel")}
                      </button>
                      <button type="button" className="btn-danger-solid" onClick={() => void deleteNote(n.id)}>
                        {t("common.delete")}
                      </button>
                    </div>
                  </div>
                ) : (
                  <>
                    <button
                      type="button"
                      role="menuitem"
                      className="float-menu-note-main"
                      onClick={() => void openNote(n.id)}
                    >
                      <span className="float-menu-note-title">
                        {n.isOpenNow && <span className="float-menu-open-dot" title={t("float.menuOpenNow")} />}
                        {n.title || t("float.untitled")}
                      </span>
                      <span className="float-menu-note-preview">{n.preview}</span>
                      <span className="float-menu-note-meta">
                        {formatRelativeDateTime(n.updatedAt)}
                        {n.imageCount > 0 && ` · ${t("float.statsImages", { count: n.imageCount })}`}
                      </span>
                    </button>
                    <button
                      type="button"
                      className="float-menu-note-delete"
                      title={t("float.menuDelete")}
                      aria-label={t("float.menuDelete")}
                      onClick={() => setConfirmDeleteId(n.id)}
                    >
                      <TrashIcon size={13} />
                    </button>
                  </>
                )}
              </div>
            ))}
          </div>

          <button
            type="button"
            role="menuitem"
            className="float-menu-plugins"
            onClick={() => {
              setIsOpen(false);
              setIsPluginManagerOpen(true);
            }}
          >
            <PlugIcon size={14} />
            <span>{t("float.menuPlugins")}</span>
          </button>
        </div>
      )}

      {isPluginManagerOpen && (
        <PluginManagerModal onClose={() => setIsPluginManagerOpen(false)} />
      )}
    </div>
  );
};
