// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Host side of a plugin view: the sandboxed iframe and the message bridge of plugin API v1.
The plugin document is stored per note, plugin and view; the host only checks its size. */

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useI18n } from "../i18n";
import { extractErrorMessage } from "../ipc/tauriClient";
import { useThemeStore } from "../stores/useThemeStore";
import { registerBeforeCloseHook } from "./closeHooks";
import { floatNotesClient } from "./floatNotesClient";
import {
  PLUGIN_DOC_MAX_BYTES,
  parsePluginMessage,
  readPluginTheme,
  type HostToPlugin,
  type PluginImageInfo,
} from "./pluginProtocol";
import { useFloatNoteStore } from "./useFloatNoteStore";
import {
  FLOAT_PLUGIN_DOC_CHANGED_EVENT,
  type FloatNoteImage,
  type FloatPluginDocChangedEvent,
} from "./types";

const FLUSH_TIMEOUT_MS = 2000;

export interface PluginDropHandler {
  (imageIds: string[], clientX: number, clientY: number): void;
}

interface PluginViewProps {
  pluginId: string;
  viewId: string;
  entry: string;
  /* The window hands dropped images to the plugin through this slot */
  dropHandlerRef: React.MutableRefObject<PluginDropHandler | null>;
}

function toPluginImages(images: FloatNoteImage[]): PluginImageInfo[] {
  return images.map((img) => ({
    id: img.id,
    name: img.name,
    mime: img.mime,
    byteSize: img.byteSize,
    width: img.width,
    height: img.height,
  }));
}

function parseDoc(json: string | null | undefined): unknown | null {
  if (!json) {
    return null;
  }
  try {
    return JSON.parse(json) as unknown;
  } catch {
    return null;
  }
}

let requestCounter = 0;
function nextRequestId(): string {
  requestCounter += 1;
  return `host-${Date.now().toString(36)}-${requestCounter}`;
}

export const PluginView: React.FC<PluginViewProps> = ({
  pluginId,
  viewId,
  entry,
  dropHandlerRef,
}) => {
  const { t, locale } = useI18n();
  const noteId = useFloatNoteStore((s) => s.noteId);
  const windowLabel = useFloatNoteStore((s) => s.windowLabel);
  const images = useFloatNoteStore((s) => s.note?.images);
  const pickImages = useFloatNoteStore((s) => s.pickImages);
  const themeSettings = useThemeStore((s) => s.settings);
  const themePresets = useThemeStore((s) => s.presets);

  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const readyRef = useRef(false);
  const revisionRef = useRef<number | null>(null);
  const savesInFlight = useRef(new Set<Promise<void>>());
  const flushWaiters = useRef(new Map<string, () => void>());
  const [isReady, setIsReady] = useState(false);
  const [bridgeError, setBridgeError] = useState<string | null>(null);

  const src = useMemo(() => {
    const scheme = window.location.protocol === "https:" ? "https" : "http";
    const params = new URLSearchParams({ view: viewId, lang: locale });
    return `${scheme}://stpplugin.localhost/${encodeURIComponent(pluginId)}/${entry
      .split("/")
      .map(encodeURIComponent)
      .join("/")}?${params.toString()}`;
    /* Deliberately without the language: it is sent as a message, a reload would lose the view */
  }, [pluginId, viewId, entry]);

  const post = useCallback((message: HostToPlugin, transfer?: Transferable[]) => {
    const target = iframeRef.current?.contentWindow;
    if (target) {
      /* An opaque origin cannot be named as target, see the contract, section 4 */
      target.postMessage(message, "*", transfer ?? []);
    }
  }, []);

  const sendInit = useCallback(async () => {
    if (!noteId) {
      return;
    }
    try {
      const stored = await floatNotesClient.getPluginDoc(noteId, pluginId, viewId);
      revisionRef.current = stored?.revision ?? null;
      const currentImages = useFloatNoteStore.getState().note?.images ?? [];
      post({
        stpPlugin: 1,
        type: "init",
        api: 1,
        viewId,
        locale,
        theme: readPluginTheme(),
        doc: parseDoc(stored?.docJson),
        revision: stored?.revision ?? null,
        images: toPluginImages(currentImages),
        readOnly: false,
      });
      setBridgeError(null);
    } catch (err) {
      setBridgeError(extractErrorMessage(err));
    }
  }, [noteId, pluginId, viewId, locale, post]);

  /* Messages from the plugin */
  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const frame = iframeRef.current?.contentWindow;
      if (!frame || event.source !== frame) {
        return;
      }
      const message = parsePluginMessage(event.data);
      if (!message || !noteId) {
        return;
      }
      switch (message.type) {
        case "ready":
          readyRef.current = true;
          setIsReady(true);
          void sendInit();
          break;
        case "doc:save": {
          const { requestId } = message;
          let docJson: string;
          try {
            docJson = JSON.stringify(message.doc) ?? "null";
          } catch {
            post({ stpPlugin: 1, type: "doc:error", requestId, message: t("float.pluginDocInvalid") });
            break;
          }
          if (new TextEncoder().encode(docJson).length > PLUGIN_DOC_MAX_BYTES) {
            post({ stpPlugin: 1, type: "doc:error", requestId, message: t("float.pluginDocTooLarge") });
            break;
          }
          const save = (async () => {
            try {
              const outcome = await floatNotesClient.savePluginDoc({
                noteId,
                pluginId,
                viewId,
                docJson,
                baseRevision: message.baseRevision,
              });
              if (outcome.status === "saved") {
                revisionRef.current = outcome.revision;
                post({ stpPlugin: 1, type: "doc:saved", requestId, revision: outcome.revision });
              } else {
                revisionRef.current = outcome.doc?.revision ?? null;
                post({
                  stpPlugin: 1,
                  type: "doc:conflict",
                  requestId,
                  doc: parseDoc(outcome.doc?.docJson),
                  revision: outcome.doc?.revision ?? null,
                });
              }
            } catch (err) {
              post({ stpPlugin: 1, type: "doc:error", requestId, message: extractErrorMessage(err) });
            }
          })();
          savesInFlight.current.add(save);
          void save.finally(() => savesInFlight.current.delete(save));
          break;
        }
        case "image:get": {
          const { requestId, imageId } = message;
          const info = useFloatNoteStore.getState().note?.images.find((img) => img.id === imageId);
          if (!info) {
            post({ stpPlugin: 1, type: "image:error", requestId, imageId, message: t("float.pluginImageMissing") });
            break;
          }
          void floatNotesClient
            .readImageBytes(noteId, imageId)
            .then((data) => {
              post(
                { stpPlugin: 1, type: "image:data", requestId, imageId, mime: info.mime, data },
                [data],
              );
            })
            .catch((err: unknown) => {
              post({ stpPlugin: 1, type: "image:error", requestId, imageId, message: extractErrorMessage(err) });
            });
          break;
        }
        case "images:pick": {
          const { requestId } = message;
          void pickImages(t("float.pickImagesTitle")).then((added) => {
            post({
              stpPlugin: 1,
              type: "images:pick:result",
              requestId,
              imageIds: added.map((img) => img.id),
            });
          });
          break;
        }
        case "flush:done": {
          const resolve = flushWaiters.current.get(message.requestId);
          if (resolve) {
            flushWaiters.current.delete(message.requestId);
            resolve();
          }
          break;
        }
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [noteId, pluginId, viewId, post, sendInit, pickImages, t]);

  /* Asks the plugin to save now and waits for that save (window closes or loses focus) */
  const flushPlugin = useCallback(async () => {
    if (!readyRef.current) {
      return;
    }
    const requestId = nextRequestId();
    const done = new Promise<void>((resolve) => {
      flushWaiters.current.set(requestId, resolve);
      window.setTimeout(() => {
        flushWaiters.current.delete(requestId);
        resolve();
      }, FLUSH_TIMEOUT_MS);
    });
    post({ stpPlugin: 1, type: "flush", requestId });
    await done;
    /* The save the plugin posted right before flush:done is now registered */
    await Promise.all([...savesInFlight.current]);
  }, [post]);

  useEffect(() => registerBeforeCloseHook(flushPlugin), [flushPlugin]);

  useEffect(() => {
    const onBlur = () => {
      void flushPlugin();
    };
    window.addEventListener("blur", onBlur);
    return () => window.removeEventListener("blur", onBlur);
  }, [flushPlugin]);

  /* Another window of this note saved this plugin document */
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    void listen<FloatPluginDocChangedEvent>(FLOAT_PLUGIN_DOC_CHANGED_EVENT, (ev) => {
      const p = ev.payload;
      if (
        p.noteId !== noteId ||
        p.pluginId !== pluginId ||
        p.viewId !== viewId ||
        p.sourceLabel === windowLabel ||
        !readyRef.current ||
        !noteId
      ) {
        return;
      }
      void floatNotesClient
        .getPluginDoc(noteId, pluginId, viewId)
        .then((stored) => {
          post({
            stpPlugin: 1,
            type: "doc:external",
            doc: parseDoc(stored?.docJson),
            revision: stored?.revision ?? null,
          });
        })
        .catch(() => {
          /* The plugin then merges on its next save */
        });
    }).then((fn) => {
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
  }, [noteId, pluginId, viewId, windowLabel, post]);

  /* Image list, theme and language updates */
  const imagesKey = useMemo(() => JSON.stringify(toPluginImages(images ?? [])), [images]);
  const lastImagesKey = useRef(imagesKey);
  useEffect(() => {
    if (!isReady || lastImagesKey.current === imagesKey) {
      return;
    }
    lastImagesKey.current = imagesKey;
    post({ stpPlugin: 1, type: "images:changed", images: toPluginImages(images ?? []) });
  }, [isReady, imagesKey, images, post]);

  useEffect(() => {
    if (isReady) {
      /* Wait one frame so the theme variables of the new settings are applied */
      const frame = window.requestAnimationFrame(() => {
        post({ stpPlugin: 1, type: "theme", theme: readPluginTheme() });
      });
      return () => window.cancelAnimationFrame(frame);
    }
    return undefined;
  }, [isReady, themeSettings, themePresets, post]);

  useEffect(() => {
    if (isReady) {
      post({ stpPlugin: 1, type: "locale", locale });
    }
  }, [isReady, locale, post]);

  useEffect(() => {
    dropHandlerRef.current = (imageIds, clientX, clientY) => {
      const rect = iframeRef.current?.getBoundingClientRect();
      if (!rect || !readyRef.current) {
        return;
      }
      post({
        stpPlugin: 1,
        type: "image:dropped",
        imageIds,
        clientX: Math.max(0, Math.min(rect.width, clientX - rect.left)),
        clientY: Math.max(0, Math.min(rect.height, clientY - rect.top)),
      });
    };
    return () => {
      dropHandlerRef.current = null;
    };
  }, [dropHandlerRef, post]);

  return (
    <div className="float-plugin">
      <iframe
        ref={iframeRef}
        className="float-plugin-frame"
        title={pluginId}
        src={src}
        sandbox="allow-scripts"
        referrerPolicy="no-referrer"
      />
      {!isReady && <div className="float-plugin-loading">{t("float.pluginLoading")}</div>}
      {bridgeError && <div className="float-plugin-error">{bridgeError}</div>}
    </div>
  );
};
