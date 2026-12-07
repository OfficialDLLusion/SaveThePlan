// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { getCurrentWebview } from "@tauri-apps/api/webview";

export const MIN_UI_ZOOM = 0.7;
export const MAX_UI_ZOOM = 1.6;
export const UI_ZOOM_STEP = 0.1;
export const DEFAULT_UI_ZOOM = 1.0;
export const UI_ZOOM_STORAGE_KEY = "savetheplan.uiZoom";

let currentUiZoom = DEFAULT_UI_ZOOM;

function clampZoom(value: number): number {
  const clamped = Math.min(MAX_UI_ZOOM, Math.max(MIN_UI_ZOOM, value));
  return Math.round(clamped * 100) / 100;
}

function readPersistedZoom(): number {
  try {
    const raw = window.localStorage.getItem(UI_ZOOM_STORAGE_KEY);
    if (!raw) {
      return DEFAULT_UI_ZOOM;
    }
    const parsed = Number.parseFloat(raw);
    if (!Number.isFinite(parsed)) {
      return DEFAULT_UI_ZOOM;
    }
    return clampZoom(parsed);
  } catch {
    return DEFAULT_UI_ZOOM;
  }
}

function persistZoom(factor: number): void {
  try {
    window.localStorage.setItem(UI_ZOOM_STORAGE_KEY, String(factor));
  } catch {
    /* Ignore storage errors in restricted contexts */
  }
}

export function getUiZoom(): number {
  return currentUiZoom;
}

export async function applyUiZoom(factor: number): Promise<number> {
  const clamped = clampZoom(factor);
  currentUiZoom = clamped;
  persistZoom(clamped);

  if (typeof document !== "undefined") {
    const root = document.documentElement;
    root.dataset.uiZoom = String(clamped);
    root.style.setProperty("--ui-zoom", String(clamped));
  }

  const isE2EMock = typeof window !== "undefined" && "__E2E_TAURI__" in window;
  if (!isE2EMock) {
    try {
      await getCurrentWebview().setZoom(clamped);
      if (typeof document !== "undefined") {
        document.documentElement.style.zoom = "";
      }
      return clamped;
    } catch {
      /* Fall back to CSS zoom outside real Tauri WebView */
    }
  }

  if (typeof document !== "undefined") {
    document.documentElement.style.zoom = String(clamped);
  }
  return clamped;
}

export async function stepUiZoom(deltaSteps: number): Promise<number> {
  return applyUiZoom(currentUiZoom + deltaSteps * UI_ZOOM_STEP);
}

export async function resetUiZoom(): Promise<number> {
  return applyUiZoom(DEFAULT_UI_ZOOM);
}

export function initUiZoom(): void {
  const initial = readPersistedZoom();
  void applyUiZoom(initial);
}
