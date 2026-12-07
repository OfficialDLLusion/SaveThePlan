// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Work that has to finish before a floating note window closes, such as the last save of a
plugin view. Each hook resolves when its work is done. */

type CloseHook = () => Promise<void>;

const hooks = new Set<CloseHook>();

export function registerBeforeCloseHook(hook: CloseHook): () => void {
  hooks.add(hook);
  return () => {
    hooks.delete(hook);
  };
}

export async function runBeforeCloseHooks(): Promise<void> {
  await Promise.all(
    [...hooks].map((hook) =>
      hook().catch(() => {
        /* A failing hook must not keep the window open */
      }),
    ),
  );
}
