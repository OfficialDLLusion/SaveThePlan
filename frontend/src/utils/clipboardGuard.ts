// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { tauriClient } from "../ipc/tauriClient";

/* Copies workspace text and, when clipboard clearing is on, lets the backend empty the
clipboard after the configured delay (only if nothing else was copied in between) */
export async function copyTextWithClipboardGuard(text: string): Promise<void> {
  await navigator.clipboard.writeText(text);
  try {
    await tauriClient.armClipboardClear();
  } catch {
    /* The clipboard then simply keeps its content */
  }
}
