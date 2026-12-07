// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Root of a floating note window (index.html?window=float_note&noteId=<id>). It brings up the
theme and the security state, keeps the note in sync with other windows and saves before the
window closes or loses focus. */

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { SecurityRuntime } from "../components/security/SecurityRuntime";
import { useI18n } from "../i18n";
import { useSecurityStore } from "../stores/useSecurityStore";
import { useThemeStore } from "../stores/useThemeStore";
import type { WorkspaceSyncEvent } from "../types/security";
import { LockClosedIcon } from "../components/icons/LocalIcons";
import { floatNotesClient } from "./floatNotesClient";
import { FloatNoteWindow } from "./FloatNoteWindow";
import { runBeforeCloseHooks } from "./closeHooks";
import { useFloatNoteStore } from "./useFloatNoteStore";
import {
  FLOAT_CLOSE_REQUESTED_EVENT,
  FLOAT_NOTE_CHANGED_EVENT,
  type FloatNoteChangedEvent,
} from "./types";

const GEOMETRY_SAVE_DELAY_MS = 700;
/* Longest wait for the last save before the window closes anyway */
const CLOSE_FLUSH_TIMEOUT_MS = 2500;

function withTimeout<T>(promise: Promise<T>, ms: number, fallback: T): Promise<T> {
  return new Promise((resolve) => {
    const timer = window.setTimeout(() => resolve(fallback), ms);
    promise.then(
      (value) => {
        window.clearTimeout(timer);
        resolve(value);
      },
      () => {
        window.clearTimeout(timer);
        resolve(fallback);
      },
    );
  });
}

export const FloatNoteApp: React.FC = () => {
  const { t } = useI18n();
  const noteId = useMemo(
    () => new URLSearchParams(window.location.search).get("noteId") ?? "",
    [],
  );
  const initializeTheme = useThemeStore((s) => s.initializeTheme);
  const initializeSecurity = useSecurityStore((s) => s.initializeSecurity);
  const refreshSecuritySettings = useSecurityStore((s) => s.refreshSecuritySettings);
  const securitySettings = useSecurityStore((s) => s.securitySettings);
  const initNote = useFloatNoteStore((s) => s.init);
  const reloadNote = useFloatNoteStore((s) => s.reload);
  const handleChanged = useFloatNoteStore((s) => s.handleChanged);
  const flush = useFloatNoteStore((s) => s.flush);

  const [isClosing, setIsClosing] = useState(false);
  const closingRef = useRef(false);

  const isLocked = Boolean(
    securitySettings?.passwordLockEnabled && securitySettings?.isAppLocked,
  );

  useEffect(() => {
    document.documentElement.classList.add("is-float-note-window");
    return () => document.documentElement.classList.remove("is-float-note-window");
  }, []);

  useEffect(() => {
    void initializeTheme();
    void (async () => {
      const sec = await initializeSecurity();
      if (sec && !sec.isAppLocked) {
        await initNote(noteId, getCurrentWindow().label);
      } else {
        useFloatNoteStore.setState({ noteId, windowLabel: getCurrentWindow().label });
      }
    })();
  }, [initializeTheme, initializeSecurity, initNote, noteId]);

  const closeWindow = useCallback(async () => {
    if (closingRef.current) {
      return;
    }
    closingRef.current = true;
    setIsClosing(true);
    await withTimeout(runBeforeCloseHooks(), CLOSE_FLUSH_TIMEOUT_MS, undefined);
    await withTimeout(flush(), CLOSE_FLUSH_TIMEOUT_MS, false);
    try {
      await floatNotesClient.saveWindowGeometry();
    } catch {
      /* The window then opens at its last stored place */
    }
    try {
      await floatNotesClient.closeCurrentWindow();
    } catch {
      void getCurrentWindow().destroy();
    }
  }, [flush]);

  /* Events: other windows of this note, lock state, theme changes, Alt+F4 */
  useEffect(() => {
    let disposed = false;
    const unlisteners: (() => void)[] = [];
    const keep = (fn: () => void) => {
      if (disposed) {
        fn();
      } else {
        unlisteners.push(fn);
      }
    };

    void listen<FloatNoteChangedEvent>(FLOAT_NOTE_CHANGED_EVENT, (ev) => {
      handleChanged(ev.payload);
    }).then(keep);

    void listen("workspace:security_changed", () => {
      void (async () => {
        const wasLocked = Boolean(
          useSecurityStore.getState().securitySettings?.isAppLocked,
        );
        const updated = await refreshSecuritySettings();
        if (updated && !updated.isAppLocked) {
          if (useFloatNoteStore.getState().base === null || wasLocked) {
            await reloadNote();
          }
        }
      })();
    }).then(keep);

    void listen<WorkspaceSyncEvent>("workspace:sync", (ev) => {
      if (ev.payload.scope === "theme") {
        void initializeTheme();
      }
    }).then(keep);

    void getCurrentWindow()
      .listen(FLOAT_CLOSE_REQUESTED_EVENT, () => {
        void closeWindow();
      })
      .then(keep);

    return () => {
      disposed = true;
      for (const fn of unlisteners) {
        fn();
      }
    };
  }, [handleChanged, refreshSecuritySettings, reloadNote, initializeTheme, closeWindow]);

  /* Save at once when the window loses focus; remember where the window is */
  useEffect(() => {
    const onBlur = () => {
      void flush();
    };
    window.addEventListener("blur", onBlur);

    let geometryTimer: number | null = null;
    const scheduleGeometry = () => {
      if (geometryTimer !== null) {
        window.clearTimeout(geometryTimer);
      }
      geometryTimer = window.setTimeout(() => {
        geometryTimer = null;
        if (!closingRef.current) {
          void floatNotesClient.saveWindowGeometry().catch(() => {
            /* Not critical: only the next opening position */
          });
        }
      }, GEOMETRY_SAVE_DELAY_MS);
    };
    let disposed = false;
    const unlisteners: (() => void)[] = [];
    const keep = (fn: () => void) => {
      if (disposed) {
        fn();
      } else {
        unlisteners.push(fn);
      }
    };
    const win = getCurrentWindow();
    void win.onMoved(scheduleGeometry).then(keep);
    void win.onResized(scheduleGeometry).then(keep);

    return () => {
      disposed = true;
      window.removeEventListener("blur", onBlur);
      if (geometryTimer !== null) {
        window.clearTimeout(geometryTimer);
      }
      for (const fn of unlisteners) {
        fn();
      }
    };
  }, [flush]);

  /* Keep the native "always on top" state equal to the stored preference (another window of
  this note may have changed it) */
  const isPinned = useFloatNoteStore((s) => s.note?.isPinned);
  useEffect(() => {
    if (isPinned === undefined) {
      return;
    }
    void getCurrentWindow()
      .setAlwaysOnTop(isPinned)
      .catch(() => {
        /* The backend already applied it for the window that changed it */
      });
  }, [isPinned]);

  const handleContextMenu = (e: React.MouseEvent<HTMLElement>) => {
    const target = e.target as HTMLElement | null;
    if (target && target.closest("input, textarea")) {
      return;
    }
    e.preventDefault();
  };

  if (isLocked) {
    return (
      <div className="float-shell is-locked" onContextMenu={handleContextMenu}>
        <div className="float-locked" data-tauri-drag-region>
          <LockClosedIcon size={22} />
          <div className="float-locked-title">{t("float.lockedTitle")}</div>
          <div className="float-locked-desc">{t("float.lockedDesc")}</div>
          <div className="float-locked-actions">
            <button
              type="button"
              className="float-btn is-primary"
              onClick={() => {
                void floatNotesClient.focusMainWindow();
              }}
            >
              {t("float.lockedOpenMain")}
            </button>
            <button
              type="button"
              className="float-btn"
              onClick={() => {
                void closeWindow();
              }}
            >
              {t("float.close")}
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="float-shell-host" onContextMenu={handleContextMenu}>
      <FloatNoteWindow
        isClosing={isClosing}
        onClose={() => {
          void closeWindow();
        }}
      />
      <SecurityRuntime />
    </div>
  );
};
