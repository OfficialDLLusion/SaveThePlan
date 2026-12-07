// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useRef, useState } from "react";
import { emit, listen } from "@tauri-apps/api/event";
import { useI18n } from "../../i18n";
import { tauriClient } from "../../ipc/tauriClient";
import { useSecurityStore } from "../../stores/useSecurityStore";
import { EyeOffShieldIcon } from "../icons/LocalIcons";

/* Shared by every SaveThePlan window, so activity in one keeps the other from auto-locking */
const USER_ACTIVITY_EVENT = "workspace:user_activity";
const ACTIVITY_BROADCAST_MS = 20_000;
const IDLE_CHECK_MS = 10_000;
/* The copy event fires before the clipboard is written; the backend reads its sequence after */
const CLIPBOARD_ARM_DELAY_MS = 150;

/* Runtime side of the switchable protections: Privacy Veil, inactivity lock, clipboard clearing */
export const SecurityRuntime: React.FC = () => {
  const { t } = useI18n();
  const settings = useSecurityStore((s) => s.securitySettings);
  const lockForInactivity = useSecurityStore((s) => s.lockForInactivity);

  const veilEnabled = Boolean(settings?.privacyVeilEnabled);
  const autoLockMinutes = settings?.autoLockMinutes ?? 0;
  const clipboardClearSeconds = settings?.clipboardClearSeconds ?? 0;

  const [isVeiled, setIsVeiled] = useState(false);
  const lastActivityRef = useRef(Date.now());

  /* Privacy Veil: cover the workspace while the window is not focused */
  useEffect(() => {
    if (!veilEnabled) {
      setIsVeiled(false);
      return;
    }
    const onBlur = () => setIsVeiled(true);
    const onFocus = () => setIsVeiled(false);
    const onVisibility = () => {
      if (document.visibilityState === "hidden") {
        setIsVeiled(true);
      }
    };
    setIsVeiled(!document.hasFocus());
    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [veilEnabled]);

  /* Inactivity lock: no mouse, keyboard or wheel input in any SaveThePlan window */
  useEffect(() => {
    if (autoLockMinutes <= 0) {
      return;
    }
    let disposed = false;
    let lastBroadcast = 0;
    let unlistenActivity: (() => void) | null = null;
    lastActivityRef.current = Date.now();

    const noteActivity = () => {
      const now = Date.now();
      lastActivityRef.current = now;
      if (now - lastBroadcast > ACTIVITY_BROADCAST_MS) {
        lastBroadcast = now;
        void emit(USER_ACTIVITY_EVENT, now).catch(() => {
          /* The other window then only counts its own input */
        });
      }
    };
    const activityEvents: (keyof WindowEventMap)[] = [
      "mousemove",
      "mousedown",
      "keydown",
      "wheel",
      "touchstart",
    ];
    for (const name of activityEvents) {
      window.addEventListener(name, noteActivity, { passive: true });
    }
    void listen<number>(USER_ACTIVITY_EVENT, () => {
      lastActivityRef.current = Date.now();
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenActivity = fn;
      }
    });

    const timer = window.setInterval(() => {
      if (Date.now() - lastActivityRef.current >= autoLockMinutes * 60_000) {
        lastActivityRef.current = Date.now();
        void lockForInactivity();
      }
    }, IDLE_CHECK_MS);

    return () => {
      disposed = true;
      window.clearInterval(timer);
      for (const name of activityEvents) {
        window.removeEventListener(name, noteActivity);
      }
      if (unlistenActivity) {
        unlistenActivity();
      }
    };
  }, [autoLockMinutes, lockForInactivity]);

  /* Clipboard clearing: text copied or cut inside SaveThePlan is removed after the delay */
  useEffect(() => {
    if (clipboardClearSeconds <= 0) {
      return;
    }
    const onCopy = () => {
      window.setTimeout(() => {
        void tauriClient.armClipboardClear().catch(() => {
          /* The clipboard then simply keeps its content */
        });
      }, CLIPBOARD_ARM_DELAY_MS);
    };
    document.addEventListener("copy", onCopy);
    document.addEventListener("cut", onCopy);
    return () => {
      document.removeEventListener("copy", onCopy);
      document.removeEventListener("cut", onCopy);
    };
  }, [clipboardClearSeconds]);

  if (!isVeiled) {
    return null;
  }

  return (
    <div className="privacy-veil" aria-hidden="true">
      <div className="privacy-veil-card">
        <EyeOffShieldIcon size={22} />
        <div className="privacy-veil-title">{t("veil.title")}</div>
        <div className="privacy-veil-desc">{t("veil.desc")}</div>
      </div>
    </div>
  );
};
