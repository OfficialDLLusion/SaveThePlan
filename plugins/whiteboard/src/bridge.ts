// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Connection to the host window: handshake, debounced saving with at most one save in flight,
// conflict merge, external updates, images and flush (contract, section 4).

import { cloneItems, loadDoc, type BoardDocV1, type BoardItem } from "./doc";
import { mergeItems } from "./merge";
import {
  parseHostMessage,
  type HostToPlugin,
  type PluginImageInfo,
  type PluginLocale,
  type PluginTheme,
  type PluginToHost,
} from "./protocol";

export const SAVE_DELAY_MS = 400;
const RETRY_DELAY_MS = 3000;
const MAX_RETRIES = 3;
export const DOC_MAX_BYTES = 4 * 1024 * 1024;

export type SaveStatus = "saved" | "saving" | "error";

export interface BridgeHandlers {
  init(doc: BoardDocV1, images: PluginImageInfo[], readOnly: boolean, theme: PluginTheme, locale: PluginLocale): void;
  /** Replaces the items (external update or merge result); the camera stays */
  replaceItems(items: BoardItem[]): void;
  getItems(): BoardItem[];
  getView(): { x: number; y: number; zoom: number };
  images(list: PluginImageInfo[]): void;
  imageData(imageId: string, mime: string, data: ArrayBuffer): void;
  imageError(imageId: string): void;
  dropped(imageIds: string[], clientX: number, clientY: number): void;
  theme(theme: PluginTheme): void;
  locale(locale: PluginLocale): void;
  status(status: SaveStatus, message: string | null): void;
}

let counter = 0;
function requestId(prefix: string): string {
  counter += 1;
  return `${prefix}-${Date.now().toString(36)}-${counter}`;
}

export function docBytes(items: BoardItem[], view: BoardDocV1["view"]): number {
  const json = JSON.stringify({ format: "stp-whiteboard", version: 1, items, view });
  return new TextEncoder().encode(json).length;
}

export class Bridge {
  private baseRevision: number | null = null;
  private baseItems: BoardItem[] = [];
  private baseJson = "[]";
  private inFlight: { id: string; json: string; items: BoardItem[] } | null = null;
  private timer: number | null = null;
  private retries = 0;
  private flushWaiting: string[] = [];
  private pickCallbacks = new Map<string, (ids: string[]) => void>();
  private initialized = false;

  constructor(private readonly h: BridgeHandlers) {
    window.addEventListener("message", (event) => {
      if (event.source !== window.parent) {
        return;
      }
      const msg = parseHostMessage(event.data);
      if (!msg) {
        if (typeof event.data === "object" && event.data !== null && (event.data as { stpPlugin?: unknown }).stpPlugin === 1) {
          console.warn("[whiteboard] ignored a malformed host message");
        }
        return;
      }
      this.onMessage(msg);
    });
  }

  start(): void {
    this.post({ stpPlugin: 1, type: "ready", api: 1 });
  }

  private post(msg: PluginToHost): void {
    window.parent.postMessage(msg, "*");
  }

  get isInitialized(): boolean {
    return this.initialized;
  }

  private isDirty(): boolean {
    return JSON.stringify(this.h.getItems()) !== this.baseJson;
  }

  /** Called after every committed user change */
  changed(): void {
    this.retries = 0;
    this.schedule(SAVE_DELAY_MS);
  }

  private schedule(ms: number): void {
    if (this.timer !== null) {
      window.clearTimeout(this.timer);
    }
    this.timer = window.setTimeout(() => {
      this.timer = null;
      this.saveNow();
    }, ms);
  }

  private saveNow(): void {
    if (this.inFlight || !this.initialized) {
      return;
    }
    const items = this.h.getItems();
    const json = JSON.stringify(items);
    if (json === this.baseJson) {
      this.h.status("saved", null);
      this.answerFlushes();
      return;
    }
    const id = requestId("save");
    this.inFlight = { id, json, items: cloneItems(items) };
    this.h.status("saving", null);
    const doc: BoardDocV1 = { format: "stp-whiteboard", version: 1, items, view: this.h.getView() };
    this.post({ stpPlugin: 1, type: "doc:save", requestId: id, doc, baseRevision: this.baseRevision });
    this.answerFlushes();
  }

  private answerFlushes(): void {
    for (const id of this.flushWaiting.splice(0)) {
      this.post({ stpPlugin: 1, type: "flush:done", requestId: id });
    }
  }

  private afterAnswer(): void {
    this.inFlight = null;
    if (this.isDirty()) {
      if (this.flushWaiting.length > 0) {
        this.saveNow();
      } else if (this.timer === null) {
        this.schedule(SAVE_DELAY_MS);
      }
    } else {
      this.h.status("saved", null);
      this.answerFlushes();
    }
  }

  requestImage(imageId: string): void {
    this.post({ stpPlugin: 1, type: "image:get", requestId: requestId("img"), imageId });
  }

  pickImages(callback: (ids: string[]) => void): void {
    const id = requestId("pick");
    this.pickCallbacks.set(id, callback);
    this.post({ stpPlugin: 1, type: "images:pick", requestId: id });
  }

  private onMessage(msg: HostToPlugin): void {
    switch (msg.type) {
      case "init": {
        const doc = loadDoc(msg.doc);
        this.baseRevision = msg.revision;
        this.baseItems = cloneItems(doc.items);
        this.baseJson = JSON.stringify(doc.items);
        this.inFlight = null;
        if (this.timer !== null) {
          window.clearTimeout(this.timer);
          this.timer = null;
        }
        this.initialized = true;
        this.h.init(doc, msg.images, msg.readOnly, msg.theme, msg.locale);
        this.h.status("saved", null);
        break;
      }
      case "doc:saved":
        if (this.inFlight && msg.requestId === this.inFlight.id) {
          this.baseRevision = msg.revision;
          this.baseItems = this.inFlight.items;
          this.baseJson = this.inFlight.json;
          this.retries = 0;
          this.afterAnswer();
        }
        break;
      case "doc:conflict":
        if (this.inFlight && msg.requestId === this.inFlight.id) {
          const remote = loadDoc(msg.doc).items;
          const merged = mergeItems(this.baseItems, this.h.getItems(), remote);
          this.baseItems = cloneItems(remote);
          this.baseJson = JSON.stringify(remote);
          this.baseRevision = msg.revision;
          this.h.replaceItems(merged);
          this.inFlight = null;
          /* Still dirty: save the merged state right away */
          this.saveNow();
        }
        break;
      case "doc:error":
        if (this.inFlight && msg.requestId === this.inFlight.id) {
          this.inFlight = null;
          this.h.status("error", msg.message);
          this.answerFlushes();
          if (this.retries < MAX_RETRIES) {
            this.retries += 1;
            this.schedule(RETRY_DELAY_MS);
          }
        }
        break;
      case "doc:external": {
        if (msg.revision === null || (this.baseRevision !== null && msg.revision <= this.baseRevision)) {
          break;
        }
        if (this.inFlight || this.timer !== null || this.isDirty()) {
          break;
        }
        const doc = loadDoc(msg.doc);
        this.baseRevision = msg.revision;
        this.baseItems = cloneItems(doc.items);
        this.baseJson = JSON.stringify(doc.items);
        this.h.replaceItems(doc.items);
        break;
      }
      case "flush":
        if (this.timer !== null) {
          window.clearTimeout(this.timer);
          this.timer = null;
        }
        this.flushWaiting.push(msg.requestId);
        if (this.inFlight) {
          /* Answered once the save in flight returned and the next one is posted */
          break;
        }
        this.saveNow();
        break;
      case "images:changed":
        this.h.images(msg.images);
        break;
      case "image:data":
        this.h.imageData(msg.imageId, msg.mime, msg.data);
        break;
      case "image:error":
        this.h.imageError(msg.imageId);
        break;
      case "images:pick:result": {
        const cb = this.pickCallbacks.get(msg.requestId);
        if (cb) {
          this.pickCallbacks.delete(msg.requestId);
          cb(msg.imageIds);
        }
        break;
      }
      case "image:dropped":
        this.h.dropped(msg.imageIds, msg.clientX, msg.clientY);
        break;
      case "theme":
        this.h.theme(msg.theme);
        break;
      case "locale":
        this.h.locale(msg.locale);
        break;
    }
  }
}
