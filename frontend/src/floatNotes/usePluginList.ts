// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Installed plugins, kept current while plugins are installed or removed in any window */

import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { extractErrorMessage } from "../ipc/tauriClient";
import { floatNotesClient } from "./floatNotesClient";
import { FLOAT_PLUGINS_CHANGED_EVENT, type PluginInfo, type PluginManifest } from "./types";

export function usePluginList(enabled: boolean): {
  plugins: PluginInfo[];
  loaded: boolean;
  error: string | null;
  reload: () => void;
} {
  const [plugins, setPlugins] = useState<PluginInfo[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [tick, setTick] = useState(0);

  useEffect(() => {
    if (!enabled) {
      return;
    }
    let cancelled = false;
    floatNotesClient
      .listPlugins()
      .then((list) => {
        if (!cancelled) {
          setPlugins(list);
          setError(null);
          setLoaded(true);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(extractErrorMessage(err));
          setLoaded(true);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [enabled, tick]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    void listen(FLOAT_PLUGINS_CHANGED_EVENT, () => setTick((n) => n + 1)).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });
    return () => {
      disposed = true;
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  return { plugins, loaded, error, reload: () => setTick((n) => n + 1) };
}

export function localizedText(map: Record<string, string>, locale: string): string {
  return map[locale] ?? map.en ?? Object.values(map)[0] ?? "";
}

export function findPluginView(
  plugins: PluginInfo[],
  pluginId: string,
  viewId: string,
): { manifest: PluginManifest; viewIndex: number } | null {
  const plugin = plugins.find((p) => p.manifest.id === pluginId);
  if (!plugin) {
    return null;
  }
  const viewIndex = plugin.manifest.floatNoteViews.findIndex((v) => v.id === viewId);
  return viewIndex >= 0 ? { manifest: plugin.manifest, viewIndex } : null;
}
