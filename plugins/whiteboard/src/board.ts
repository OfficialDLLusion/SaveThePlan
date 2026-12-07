// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// The whiteboard: rendering, tools, selection, editing, history and the responsive chrome.
// User text is only ever written with textContent / value, never as HTML.

import { DOC_MAX_BYTES, docBytes, type Bridge, type SaveStatus } from "./bridge";
import {
  PALETTE,
  PALETTE_KEYS,
  SHAPES,
  TEXT_MAX,
  MAX_INK_POINTS,
  cloneItems,
  colorCss,
  isBox,
  newId,
  type BoardDocV1,
  type BoardItem,
  type BoxItem,
  type ColorValue,
  type ConnectorEnd,
  type ConnectorItem,
  type PaletteKey,
  type ShapeKind,
  type Side,
} from "./doc";
import {
  arrowHead,
  autoSide,
  connectorPath,
  contains,
  inkBounds,
  inkPath,
  intersects,
  itemBounds,
  rectOf,
  resolveEnds,
  shapePath,
  unionRects,
  type Pt,
  type Rect,
} from "./geom";
import { setLocale, tr, type StringKey } from "./i18n";
import { icon, svgEl } from "./icons";
import type { PluginImageInfo, PluginLocale, PluginTheme } from "./protocol";

type Tool = "select" | "hand" | "sticky" | "text" | "shape" | "connector" | "pen" | "frame";
type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";

type Drag =
  | { kind: "pan"; sx: number; sy: number; vx: number; vy: number }
  | { kind: "move"; start: Pt; ids: string[]; origin: Map<string, BoardItem>; before: string; moved: boolean }
  | { kind: "resize"; id: string; handle: Handle; origin: BoxItem; start: Pt; before: string }
  | { kind: "band"; start: Pt; cur: Pt; base: Set<string> }
  | { kind: "create"; tool: Tool; start: Pt; cur: Pt }
  | { kind: "connect"; from: ConnectorEnd; cur: Pt }
  | { kind: "pen"; points: number[] };

const MIN_ZOOM = 0.1;
const MAX_ZOOM = 4;
const HISTORY_LIMIT = 150;
const IMAGE_MAX_SIDE = 480;
const TEXT_COLORS: ColorValue[] = ["white", "dark", "yellow", "amber", "green", "teal", "blue", "violet", "pink", "gray"];
const HANDLES: Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) {
    e.className = cls;
  }
  return e;
}

function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

/** Largest font size (px) at which the longest word of a sticky still fits on one line, so
 *  words are only broken when even the smallest size cannot hold them. */
function stickyWordLimit(text: string, width: number): number {
  let longest = 0;
  for (const word of text.split(/\s+/)) {
    longest = Math.max(longest, word.length);
  }
  /* 20 px horizontal padding, about 0.6 em per character */
  return longest === 0 ? 40 : Math.max(10, (width - 20) / (longest * 0.6));
}

export class Board {
  private readonly root: HTMLElement;
  private readonly viewport: HTMLDivElement;
  private readonly world: HTMLDivElement;
  private readonly framesLayer: HTMLDivElement;
  private readonly itemsLayer: HTMLDivElement;
  private readonly connLayer: SVGSVGElement;
  private readonly previewLayer: SVGSVGElement;
  private readonly overlay: HTMLDivElement;
  private readonly tools: HTMLDivElement;
  private readonly context: HTMLDivElement;
  private readonly zoomBar: HTMLDivElement;
  private readonly statusEl: HTMLDivElement;
  private readonly emptyEl: HTMLDivElement;
  private readonly loadingEl: HTMLDivElement;
  private readonly toastEl: HTMLDivElement;
  private popover: HTMLDivElement | null = null;

  private items: BoardItem[] = [];
  private byId = new Map<string, BoardItem>();
  private view = { x: 0, y: 0, zoom: 1 };
  private selection = new Set<string>();
  private tool: Tool = "select";
  private lastShape: ShapeKind = "rect";
  private readOnly = false;
  private loaded = false;
  private undoStack: string[] = [];
  private redoStack: string[] = [];
  private clipboard: BoardItem[] | null = null;
  private pasteCount = 0;
  private images: PluginImageInfo[] = [];
  private imageUrls = new Map<string, string>();
  private requestedImages = new Set<string>();
  private failedImages = new Set<string>();
  private editing: { id: string; area: HTMLTextAreaElement; before: string } | null = null;
  private drag: Drag | null = null;
  private spaceDown = false;
  private hoverId: string | null = null;
  private itemEls = new Map<string, { node: HTMLElement; sig: string }>();
  private connEls = new Map<string, { node: SVGGElement; sig: string }>();
  private renderQueued = false;
  private saveStatus: SaveStatus = "saved";
  private size = { w: 800, h: 600 };
  private layoutMode: "wide" | "narrow" = "wide";
  private toastTimer: number | null = null;
  private bridge: Bridge | null = null;

  constructor(root: HTMLElement) {
    this.root = root;
    this.viewport = el("div", "wb-viewport");
    this.world = el("div", "wb-world");
    this.framesLayer = el("div", "wb-layer");
    this.itemsLayer = el("div", "wb-layer");
    this.connLayer = svgEl("svg");
    this.connLayer.setAttribute("class", "wb-svg-layer");
    this.previewLayer = svgEl("svg");
    this.previewLayer.setAttribute("class", "wb-svg-layer is-preview");
    this.world.append(this.framesLayer, this.itemsLayer, this.connLayer, this.previewLayer);
    this.overlay = el("div", "wb-overlay");
    this.viewport.append(this.world, this.overlay);
    this.tools = el("div", "wb-tools");
    this.tools.setAttribute("role", "toolbar");
    this.context = el("div", "wb-context");
    this.context.setAttribute("role", "toolbar");
    this.zoomBar = el("div", "wb-zoom");
    this.zoomBar.setAttribute("role", "toolbar");
    this.statusEl = el("div", "wb-status");
    this.emptyEl = el("div", "wb-empty");
    this.loadingEl = el("div", "wb-loading");
    this.toastEl = el("div", "wb-toast");
    this.toastEl.setAttribute("role", "alert");
    root.append(this.viewport, this.tools, this.context, this.zoomBar, this.statusEl, this.emptyEl, this.loadingEl, this.toastEl);
    this.loadingEl.textContent = tr("loading");
    this.bindEvents();
    new ResizeObserver(() => this.onResize()).observe(root);
    this.onResize();
  }

  setBridge(bridge: Bridge): void {
    this.bridge = bridge;
  }

  /* ---------------------------------------------------------------- host side */

  init(doc: BoardDocV1, images: PluginImageInfo[], readOnly: boolean, theme: PluginTheme, locale: PluginLocale): void {
    this.endEditing(false);
    this.drag = null;
    this.items = doc.items;
    this.reindex();
    this.selection.clear();
    this.undoStack = [];
    this.redoStack = [];
    this.readOnly = readOnly;
    this.setImages(images);
    this.applyTheme(theme);
    setLocale(locale);
    this.loaded = true;
    this.loadingEl.hidden = true;
    if (doc.view) {
      this.view = { ...doc.view };
    } else {
      this.fitToContent(false);
    }
    if (readOnly) {
      this.tool = "select";
    }
    this.rebuildChrome();
    this.requestRender();
  }

  replaceItems(items: BoardItem[]): void {
    const editingId = this.editing?.id ?? null;
    this.items = items;
    this.reindex();
    for (const id of [...this.selection]) {
      if (!this.byId.has(id)) {
        this.selection.delete(id);
      }
    }
    if (editingId && !this.byId.has(editingId)) {
      this.endEditing(false);
    }
    this.requestRender();
  }

  getItems(): BoardItem[] {
    return this.items;
  }

  getView(): { x: number; y: number; zoom: number } {
    return { x: Math.round(this.view.x * 100) / 100, y: Math.round(this.view.y * 100) / 100, zoom: Math.round(this.view.zoom * 1000) / 1000 };
  }

  setImages(list: PluginImageInfo[]): void {
    this.images = list;
    const ids = new Set(list.map((i) => i.id));
    for (const [id, url] of this.imageUrls) {
      if (!ids.has(id)) {
        URL.revokeObjectURL(url);
        this.imageUrls.delete(id);
        this.requestedImages.delete(id);
      }
    }
    this.itemEls.forEach((v) => {
      v.sig = "";
    });
    this.requestRender();
    if (this.popover?.dataset.kind === "image") {
      this.openImagePopover();
    }
  }

  imageData(imageId: string, mime: string, data: ArrayBuffer): void {
    const old = this.imageUrls.get(imageId);
    if (old) {
      URL.revokeObjectURL(old);
    }
    this.imageUrls.set(imageId, URL.createObjectURL(new Blob([data], { type: mime })));
    this.failedImages.delete(imageId);
    this.invalidateImages(imageId);
  }

  imageError(imageId: string): void {
    this.failedImages.add(imageId);
    this.invalidateImages(imageId);
  }

  private invalidateImages(imageId: string): void {
    for (const it of this.items) {
      if (it.kind === "image" && it.imageId === imageId) {
        const entry = this.itemEls.get(it.id);
        if (entry) {
          entry.sig = "";
        }
      }
    }
    this.requestRender();
    if (this.popover?.dataset.kind === "image") {
      this.openImagePopover();
    }
  }

  private imageUrl(imageId: string): string | null {
    const url = this.imageUrls.get(imageId);
    if (url) {
      return url;
    }
    if (!this.requestedImages.has(imageId) && this.images.some((i) => i.id === imageId)) {
      this.requestedImages.add(imageId);
      this.bridge?.requestImage(imageId);
    }
    return null;
  }

  dropped(imageIds: string[], clientX: number, clientY: number): void {
    const vr = this.viewport.getBoundingClientRect();
    const rr = this.root.getBoundingClientRect();
    const p = this.toBoard(clientX + rr.left - vr.left, clientY + rr.top - vr.top);
    this.placeImages(imageIds, p);
  }

  applyTheme(theme: PluginTheme): void {
    const s = this.root.style;
    const c = theme.colors;
    s.setProperty("--wb-bg", c.bg);
    s.setProperty("--wb-surface", c.surface);
    s.setProperty("--wb-raised", c.surfaceRaised);
    s.setProperty("--wb-input", c.input);
    s.setProperty("--wb-border", c.border);
    s.setProperty("--wb-text", c.text);
    s.setProperty("--wb-text2", c.textSecondary);
    s.setProperty("--wb-muted", c.textMuted);
    s.setProperty("--wb-accent", c.accent);
    s.setProperty("--wb-accent-soft", c.accentSoft);
    s.setProperty("--wb-accent-contrast", c.accentContrast);
    s.setProperty("--wb-danger", c.danger);
    s.setProperty("--wb-success", c.success);
    s.setProperty("--wb-warning", c.warning);
    s.setProperty("--wb-font", theme.fontFamily);
    s.setProperty("--wb-radius", `${clamp(theme.radius, 0, 16)}px`);
    this.root.dataset.scheme = theme.scheme;
    this.connEls.forEach((v) => {
      v.sig = "";
    });
    this.itemEls.forEach((v) => {
      v.sig = "";
    });
    this.requestRender();
  }

  setLocale(locale: PluginLocale): void {
    setLocale(locale);
    this.loadingEl.textContent = tr("loading");
    this.rebuildChrome();
    this.requestRender();
  }

  setStatus(status: SaveStatus, message: string | null): void {
    this.saveStatus = status;
    this.statusEl.dataset.state = status;
    this.statusEl.textContent = "";
    const dot = el("span", "wb-status-dot");
    const label = el("span");
    label.textContent = this.readOnly ? tr("readOnly") : status === "saved" ? tr("saved") : status === "saving" ? tr("saving") : tr("saveError");
    this.statusEl.append(dot, label);
    this.statusEl.title = message ?? "";
  }

  /* ---------------------------------------------------------------- camera */

  private onResize(): void {
    const r = this.root.getBoundingClientRect();
    this.size = { w: Math.max(1, r.width), h: Math.max(1, r.height) };
    const mode = r.width >= 560 ? "wide" : "narrow";
    this.root.classList.toggle("wb-wide", mode === "wide");
    this.root.classList.toggle("wb-narrow", mode === "narrow");
    this.root.classList.toggle("wb-tiny", r.width < 300 || r.height < 200);
    if (mode !== this.layoutMode) {
      this.layoutMode = mode;
      this.rebuildChrome();
    }
    this.closePopover();
    this.requestRender();
  }

  private vpSize(): { w: number; h: number } {
    return { w: this.viewport.clientWidth || this.size.w, h: this.viewport.clientHeight || this.size.h };
  }

  /** Viewport pixel -> board coordinates */
  private toBoard(sx: number, sy: number): Pt {
    const { w, h } = this.vpSize();
    return { x: (sx - w / 2) / this.view.zoom + this.view.x, y: (sy - h / 2) / this.view.zoom + this.view.y };
  }

  private toScreen(p: Pt): Pt {
    const { w, h } = this.vpSize();
    return { x: (p.x - this.view.x) * this.view.zoom + w / 2, y: (p.y - this.view.y) * this.view.zoom + h / 2 };
  }

  private eventPoint(e: { clientX: number; clientY: number }): { s: Pt; b: Pt } {
    const r = this.viewport.getBoundingClientRect();
    const s = { x: e.clientX - r.left, y: e.clientY - r.top };
    return { s, b: this.toBoard(s.x, s.y) };
  }

  private zoomAt(newZoom: number, s: Pt): void {
    const z = clamp(newZoom, MIN_ZOOM, MAX_ZOOM);
    const before = this.toBoard(s.x, s.y);
    const { w, h } = this.vpSize();
    this.view = { zoom: z, x: before.x - (s.x - w / 2) / z, y: before.y - (s.y - h / 2) / z };
    this.requestRender();
  }

  private zoomCentre(factor: number): void {
    const { w, h } = this.vpSize();
    this.zoomAt(this.view.zoom * factor, { x: w / 2, y: h / 2 });
  }

  fitToContent(render = true): void {
    const r = unionRects(this.items.map((it) => itemBounds(it, this.byId)));
    const { w, h } = this.vpSize();
    if (!r) {
      this.view = { x: 0, y: 0, zoom: 1 };
    } else {
      const z = clamp(Math.min((w - 80) / Math.max(1, r.w), (h - 80) / Math.max(1, r.h)), MIN_ZOOM, 1.5);
      this.view = { x: r.x + r.w / 2, y: r.y + r.h / 2, zoom: z };
    }
    if (render) {
      this.requestRender();
    }
  }

  /* ---------------------------------------------------------------- model */

  private reindex(): void {
    this.byId = new Map(this.items.map((i) => [i.id, i] as const));
  }

  private snapshot(): string {
    return JSON.stringify(this.items);
  }

  /** Finishes one undo step: `before` is the state before the change. */
  private commit(before: string): void {
    if (before === this.snapshot()) {
      this.requestRender();
      return;
    }
    if (docBytes(this.items, this.getView()) > DOC_MAX_BYTES) {
      this.items = JSON.parse(before) as BoardItem[];
      this.reindex();
      this.toast(tr("tooLarge"));
      this.requestRender();
      return;
    }
    this.undoStack.push(before);
    if (this.undoStack.length > HISTORY_LIMIT) {
      this.undoStack.shift();
    }
    this.redoStack = [];
    this.bridge?.changed();
    this.requestRender();
  }

  private restore(state: string): void {
    this.items = JSON.parse(state) as BoardItem[];
    this.reindex();
    for (const id of [...this.selection]) {
      if (!this.byId.has(id)) {
        this.selection.delete(id);
      }
    }
    this.bridge?.changed();
    this.requestRender();
  }

  undo(): void {
    if (this.readOnly) return;
    this.endEditing(true);
    const prev = this.undoStack.pop();
    if (prev !== undefined) {
      this.redoStack.push(this.snapshot());
      this.restore(prev);
    }
  }

  redo(): void {
    if (this.readOnly) return;
    this.endEditing(true);
    const next = this.redoStack.pop();
    if (next !== undefined) {
      this.undoStack.push(this.snapshot());
      this.restore(next);
    }
  }

  private replaceItem(next: BoardItem): void {
    const idx = this.items.findIndex((i) => i.id === next.id);
    if (idx >= 0) {
      this.items[idx] = next;
      this.byId.set(next.id, next);
    }
  }

  private addItem(item: BoardItem): void {
    this.items.push(item);
    this.byId.set(item.id, item);
  }

  private selectedItems(): BoardItem[] {
    return this.items.filter((i) => this.selection.has(i.id));
  }

  /* ---------------------------------------------------------------- rendering */

  requestRender(): void {
    if (this.renderQueued) {
      return;
    }
    this.renderQueued = true;
    requestAnimationFrame(() => {
      this.renderQueued = false;
      this.render();
    });
  }

  private render(): void {
    const { w, h } = this.vpSize();
    const z = this.view.zoom;
    this.world.style.transform = `translate(${w / 2 - this.view.x * z}px, ${h / 2 - this.view.y * z}px) scale(${z})`;
    /* Dot grid follows the camera, fades out below 40 % zoom */
    const step = 24 * z;
    this.viewport.style.backgroundSize = `${step}px ${step}px`;
    this.viewport.style.backgroundPosition = `${w / 2 - this.view.x * z}px ${h / 2 - this.view.y * z}px`;
    this.viewport.style.setProperty("--wb-grid-alpha", String(z < 0.4 ? Math.max(0, (z - 0.2) / 0.2) : 1));
    this.renderItems();
    this.renderConnectors();
    this.renderOverlay();
    this.renderContext();
    this.renderZoomLabel();
    this.emptyEl.hidden = !this.loaded || this.items.length > 0;
    this.emptyEl.textContent = tr("emptyHint");
    this.root.classList.toggle("is-readonly", this.readOnly);
    this.viewport.dataset.tool = this.spaceDown ? "hand" : this.tool;
  }

  private renderItems(): void {
    const live = new Set<string>();
    const frames: HTMLElement[] = [];
    const others: HTMLElement[] = [];
    for (const it of this.items) {
      if (it.kind === "connector") {
        continue;
      }
      live.add(it.id);
      const url = it.kind === "image" ? this.imageUrl(it.imageId) : null;
      const missing = it.kind === "image" && !this.images.some((i) => i.id === it.imageId);
      const editing = this.editing?.id === it.id;
      const sig = `${JSON.stringify(it)}|${url ?? ""}|${missing}|${editing}|${this.failedImages.has(it.kind === "image" ? it.imageId : "")}`;
      let entry = this.itemEls.get(it.id);
      if (!entry || entry.sig !== sig) {
        const node = this.buildItem(it, url, missing, editing);
        if (entry) {
          entry.node.replaceWith(node);
        }
        entry = { node, sig };
        this.itemEls.set(it.id, entry);
      }
      (it.kind === "frame" ? frames : others).push(entry.node);
    }
    for (const [id, entry] of this.itemEls) {
      if (!live.has(id)) {
        entry.node.remove();
        this.itemEls.delete(id);
      }
    }
    this.syncOrder(this.framesLayer, frames);
    this.syncOrder(this.itemsLayer, others);
  }

  private syncOrder(layer: HTMLElement, nodes: HTMLElement[]): void {
    const current = layer.children;
    let same = current.length === nodes.length;
    for (let i = 0; same && i < nodes.length; i += 1) {
      same = current[i] === nodes[i];
    }
    if (!same) {
      layer.replaceChildren(...nodes);
    }
  }

  private buildItem(it: Exclude<BoardItem, ConnectorItem>, url: string | null, missing: boolean, editing: boolean): HTMLElement {
    const node = el("div", `wb-item is-${it.kind}`);
    node.dataset.id = it.id;
    if (it.locked) {
      node.classList.add("is-locked");
    }
    if (it.kind === "ink") {
      const b = inkBounds(it.points);
      const pad = it.width + 4;
      Object.assign(node.style, { left: `${b.x - pad}px`, top: `${b.y - pad}px`, width: `${b.w + pad * 2}px`, height: `${b.h + pad * 2}px` });
      const svg = svgEl("svg");
      svg.setAttribute("width", String(b.w + pad * 2));
      svg.setAttribute("height", String(b.h + pad * 2));
      const g = svgEl("g");
      g.setAttribute("transform", `translate(${pad - b.x} ${pad - b.y})`);
      const hit = svgEl("path");
      hit.setAttribute("d", inkPath(it.points));
      hit.setAttribute("class", "wb-hit");
      hit.setAttribute("stroke-width", String(Math.max(12, it.width + 8)));
      const p = svgEl("path");
      p.setAttribute("d", inkPath(it.points));
      p.setAttribute("fill", "none");
      p.setAttribute("stroke", colorCss(it.stroke, "#EBEDF2"));
      p.setAttribute("stroke-width", String(it.width));
      p.setAttribute("stroke-linecap", "round");
      p.setAttribute("stroke-linejoin", "round");
      g.append(hit, p);
      svg.append(g);
      node.append(svg);
      return node;
    }
    Object.assign(node.style, { left: `${it.x}px`, top: `${it.y}px`, width: `${it.w}px`, height: `${it.h}px` });
    switch (it.kind) {
      case "sticky": {
        const pal = PALETTE[it.color];
        node.style.background = pal.fill;
        node.style.color = pal.text;
        const t = el("div", "wb-sticky-text");
        t.textContent = it.text;
        node.append(t);
        if (!editing) {
          this.fitStickyText(node, t, it.w, it.h);
        } else {
          t.style.visibility = "hidden";
        }
        break;
      }
      case "text": {
        const t = el("div", "wb-text-body");
        t.textContent = it.text;
        Object.assign(t.style, { color: colorCss(it.color, "#EBEDF2"), fontSize: `${it.size}px`, textAlign: it.align, fontWeight: it.bold ? "700" : "400" });
        if (editing) t.style.visibility = "hidden";
        node.append(t);
        break;
      }
      case "shape": {
        const svg = svgEl("svg");
        svg.setAttribute("width", String(it.w));
        svg.setAttribute("height", String(it.h));
        const p = svgEl("path");
        p.setAttribute("d", shapePath(it.shape, it.w, it.h, Math.max(1, it.strokeWidth / 2)));
        p.setAttribute("fill", colorCss(it.fill, "transparent"));
        p.setAttribute("stroke", it.strokeWidth > 0 ? colorCss(it.stroke, "#858B98") : "none");
        p.setAttribute("stroke-width", String(it.strokeWidth));
        svg.append(p);
        const t = el("div", "wb-shape-text");
        t.textContent = it.text;
        t.style.color = it.fill !== "none" && it.fill in PALETTE ? PALETTE[it.fill as PaletteKey].text : "var(--wb-text)";
        if (editing) t.style.visibility = "hidden";
        node.append(svg, t);
        break;
      }
      case "image": {
        if (url && !missing) {
          const img = el("img");
          img.src = url;
          img.alt = "";
          img.draggable = false;
          node.append(img);
        } else {
          const ph = el("div", "wb-image-placeholder");
          ph.textContent = missing || this.failedImages.has(it.imageId) ? tr("missingImage") : "…";
          node.append(ph);
        }
        break;
      }
      case "frame": {
        node.style.background = colorCss(it.fill, "transparent");
        const title = el("div", "wb-frame-title");
        title.textContent = it.title || tr("frameTitle");
        if (editing) title.style.visibility = "hidden";
        node.append(title);
        break;
      }
    }
    return node;
  }

  /** Shrinks the sticky font (40 -> 10 px) until the text fits the note. */
  private fitStickyText(node: HTMLElement, t: HTMLElement, w: number, h: number): void {
    const len = t.textContent?.length ?? 0;
    let size = clamp(Math.sqrt((w * h) / Math.max(1, len)) * 0.9, 10, 40);
    size = Math.min(size, h / 3, stickyWordLimit(t.textContent ?? "", w));
    t.style.fontSize = `${Math.max(10, size)}px`;
    if (!node.isConnected) {
      /* Measure after insertion */
      requestAnimationFrame(() => {
        let s = Math.max(10, size);
        let guard = 0;
        while (s > 10 && t.scrollHeight > t.clientHeight + 1 && guard < 30) {
          s = Math.max(10, s * 0.9);
          t.style.fontSize = `${s}px`;
          guard += 1;
        }
      });
    }
  }

  private renderConnectors(): void {
    const live = new Set<string>();
    const nodes: SVGGElement[] = [];
    for (const it of this.items) {
      if (it.kind !== "connector") {
        continue;
      }
      live.add(it.id);
      const [a, b] = resolveEnds(this.byId, it);
      const editing = this.editing?.id === it.id;
      const sig = `${JSON.stringify(it)}|${a.p.x},${a.p.y},${a.side}|${b.p.x},${b.p.y},${b.side}|${editing}`;
      let entry = this.connEls.get(it.id);
      if (!entry || entry.sig !== sig) {
        const node = this.buildConnector(it, a, b, editing);
        if (entry) {
          entry.node.replaceWith(node);
        }
        entry = { node, sig };
        this.connEls.set(it.id, entry);
      }
      nodes.push(entry.node);
    }
    for (const [id, entry] of this.connEls) {
      if (!live.has(id)) {
        entry.node.remove();
        this.connEls.delete(id);
      }
    }
    const cur = this.connLayer.children;
    let same = cur.length === nodes.length;
    for (let i = 0; same && i < nodes.length; i += 1) {
      same = cur[i] === nodes[i];
    }
    if (!same) {
      this.connLayer.replaceChildren(...nodes);
    }
  }

  private buildConnector(c: ConnectorItem, a: ReturnType<typeof resolveEnds>[0], b: ReturnType<typeof resolveEnds>[1], editing: boolean): SVGGElement {
    const g = svgEl("g");
    g.dataset.id = c.id;
    g.setAttribute("class", `wb-connector${c.locked ? " is-locked" : ""}`);
    const path = connectorPath(a, b, c.style);
    const color = colorCss(c.stroke, "#B8BDC7");
    const hit = svgEl("path");
    hit.setAttribute("d", path.d);
    hit.setAttribute("class", "wb-hit");
    hit.setAttribute("stroke-width", String(Math.max(14, c.width + 10)));
    const line = svgEl("path");
    line.setAttribute("d", path.d);
    line.setAttribute("fill", "none");
    line.setAttribute("stroke", color);
    line.setAttribute("stroke-width", String(c.width));
    line.setAttribute("stroke-linecap", "round");
    if (c.dashed) {
      line.setAttribute("stroke-dasharray", `${c.width * 4} ${c.width * 3}`);
    }
    g.append(hit, line);
    const head = (tip: Pt, dir: Pt) => {
      const p = svgEl("path");
      p.setAttribute("d", arrowHead(tip, dir, c.width));
      p.setAttribute("fill", color);
      g.append(p);
    };
    if (c.endArrow) head(b.p, path.endDir);
    if (c.startArrow) head(a.p, path.startDir);
    if (c.label && !editing) {
      const t = svgEl("text");
      t.setAttribute("x", String(path.mid.x));
      t.setAttribute("y", String(path.mid.y));
      t.setAttribute("class", "wb-conn-label");
      t.setAttribute("text-anchor", "middle");
      t.setAttribute("dominant-baseline", "central");
      t.textContent = c.label;
      g.append(t);
    }
    return g;
  }

  /* ---------------------------------------------------------------- overlay */

  private selectionBounds(): Rect | null {
    return unionRects(this.selectedItems().map((i) => itemBounds(i, this.byId)));
  }

  private screenRect(r: Rect): Rect {
    const a = this.toScreen({ x: r.x, y: r.y });
    return { x: a.x, y: a.y, w: r.w * this.view.zoom, h: r.h * this.view.zoom };
  }

  private renderOverlay(): void {
    const parts: HTMLElement[] = [];
    const place = (node: HTMLElement, r: Rect) => {
      Object.assign(node.style, { left: `${r.x}px`, top: `${r.y}px`, width: `${r.w}px`, height: `${r.h}px` });
    };
    const selected = this.selectedItems();
    for (const it of selected) {
      const box = el("div", `wb-sel${it.locked ? " is-locked" : ""}`);
      place(box, this.screenRect(itemBounds(it, this.byId)));
      parts.push(box);
    }
    const single = selected.length === 1 ? selected[0] : null;
    if (single && isBox(single) && !single.locked && !this.readOnly && !this.editing && this.drag?.kind !== "move") {
      const r = this.screenRect(rectOf(single));
      for (const hnd of HANDLES) {
        const hEl = el("div", `wb-handle is-${hnd}`);
        hEl.dataset.handle = hnd;
        const hx = hnd.includes("w") ? r.x : hnd.includes("e") ? r.x + r.w : r.x + r.w / 2;
        const hy = hnd.includes("n") ? r.y : hnd.includes("s") ? r.y + r.h : r.y + r.h / 2;
        Object.assign(hEl.style, { left: `${hx}px`, top: `${hy}px` });
        parts.push(hEl);
      }
    }
    /* Connector anchors on the hovered item */
    const hover = this.hoverId ? this.byId.get(this.hoverId) : undefined;
    const showAnchors = hover && isBox(hover) && !this.readOnly && !this.editing
      && (this.tool === "select" || this.tool === "connector") && (!this.drag || this.drag.kind === "connect");
    if (showAnchors && hover && isBox(hover)) {
      const r = this.screenRect(rectOf(hover));
      const pts: [Exclude<Side, "auto">, number, number][] = [
        ["top", r.x + r.w / 2, r.y], ["right", r.x + r.w, r.y + r.h / 2], ["bottom", r.x + r.w / 2, r.y + r.h], ["left", r.x, r.y + r.h / 2],
      ];
      for (const [side, x, y] of pts) {
        const a = el("div", "wb-anchor");
        a.dataset.anchor = side;
        a.dataset.item = hover.id;
        Object.assign(a.style, { left: `${x}px`, top: `${y}px` });
        parts.push(a);
      }
    }
    if (this.drag?.kind === "band") {
      const b = el("div", "wb-band");
      const r = normRect(this.drag.start, this.drag.cur);
      place(b, this.screenRect(r));
      parts.push(b);
    }
    if (this.drag?.kind === "create" && (this.drag.tool === "shape" || this.drag.tool === "frame" || this.drag.tool === "text" || this.drag.tool === "sticky")) {
      const b = el("div", "wb-band is-create");
      place(b, this.screenRect(normRect(this.drag.start, this.drag.cur)));
      parts.push(b);
    }
    this.overlay.replaceChildren(...parts);
    this.renderPreview();
  }

  private renderPreview(): void {
    const d = this.drag;
    if (d?.kind === "connect") {
      const from = "item" in d.from ? this.byId.get(d.from.item) : undefined;
      let a: Pt;
      if ("item" in d.from && from && isBox(from)) {
        const r = rectOf(from);
        const side = d.from.side === "auto" ? autoSide(r, d.cur) : d.from.side;
        a = side === "top" ? { x: r.x + r.w / 2, y: r.y } : side === "bottom" ? { x: r.x + r.w / 2, y: r.y + r.h }
          : side === "left" ? { x: r.x, y: r.y + r.h / 2 } : { x: r.x + r.w, y: r.y + r.h / 2 };
      } else {
        a = "item" in d.from ? d.cur : d.from;
      }
      const p = svgEl("path");
      p.setAttribute("d", `M${a.x} ${a.y}L${d.cur.x} ${d.cur.y}`);
      p.setAttribute("class", "wb-preview-line");
      p.setAttribute("stroke-width", String(2 / this.view.zoom));
      this.previewLayer.replaceChildren(p);
    } else if (d?.kind === "pen" && d.points.length >= 4) {
      const p = svgEl("path");
      p.setAttribute("d", inkPath(d.points));
      p.setAttribute("fill", "none");
      p.setAttribute("stroke", colorCss(this.penColor, "#EBEDF2"));
      p.setAttribute("stroke-width", String(this.penWidth));
      p.setAttribute("stroke-linecap", "round");
      p.setAttribute("stroke-linejoin", "round");
      this.previewLayer.replaceChildren(p);
    } else if (this.previewLayer.firstChild) {
      this.previewLayer.replaceChildren();
    }
  }

  private penColor: ColorValue = "white";
  private penWidth = 3;

  /* ---------------------------------------------------------------- chrome */

  private button(iconName: string, label: StringKey, onClick: () => void, opts: { active?: boolean; shortcut?: string; disabled?: boolean; text?: string } = {}): HTMLButtonElement {
    const b = el("button", "wb-btn");
    b.type = "button";
    const name = tr(label);
    const title = opts.shortcut ? `${name} (${opts.shortcut})` : name;
    b.title = title;
    b.setAttribute("aria-label", name);
    if (opts.active) {
      b.classList.add("is-active");
      b.setAttribute("aria-pressed", "true");
    }
    if (opts.disabled) {
      b.disabled = true;
    }
    b.append(icon(iconName));
    if (opts.text) {
      const s = el("span");
      s.textContent = opts.text;
      b.append(s);
    }
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      onClick();
    });
    return b;
  }

  private rebuildChrome(): void {
    const tools: { tool: Tool | "image"; icon: string; key: StringKey; shortcut: string; common: boolean }[] = [
      { tool: "select", icon: "select", key: "select", shortcut: "V", common: true },
      { tool: "hand", icon: "hand", key: "hand", shortcut: "H", common: false },
      { tool: "sticky", icon: "sticky", key: "sticky", shortcut: "N", common: true },
      { tool: "text", icon: "text", key: "text", shortcut: "T", common: true },
      { tool: "shape", icon: this.lastShape, key: "shape", shortcut: "S", common: true },
      { tool: "connector", icon: "connector", key: "connector", shortcut: "L", common: true },
      { tool: "pen", icon: "pen", key: "pen", shortcut: "P", common: true },
      { tool: "frame", icon: "frame", key: "frame", shortcut: "F", common: false },
      { tool: "image", icon: "image", key: "image", shortcut: "I", common: false },
    ];
    const nodes: HTMLElement[] = [];
    const narrow = this.layoutMode === "narrow";
    for (const t of tools) {
      if (narrow && !t.common) {
        continue;
      }
      const disabled = this.readOnly && t.tool !== "select" && t.tool !== "hand";
      const b = this.button(t.icon, t.key, () => this.pickTool(t.tool), { active: this.tool === t.tool, shortcut: t.shortcut, disabled });
      b.dataset.tool = t.tool;
      nodes.push(b);
    }
    if (narrow) {
      const more = this.button("more", "more", () => this.openMorePopover(), {});
      more.dataset.tool = "more";
      if (this.tool === "hand" || this.tool === "frame") {
        more.classList.add("is-active");
      }
      more.classList.toggle("is-active-tiny", this.tool === "connector" || this.tool === "pen");
      nodes.push(more);
    }
    this.tools.setAttribute("aria-label", tr("tools"));
    this.tools.replaceChildren(...nodes);

    const zoomPct = el("button", "wb-btn wb-zoom-pct");
    zoomPct.type = "button";
    zoomPct.title = `${tr("zoomReset")} (Ctrl+0)`;
    zoomPct.setAttribute("aria-label", tr("zoomReset"));
    zoomPct.addEventListener("click", (e) => {
      e.stopPropagation();
      if (narrow) {
        this.openZoomPopover();
      } else {
        this.zoomCentre(1 / this.view.zoom);
      }
    });
    this.zoomBar.setAttribute("aria-label", tr("zoom"));
    const undo = this.button("undo", "undo", () => this.undo(), { shortcut: "Ctrl+Z", disabled: this.readOnly });
    const redo = this.button("redo", "redo", () => this.redo(), { shortcut: "Ctrl+Y", disabled: this.readOnly });
    if (narrow) {
      this.zoomBar.replaceChildren(undo, redo, zoomPct);
    } else {
      this.zoomBar.replaceChildren(
        undo, redo, el("span", "wb-sep"),
        this.button("zoomOut", "zoomOut", () => this.zoomCentre(1 / 1.2), { shortcut: "Ctrl+-" }),
        zoomPct,
        this.button("zoomIn", "zoomIn", () => this.zoomCentre(1.2), { shortcut: "Ctrl+=" }),
        this.button("fit", "fit", () => this.fitToContent(), { shortcut: "Ctrl+1" }),
      );
    }
    this.setStatus(this.saveStatus, this.statusEl.title || null);
    this.renderZoomLabel();
  }

  private renderZoomLabel(): void {
    const pct = this.zoomBar.querySelector(".wb-zoom-pct");
    if (pct) {
      pct.textContent = `${Math.round(this.view.zoom * 100)} %`;
    }
  }

  private pickTool(t: Tool | "image"): void {
    this.endEditing(true);
    if (t === "image") {
      this.openImagePopover();
      return;
    }
    if (t === "shape" && this.tool === "shape") {
      this.openShapePopover();
      return;
    }
    if (this.readOnly && t !== "select" && t !== "hand") {
      return;
    }
    this.tool = t;
    this.closePopover();
    if (t === "shape") {
      this.openShapePopover();
    }
    this.rebuildChrome();
    this.requestRender();
  }

  private closePopover(): void {
    this.popover?.remove();
    this.popover = null;
  }

  private showPopover(kind: string, anchor: Element | null, build: (pop: HTMLDivElement) => void): void {
    this.closePopover();
    const pop = el("div", "wb-popover");
    pop.dataset.kind = kind;
    pop.addEventListener("pointerdown", (e) => e.stopPropagation());
    build(pop);
    this.root.append(pop);
    this.popover = pop;
    const rr = this.root.getBoundingClientRect();
    const ar = (anchor ?? this.tools).getBoundingClientRect();
    const pw = pop.offsetWidth;
    const ph = pop.offsetHeight;
    let x: number;
    let y: number;
    if (this.layoutMode === "wide" && anchor && this.tools.contains(anchor)) {
      x = ar.right - rr.left + 6;
      y = ar.top - rr.top;
    } else {
      x = ar.left - rr.left + ar.width / 2 - pw / 2;
      y = ar.top - rr.top - ph - 6;
      if (y < 4) y = ar.bottom - rr.top + 6;
    }
    pop.style.left = `${clamp(x, 4, Math.max(4, rr.width - pw - 4))}px`;
    pop.style.top = `${clamp(y, 4, Math.max(4, rr.height - ph - 4))}px`;
  }

  private toolButton(tool: string): Element | null {
    return this.tools.querySelector(`[data-tool="${tool}"]`);
  }

  private openShapePopover(): void {
    this.showPopover("shape", this.toolButton("shape"), (pop) => {
      const row = el("div", "wb-pop-row");
      for (const s of SHAPES) {
        row.append(this.button(s, s, () => {
          this.lastShape = s;
          this.tool = "shape";
          this.closePopover();
          this.rebuildChrome();
        }, { active: this.lastShape === s }));
      }
      pop.append(row);
    });
  }

  private openMorePopover(): void {
    this.showPopover("more", this.toolButton("more"), (pop) => {
      const row = el("div", "wb-pop-row");
      if (this.root.classList.contains("wb-tiny")) {
        /* Very small views hide these two from the bar (see styles.css) */
        row.append(
          this.button("connector", "connector", () => { this.closePopover(); this.pickTool("connector"); }, { active: this.tool === "connector", shortcut: "L", disabled: this.readOnly }),
          this.button("pen", "pen", () => { this.closePopover(); this.pickTool("pen"); }, { active: this.tool === "pen", shortcut: "P", disabled: this.readOnly }),
        );
      }
      row.append(
        this.button("hand", "hand", () => { this.closePopover(); this.pickTool("hand"); }, { active: this.tool === "hand", shortcut: "H" }),
        this.button("frame", "frame", () => { this.closePopover(); this.pickTool("frame"); }, { active: this.tool === "frame", shortcut: "F", disabled: this.readOnly }),
        this.button("image", "image", () => this.openImagePopover(), { shortcut: "I", disabled: this.readOnly }),
      );
      pop.append(row);
    });
  }

  private openZoomPopover(): void {
    this.showPopover("zoom", this.zoomBar.querySelector(".wb-zoom-pct"), (pop) => {
      const row = el("div", "wb-pop-row");
      row.append(
        this.button("zoomOut", "zoomOut", () => this.zoomCentre(1 / 1.2)),
        this.button("fit", "fit", () => this.fitToContent()),
        this.button("zoomIn", "zoomIn", () => this.zoomCentre(1.2)),
      );
      const reset = el("button", "wb-btn wb-text-btn");
      reset.type = "button";
      reset.textContent = "100 %";
      reset.addEventListener("click", () => this.zoomCentre(1 / this.view.zoom));
      row.append(reset);
      pop.append(row);
    });
  }

  private openImagePopover(): void {
    if (this.readOnly) {
      return;
    }
    const anchor = this.toolButton("image") ?? this.toolButton("more");
    this.showPopover("image", anchor, (pop) => {
      const grid = el("div", "wb-thumbs");
      if (this.images.length === 0) {
        const empty = el("div", "wb-pop-empty");
        empty.textContent = tr("noImages");
        grid.append(empty);
      }
      for (const info of this.images) {
        const b = el("button", "wb-thumb");
        b.type = "button";
        b.title = info.name;
        b.setAttribute("aria-label", info.name);
        const url = this.imageUrl(info.id);
        if (url) {
          const img = el("img");
          img.src = url;
          img.alt = "";
          b.append(img);
        } else {
          b.textContent = "…";
        }
        b.addEventListener("click", () => {
          this.closePopover();
          this.placeImages([info.id], this.visibleCentre());
        });
        grid.append(b);
      }
      const add = el("button", "wb-btn wb-text-btn wb-add-image");
      add.type = "button";
      add.textContent = tr("addImage");
      add.addEventListener("click", () => {
        this.closePopover();
        this.bridge?.pickImages((ids) => {
          if (ids.length > 0) {
            this.placeImages(ids, this.visibleCentre());
          }
        });
      });
      pop.append(grid, add);
    });
  }

  private visibleCentre(): Pt {
    return { x: this.view.x, y: this.view.y };
  }

  private placeImages(imageIds: string[], at: Pt): void {
    if (this.readOnly || imageIds.length === 0) {
      return;
    }
    const before = this.snapshot();
    this.selection.clear();
    let offset = 0;
    for (const imageId of imageIds) {
      const info = this.images.find((i) => i.id === imageId);
      let w = info?.width ?? 320;
      let h = info?.height ?? 240;
      const scale = Math.min(1, IMAGE_MAX_SIDE / Math.max(w, h));
      w = Math.max(16, w * scale);
      h = Math.max(16, h * scale);
      const item: BoardItem = { id: newId(), kind: "image", imageId, x: at.x - w / 2 + offset, y: at.y - h / 2 + offset, w, h };
      this.addItem(item);
      this.selection.add(item.id);
      offset += 24;
    }
    this.tool = "select";
    this.rebuildChrome();
    this.commit(before);
  }

  private toast(message: string): void {
    this.toastEl.textContent = message;
    this.toastEl.classList.add("is-visible");
    if (this.toastTimer !== null) {
      window.clearTimeout(this.toastTimer);
    }
    this.toastTimer = window.setTimeout(() => this.toastEl.classList.remove("is-visible"), 4500);
  }

  /* ---------------------------------------------------------------- context toolbar */

  private renderContext(): void {
    const items = this.selectedItems();
    if (items.length === 0 || this.editing || (this.drag && this.drag.kind !== "band") || this.readOnly) {
      this.context.hidden = true;
      return;
    }
    const sig = `${JSON.stringify(items)}|${this.layoutMode}`;
    if (this.context.dataset.sig !== sig) {
      this.context.dataset.sig = sig;
      this.buildContext(items);
    }
    this.context.hidden = false;
    const r = this.selectionBounds();
    if (!r) {
      return;
    }
    const sr = this.screenRect(r);
    const vp = this.vpSize();
    const cw = this.context.offsetWidth;
    const ch = this.context.offsetHeight;
    let y = sr.y - ch - 10;
    if (y < 6) {
      y = sr.y + sr.h + 10;
    }
    if (y + ch > vp.h - 6) {
      y = clamp(sr.y + 6, 6, Math.max(6, vp.h - ch - 6));
    }
    const x = clamp(sr.x + sr.w / 2 - cw / 2, 6, Math.max(6, vp.w - cw - 6));
    this.context.style.left = `${x + this.viewport.offsetLeft}px`;
    this.context.style.top = `${y + this.viewport.offsetTop}px`;
  }

  private mutateSelection(fn: (it: BoardItem) => BoardItem): void {
    const before = this.snapshot();
    for (const it of this.selectedItems()) {
      this.replaceItem(fn(it));
    }
    this.commit(before);
  }

  private swatches(keys: ColorValue[], current: string | null, apply: (c: ColorValue) => void, noneOption?: () => void): HTMLElement {
    const wrap = el("div", "wb-swatches");
    if (noneOption) {
      const n = el("button", `wb-swatch is-none${current === "none" ? " is-active" : ""}`);
      n.type = "button";
      n.title = tr("noFill");
      n.setAttribute("aria-label", tr("noFill"));
      n.append(icon("noFill", 12));
      n.addEventListener("click", (e) => {
        e.stopPropagation();
        noneOption();
      });
      wrap.append(n);
    }
    for (const k of keys) {
      const b = el("button", `wb-swatch${current === k ? " is-active" : ""}`);
      b.type = "button";
      b.style.background = colorCss(k, "#888");
      b.title = String(k);
      b.setAttribute("aria-label", `${tr("color")} ${k}`);
      b.addEventListener("click", (e) => {
        e.stopPropagation();
        apply(k);
      });
      wrap.append(b);
    }
    return wrap;
  }

  private buildContext(items: BoardItem[]): void {
    const nodes: HTMLElement[] = [];
    const kinds = new Set(items.map((i) => i.kind));
    const only = kinds.size === 1 ? items[0].kind : null;
    const first = items[0];
    const allLocked = items.every((i) => i.locked);
    const sep = () => el("span", "wb-sep");

    if (!allLocked) {
      if (only === "sticky" && first.kind === "sticky") {
        nodes.push(this.swatches(PALETTE_KEYS, first.color, (c) =>
          this.mutateSelection((it) => (it.kind === "sticky" ? { ...it, color: c as PaletteKey } : it))));
      } else if (only === "text" && first.kind === "text") {
        nodes.push(this.swatches(TEXT_COLORS, first.color, (c) => this.mutateSelection((it) => (it.kind === "text" ? { ...it, color: c } : it))));
        nodes.push(sep());
        nodes.push(this.button("smaller", "smaller", () => this.mutateSelection((it) => (it.kind === "text" ? { ...it, size: clamp(Math.round(it.size / 1.2), 8, 200) } : it))));
        const size = el("span", "wb-ctx-value");
        size.textContent = String(first.size);
        nodes.push(size);
        nodes.push(this.button("larger", "larger", () => this.mutateSelection((it) => (it.kind === "text" ? { ...it, size: clamp(Math.round(it.size * 1.2), 8, 200) } : it))));
        nodes.push(this.button("bold", "bold", () => this.mutateSelection((it) => (it.kind === "text" ? { ...it, bold: !first.bold } : it)), { active: first.bold }));
        const nextAlign = first.align === "left" ? "center" : first.align === "center" ? "right" : "left";
        nodes.push(this.button(first.align === "left" ? "alignLeft" : first.align === "center" ? "alignCenter" : "alignRight", "align",
          () => this.mutateSelection((it) => (it.kind === "text" ? { ...it, align: nextAlign } : it))));
      } else if (only === "shape" && first.kind === "shape") {
        nodes.push(this.swatches(PALETTE_KEYS, first.fill, (c) => this.mutateSelection((it) => (it.kind === "shape" ? { ...it, fill: c } : it)),
          () => this.mutateSelection((it) => (it.kind === "shape" ? { ...it, fill: "none" } : it))));
        nodes.push(sep());
        const shapeBtn = this.button(first.shape, "shape", () => {
          const next = SHAPES[(SHAPES.indexOf(first.shape) + 1) % SHAPES.length];
          this.mutateSelection((it) => (it.kind === "shape" ? { ...it, shape: next } : it));
        });
        nodes.push(shapeBtn);
        nodes.push(this.widthControl(first.strokeWidth, (wv) => this.mutateSelection((it) => (it.kind === "shape" ? { ...it, strokeWidth: wv } : it)), 0, 12));
        nodes.push(this.swatches(["gray", "dark", "white", "blue", "pink"], first.stroke, (c) => this.mutateSelection((it) => (it.kind === "shape" ? { ...it, stroke: c } : it))));
      } else if (only === "frame" && first.kind === "frame") {
        nodes.push(this.swatches(PALETTE_KEYS, first.fill, (c) => this.mutateSelection((it) => (it.kind === "frame" ? { ...it, fill: c } : it)),
          () => this.mutateSelection((it) => (it.kind === "frame" ? { ...it, fill: "none" } : it))));
      } else if (only === "connector" && first.kind === "connector") {
        for (const st of ["straight", "elbow", "curve"] as const) {
          nodes.push(this.button(st, st, () => this.mutateSelection((it) => (it.kind === "connector" ? { ...it, style: st } : it)), { active: first.style === st }));
        }
        nodes.push(sep());
        nodes.push(this.button("startArrow", "startArrow", () => this.mutateSelection((it) => (it.kind === "connector" ? { ...it, startArrow: !first.startArrow } : it)), { active: first.startArrow }));
        nodes.push(this.button("endArrow", "endArrow", () => this.mutateSelection((it) => (it.kind === "connector" ? { ...it, endArrow: !first.endArrow } : it)), { active: first.endArrow }));
        nodes.push(this.button("dashed", "dashed", () => this.mutateSelection((it) => (it.kind === "connector" ? { ...it, dashed: !first.dashed } : it)), { active: first.dashed }));
        nodes.push(this.widthControl(first.width, (wv) => this.mutateSelection((it) => (it.kind === "connector" ? { ...it, width: Math.max(1, wv) } : it)), 1, 12));
        nodes.push(this.swatches(TEXT_COLORS, first.stroke, (c) => this.mutateSelection((it) => (it.kind === "connector" ? { ...it, stroke: c } : it))));
        nodes.push(this.button("text", "label", () => this.beginEditing(first.id)));
      } else if (only === "ink" && first.kind === "ink") {
        nodes.push(this.widthControl(first.width, (wv) => this.mutateSelection((it) => (it.kind === "ink" ? { ...it, width: Math.max(1, wv) } : it)), 1, 24));
        nodes.push(this.swatches(TEXT_COLORS, first.stroke, (c) => this.mutateSelection((it) => (it.kind === "ink" ? { ...it, stroke: c } : it))));
      }
      if (nodes.length > 0) {
        nodes.push(sep());
      }
      nodes.push(this.button("toFront", "toFront", () => this.reorder(true), { shortcut: "]" }));
      nodes.push(this.button("toBack", "toBack", () => this.reorder(false), { shortcut: "[" }));
      nodes.push(this.button("duplicate", "duplicate", () => this.duplicate(), { shortcut: "Ctrl+D" }));
    }
    nodes.push(this.button(allLocked ? "unlock" : "lock", allLocked ? "unlock" : "lock", () =>
      this.mutateSelection((it) => {
        const copy = { ...it } as BoardItem;
        if (allLocked) {
          delete copy.locked;
        } else {
          copy.locked = true;
        }
        return copy;
      }), { active: allLocked }));
    if (!allLocked) {
      const del = this.button("trash", "delete", () => this.deleteSelection(), { shortcut: "Del" });
      del.classList.add("is-danger");
      nodes.push(del);
    }
    this.context.setAttribute("aria-label", tr("tools"));
    this.context.replaceChildren(...nodes);
  }

  private widthControl(value: number, apply: (v: number) => void, min: number, max: number): HTMLElement {
    const wrap = el("label", "wb-width");
    wrap.title = tr("width");
    const input = el("input");
    input.type = "range";
    input.min = String(min);
    input.max = String(max);
    input.step = "1";
    input.value = String(value);
    input.setAttribute("aria-label", tr("width"));
    input.addEventListener("pointerdown", (e) => e.stopPropagation());
    input.addEventListener("change", () => apply(Number(input.value)));
    wrap.append(input);
    return wrap;
  }

  private reorder(toFront: boolean): void {
    if (this.readOnly) return;
    const before = this.snapshot();
    const sel = this.items.filter((i) => this.selection.has(i.id) && !i.locked);
    const rest = this.items.filter((i) => !sel.includes(i));
    this.items = toFront ? [...rest, ...sel] : [...sel, ...rest];
    this.reindex();
    this.commit(before);
  }

  private deleteSelection(): void {
    if (this.readOnly) return;
    const before = this.snapshot();
    const removed = new Set(this.selectedItems().filter((i) => !i.locked).map((i) => i.id));
    if (removed.size === 0) return;
    /* Connectors attached to removed items keep a free end at the last position */
    const kept: BoardItem[] = [];
    for (const it of this.items) {
      if (removed.has(it.id)) continue;
      if (it.kind === "connector") {
        const [a, b] = resolveEnds(this.byId, it);
        const from: ConnectorEnd = "item" in it.from && removed.has(it.from.item) ? { x: a.p.x, y: a.p.y } : it.from;
        const to: ConnectorEnd = "item" in it.to && removed.has(it.to.item) ? { x: b.p.x, y: b.p.y } : it.to;
        kept.push({ ...it, from, to });
      } else {
        kept.push(it);
      }
    }
    this.items = kept;
    this.reindex();
    for (const id of removed) this.selection.delete(id);
    this.commit(before);
  }

  /* ---------------------------------------------------------------- clipboard */

  private copySelection(): void {
    const sel = new Set(this.selection);
    const out = this.items.filter((i) => {
      if (!sel.has(i.id)) {
        /* Connectors between copied items come along */
        return i.kind === "connector" && "item" in i.from && "item" in i.to && sel.has(i.from.item) && sel.has(i.to.item);
      }
      return true;
    });
    if (out.length > 0) {
      this.clipboard = cloneItems(out);
      this.pasteCount = 0;
    }
  }

  private paste(): void {
    if (this.readOnly || !this.clipboard) return;
    this.pasteCount += 1;
    this.insertCopies(this.clipboard, 24 * this.pasteCount);
  }

  private duplicate(): void {
    if (this.readOnly) return;
    const saved = this.clipboard;
    const savedCount = this.pasteCount;
    this.copySelection();
    if (this.clipboard && this.clipboard !== saved) {
      this.insertCopies(this.clipboard, 24);
    }
    this.clipboard = saved;
    this.pasteCount = savedCount;
  }

  private insertCopies(source: BoardItem[], offset: number): void {
    const before = this.snapshot();
    const map = new Map<string, string>();
    for (const it of source) map.set(it.id, newId());
    const copies = cloneItems(source).map((it): BoardItem => {
      const id = map.get(it.id) ?? newId();
      if (it.kind === "connector") {
        const shift = (e: ConnectorEnd): ConnectorEnd =>
          "item" in e ? (map.has(e.item) ? { item: map.get(e.item) ?? e.item, side: e.side } : e) : { x: e.x + offset, y: e.y + offset };
        return { ...it, id, from: shift(it.from), to: shift(it.to) };
      }
      if (it.kind === "ink") {
        return { ...it, id, points: it.points.map((v) => v + offset) };
      }
      return { ...it, id, x: it.x + offset, y: it.y + offset };
    }).map((it) => {
      const copy = { ...it } as BoardItem;
      delete copy.locked;
      return copy;
    });
    for (const c of copies) this.addItem(c);
    this.selection = new Set(copies.map((c) => c.id));
    this.commit(before);
  }

  /* ---------------------------------------------------------------- editing */

  private beginEditing(id: string): void {
    const it = this.byId.get(id);
    if (!it || this.readOnly || it.locked || it.kind === "image" || it.kind === "ink") {
      return;
    }
    this.endEditing(true);
    const area = el("textarea", `wb-editor is-${it.kind}`);
    area.spellcheck = true;
    area.maxLength = TEXT_MAX;
    let rect: Rect;
    if (it.kind === "connector") {
      const [a, b] = resolveEnds(this.byId, it);
      const mid = connectorPath(a, b, it.style).mid;
      rect = { x: mid.x - 90, y: mid.y - 18, w: 180, h: 36 };
      area.value = it.label;
    } else {
      rect = rectOf(it);
      area.value = it.kind === "frame" ? it.title : it.text;
      if (it.kind === "frame") {
        rect = { x: it.x, y: it.y, w: Math.max(120, it.w), h: 30 };
      }
      if (it.kind === "sticky") {
        const pal = PALETTE[it.color];
        area.style.background = pal.fill;
        area.style.color = pal.text;
        const len = Math.max(1, it.text.length);
        area.style.fontSize = `${clamp(Math.min(Math.sqrt((it.w * it.h) / len) * 0.9, it.h / 3, stickyWordLimit(it.text, it.w)), 10, 40)}px`;
      } else if (it.kind === "text") {
        Object.assign(area.style, { color: colorCss(it.color, "#EBEDF2"), fontSize: `${it.size}px`, textAlign: it.align, fontWeight: it.bold ? "700" : "400" });
      } else if (it.kind === "shape") {
        area.style.color = it.fill !== "none" && it.fill in PALETTE ? PALETTE[it.fill as PaletteKey].text : "var(--wb-text)";
      }
    }
    Object.assign(area.style, { left: `${rect.x}px`, top: `${rect.y}px`, width: `${rect.w}px`, height: `${rect.h}px` });
    this.editing = { id, area, before: this.snapshot() };
    area.addEventListener("input", () => this.applyEditText(id, area.value));
    area.addEventListener("keydown", (e) => {
      e.stopPropagation();
      if (e.key === "Escape") {
        e.preventDefault();
        this.endEditing(true);
      }
    });
    area.addEventListener("blur", () => this.endEditing(true));
    area.addEventListener("pointerdown", (e) => e.stopPropagation());
    this.world.append(area);
    this.selection = new Set([id]);
    this.requestRender();
    /* Focus right away so the first keystrokes after a double-click land in the editor and not
       in the tool shortcuts; the frame callback only repairs focus taken by the click itself. */
    const focusEditor = (): void => {
      if (this.editing?.area !== area || document.activeElement === area) return;
      area.focus();
      area.setSelectionRange(area.value.length, area.value.length);
    };
    focusEditor();
    requestAnimationFrame(focusEditor);
  }

  private applyEditText(id: string, value: string): void {
    const it = this.byId.get(id);
    if (!it) return;
    const v = value.slice(0, TEXT_MAX);
    if (it.kind === "connector") this.replaceItem({ ...it, label: v.slice(0, 500) });
    else if (it.kind === "frame") this.replaceItem({ ...it, title: v.slice(0, 200) });
    else if (it.kind === "sticky" || it.kind === "text" || it.kind === "shape") this.replaceItem({ ...it, text: v });
  }

  private endEditing(commit: boolean): void {
    const ed = this.editing;
    if (!ed) return;
    this.editing = null;
    ed.area.remove();
    if (commit) {
      const it = this.byId.get(ed.id);
      /* An empty new text box disappears */
      if (it && it.kind === "text" && it.text.trim() === "") {
        this.items = this.items.filter((i) => i.id !== ed.id);
        this.reindex();
        this.selection.delete(ed.id);
      }
      this.commit(ed.before);
    } else {
      this.items = JSON.parse(ed.before) as BoardItem[];
      this.reindex();
    }
    this.requestRender();
  }

  /* ---------------------------------------------------------------- creation */

  private createAt(tool: Tool, r: Rect, dragged: boolean): BoardItem | null {
    const id = newId();
    switch (tool) {
      case "sticky": {
        const s = dragged ? Math.max(60, Math.max(r.w, r.h)) : 200;
        return { id, kind: "sticky", x: dragged ? r.x : r.x - s / 2, y: dragged ? r.y : r.y - s / 2, w: s, h: s, color: "yellow", text: "" };
      }
      case "text": {
        const w = dragged ? Math.max(60, r.w) : 240;
        return { id, kind: "text", x: dragged ? r.x : r.x - 12, y: dragged ? r.y : r.y - 16, w, h: 40, text: "", color: this.root.dataset.scheme === "light" ? "dark" : "white", size: 20, align: "left", bold: false };
      }
      case "shape": {
        const w = dragged ? Math.max(20, r.w) : 180;
        const h = dragged ? Math.max(20, r.h) : 120;
        return { id, kind: "shape", shape: this.lastShape, x: dragged ? r.x : r.x - w / 2, y: dragged ? r.y : r.y - h / 2, w, h, fill: "blue", stroke: "gray", strokeWidth: 0, text: "" };
      }
      case "frame": {
        const w = dragged ? Math.max(80, r.w) : 640;
        const h = dragged ? Math.max(60, r.h) : 420;
        return { id, kind: "frame", x: dragged ? r.x : r.x - w / 2, y: dragged ? r.y : r.y - h / 2, w, h, title: tr("frameTitle"), fill: "none" };
      }
      default:
        return null;
    }
  }

  /* ---------------------------------------------------------------- events */

  private bindEvents(): void {
    const vp = this.viewport;
    vp.addEventListener("pointerdown", (e) => this.onPointerDown(e));
    vp.addEventListener("pointermove", (e) => this.onPointerMove(e));
    vp.addEventListener("pointerup", (e) => this.onPointerUp(e));
    vp.addEventListener("pointercancel", (e) => this.onPointerUp(e));
    vp.addEventListener("dblclick", (e) => this.onDoubleClick(e));
    vp.addEventListener("wheel", (e) => this.onWheel(e), { passive: false });
    vp.addEventListener("contextmenu", (e) => e.preventDefault());
    window.addEventListener("keydown", (e) => this.onKeyDown(e));
    window.addEventListener("keyup", (e) => {
      if (e.code === "Space") {
        this.spaceDown = false;
        this.requestRender();
      }
    });
    window.addEventListener("blur", () => {
      this.spaceDown = false;
    });
    this.root.addEventListener("pointerdown", (e) => {
      if (this.popover && !this.popover.contains(e.target as Node)) {
        const target = e.target as HTMLElement;
        if (!target.closest(".wb-tools") && !target.closest(".wb-zoom")) {
          this.closePopover();
        }
      }
    });
  }

  private hitItem(target: EventTarget | null): BoardItem | null {
    const node = target instanceof Element ? target.closest("[data-id]") : null;
    const id = node?.getAttribute("data-id");
    return id ? this.byId.get(id) ?? null : null;
  }

  /** Top-most box item at a board point (frames only by their title bar or border) */
  private boxAt(p: Pt, exclude?: string): BoxItem | null {
    for (let i = this.items.length - 1; i >= 0; i -= 1) {
      const it = this.items[i];
      if (it.id === exclude || !isBox(it)) continue;
      if (p.x >= it.x && p.x <= it.x + it.w && p.y >= it.y && p.y <= it.y + it.h) {
        if (it.kind !== "frame") return it;
      }
    }
    for (const it of this.items) {
      if (it.kind === "frame" && it.id !== exclude && p.x >= it.x && p.x <= it.x + it.w && p.y >= it.y && p.y <= it.y + it.h) return it;
    }
    return null;
  }

  private onPointerDown(e: PointerEvent): void {
    if (!this.loaded) return;
    this.closePopover();
    const { b } = this.eventPoint(e);
    const target = e.target as HTMLElement;
    const pan = e.button === 1 || (e.button === 0 && (this.spaceDown || this.tool === "hand"));
    if (e.button !== 0 && !pan) return;
    if (this.editing) this.endEditing(true);
    this.viewport.setPointerCapture(e.pointerId);
    if (pan) {
      e.preventDefault();
      this.drag = { kind: "pan", sx: e.clientX, sy: e.clientY, vx: this.view.x, vy: this.view.y };
      return;
    }
    const handle = target.dataset.handle as Handle | undefined;
    if (handle && !this.readOnly) {
      const it = this.selectedItems()[0];
      if (it && isBox(it)) {
        this.drag = { kind: "resize", id: it.id, handle, origin: { ...it }, start: b, before: this.snapshot() };
        return;
      }
    }
    const anchorSide = target.dataset.anchor as Exclude<Side, "auto"> | undefined;
    if (anchorSide && target.dataset.item && !this.readOnly) {
      this.drag = { kind: "connect", from: { item: target.dataset.item, side: anchorSide }, cur: b };
      return;
    }
    const hit = this.hitItem(e.target);
    switch (this.tool) {
      case "select": {
        if (hit) {
          if (e.shiftKey) {
            if (this.selection.has(hit.id)) this.selection.delete(hit.id);
            else this.selection.add(hit.id);
          } else if (!this.selection.has(hit.id)) {
            this.selection = new Set([hit.id]);
          }
          if (!this.readOnly && this.selection.has(hit.id)) this.startMove(b);
        } else {
          const base = e.shiftKey ? new Set(this.selection) : new Set<string>();
          if (!e.shiftKey) this.selection.clear();
          this.drag = { kind: "band", start: b, cur: b, base };
        }
        break;
      }
      case "connector": {
        const box = hit && isBox(hit) ? hit : this.boxAt(b);
        this.drag = { kind: "connect", from: box ? { item: box.id, side: "auto" } : { x: b.x, y: b.y }, cur: b };
        break;
      }
      case "pen":
        this.drag = { kind: "pen", points: [b.x, b.y] };
        break;
      case "sticky":
      case "text":
      case "shape":
      case "frame":
        this.drag = { kind: "create", tool: this.tool, start: b, cur: b };
        break;
      default:
        break;
    }
    this.requestRender();
  }

  private startMove(start: Pt): void {
    const origin = new Map<string, BoardItem>();
    const ids = new Set<string>();
    for (const it of this.selectedItems()) {
      if (it.locked) continue;
      ids.add(it.id);
      /* A frame takes the items lying fully inside it along */
      if (it.kind === "frame") {
        const fr = rectOf(it);
        for (const other of this.items) {
          if (other.id !== it.id && !other.locked && other.kind !== "connector" && contains(fr, itemBounds(other, this.byId))) ids.add(other.id);
        }
      }
    }
    for (const id of ids) {
      const it = this.byId.get(id);
      if (it) origin.set(id, JSON.parse(JSON.stringify(it)) as BoardItem);
    }
    this.drag = { kind: "move", start, ids: [...ids], origin, before: this.snapshot(), moved: false };
  }

  private onPointerMove(e: PointerEvent): void {
    const { b } = this.eventPoint(e);
    const d = this.drag;
    if (!d) {
      if (this.tool === "select" || this.tool === "connector") {
        const hit = this.hitItem(e.target);
        const target = e.target as HTMLElement;
        const keep = target.dataset.anchor ? this.hoverId : null;
        const next = hit && isBox(hit) ? hit.id : keep;
        if (next !== this.hoverId) {
          this.hoverId = next;
          this.requestRender();
        }
      }
      return;
    }
    switch (d.kind) {
      case "pan":
        this.view = { ...this.view, x: d.vx - (e.clientX - d.sx) / this.view.zoom, y: d.vy - (e.clientY - d.sy) / this.view.zoom };
        break;
      case "move": {
        let dx = b.x - d.start.x;
        let dy = b.y - d.start.y;
        if (!d.moved && Math.hypot(dx, dy) * this.view.zoom < 3) return;
        d.moved = true;
        dx = Math.round(dx);
        dy = Math.round(dy);
        for (const id of d.ids) {
          const o = d.origin.get(id);
          if (!o) continue;
          if (o.kind === "ink") this.replaceItem({ ...o, points: o.points.map((v, i) => v + (i % 2 === 0 ? dx : dy)) });
          else if (o.kind === "connector") {
            const mv = (en: ConnectorEnd): ConnectorEnd => ("item" in en ? en : { x: en.x + dx, y: en.y + dy });
            this.replaceItem({ ...o, from: mv(o.from), to: mv(o.to) });
          } else this.replaceItem({ ...o, x: o.x + dx, y: o.y + dy });
        }
        break;
      }
      case "resize":
        this.replaceItem(this.resized(d.origin, d.handle, b.x - d.start.x, b.y - d.start.y, e.shiftKey));
        break;
      case "band": {
        d.cur = b;
        const r = normRect(d.start, b);
        const sel = new Set(d.base);
        for (const it of this.items) {
          if (intersects(r, itemBounds(it, this.byId)) && (it.kind !== "frame" || contains(r, rectOf(it)))) sel.add(it.id);
        }
        this.selection = sel;
        break;
      }
      case "create":
        d.cur = b;
        break;
      case "connect": {
        d.cur = b;
        const over = this.boxAt(b, "item" in d.from ? d.from.item : undefined);
        this.hoverId = over ? over.id : null;
        break;
      }
      case "pen": {
        const n = d.points.length;
        const lx = d.points[n - 2];
        const ly = d.points[n - 1];
        if (Math.hypot(b.x - lx, b.y - ly) * this.view.zoom >= 2 && n < MAX_INK_POINTS * 2) {
          d.points.push(Math.round(b.x * 10) / 10, Math.round(b.y * 10) / 10);
        }
        break;
      }
    }
    this.requestRender();
  }

  private resized(o: BoxItem, h: Handle, dx: number, dy: number, shift: boolean): BoxItem {
    let { x, y, w, hgt } = { x: o.x, y: o.y, w: o.w, hgt: o.h };
    if (h.includes("e")) w = o.w + dx;
    if (h.includes("s")) hgt = o.h + dy;
    if (h.includes("w")) { w = o.w - dx; x = o.x + dx; }
    if (h.includes("n")) { hgt = o.h - dy; y = o.y + dy; }
    const keepRatio = o.kind === "image" ? !shift : shift;
    if (keepRatio && o.w > 0 && o.h > 0) {
      const ratio = o.w / o.h;
      if (h === "n" || h === "s") w = hgt * ratio;
      else if (h === "e" || h === "w") hgt = w / ratio;
      else if (Math.abs(w - o.w) / o.w > Math.abs(hgt - o.h) / o.h) hgt = w / ratio;
      else w = hgt * ratio;
      if (h.includes("w")) x = o.x + o.w - w;
      if (h.includes("n")) y = o.y + o.h - hgt;
    }
    const minW = 20;
    const minH = 20;
    if (w < minW) { if (h.includes("w")) x -= minW - w; w = minW; }
    if (hgt < minH) { if (h.includes("n")) y -= minH - hgt; hgt = minH; }
    return { ...o, x: Math.round(x), y: Math.round(y), w: Math.round(w), h: Math.round(hgt) };
  }

  private onPointerUp(e: PointerEvent): void {
    const d = this.drag;
    if (!d) return;
    this.drag = null;
    if (this.viewport.hasPointerCapture(e.pointerId)) this.viewport.releasePointerCapture(e.pointerId);
    const { b } = this.eventPoint(e);
    switch (d.kind) {
      case "move":
        if (d.moved) this.commit(d.before);
        break;
      case "resize":
        this.commit(d.before);
        break;
      case "create": {
        const r = normRect(d.start, b);
        const dragged = Math.max(r.w, r.h) * this.view.zoom > 8;
        const item = this.createAt(d.tool, dragged ? r : { x: d.start.x, y: d.start.y, w: 0, h: 0 }, dragged);
        if (item) {
          const before = this.snapshot();
          if (item.kind === "frame") this.items.unshift(item);
          else this.items.push(item);
          this.byId.set(item.id, item);
          this.selection = new Set([item.id]);
          this.tool = "select";
          this.rebuildChrome();
          if (item.kind === "sticky" || item.kind === "text") {
            this.commit(before);
            this.beginEditing(item.id);
            if (this.editing) this.editing.before = before;
            this.undoStack.pop();
          } else {
            this.commit(before);
          }
        }
        break;
      }
      case "connect": {
        const fromId = "item" in d.from ? d.from.item : undefined;
        const over = this.boxAt(b, fromId);
        const to: ConnectorEnd = over ? { item: over.id, side: "auto" } : { x: b.x, y: b.y };
        const startPt = "item" in d.from ? null : d.from;
        const len = startPt ? Math.hypot(b.x - startPt.x, b.y - startPt.y) : over ? 1 : Math.hypot(1, 1) * 100;
        if (len * this.view.zoom < 6 && !over) break;
        if (!over && "item" in d.from) {
          const src = this.byId.get(d.from.item);
          if (src && isBox(src) && b.x >= src.x && b.x <= src.x + src.w && b.y >= src.y && b.y <= src.y + src.h) break;
        }
        const before = this.snapshot();
        const c: ConnectorItem = { id: newId(), kind: "connector", from: d.from, to, stroke: "gray", width: 2, style: "straight", startArrow: false, endArrow: true, dashed: false, label: "" };
        this.addItem(c);
        this.selection = new Set([c.id]);
        this.commit(before);
        break;
      }
      case "pen": {
        if (d.points.length >= 4) {
          const before = this.snapshot();
          this.addItem({ id: newId(), kind: "ink", points: d.points, stroke: this.penColor, width: this.penWidth });
          this.commit(before);
        }
        break;
      }
      default:
        break;
    }
    this.hoverId = null;
    this.requestRender();
  }

  private onDoubleClick(e: MouseEvent): void {
    if (this.readOnly || !this.loaded) return;
    const hit = this.hitItem(e.target);
    if (hit) {
      this.beginEditing(hit.id);
      return;
    }
    if (this.tool !== "select") return;
    const { b } = this.eventPoint(e);
    const item = this.createAt("sticky", { x: b.x, y: b.y, w: 0, h: 0 }, false);
    if (item) {
      const before = this.snapshot();
      this.addItem(item);
      this.beginEditing(item.id);
      if (this.editing) this.editing.before = before;
    }
  }

  private onWheel(e: WheelEvent): void {
    e.preventDefault();
    if (!this.loaded) return;
    const { s } = this.eventPoint(e);
    if (e.ctrlKey || e.metaKey) {
      this.zoomAt(this.view.zoom * Math.exp(-e.deltaY * 0.0025), s);
    } else {
      const k = e.deltaMode === 1 ? 16 : 1;
      this.view = { ...this.view, x: this.view.x + (e.deltaX * k) / this.view.zoom, y: this.view.y + (e.deltaY * k) / this.view.zoom };
      this.requestRender();
    }
    this.closePopover();
  }

  private onKeyDown(e: KeyboardEvent): void {
    if (!this.loaded || this.editing) return;
    const target = e.target as HTMLElement | null;
    if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (e.code === "Space" && !ctrl) {
      this.spaceDown = true;
      e.preventDefault();
      this.requestRender();
      return;
    }
    if (ctrl) {
      const handled = (() => {
        switch (key) {
          case "z": if (e.shiftKey) this.redo(); else this.undo(); return true;
          case "y": this.redo(); return true;
          case "a": this.selection = new Set(this.items.map((i) => i.id)); this.requestRender(); return true;
          case "c": this.copySelection(); return true;
          case "x": if (!this.readOnly) { this.copySelection(); this.deleteSelection(); } return true;
          case "v": this.paste(); return true;
          case "d": this.duplicate(); return true;
          case "0": this.zoomCentre(1 / this.view.zoom); return true;
          case "1": this.fitToContent(); return true;
          case "=": case "+": this.zoomCentre(1.2); return true;
          case "-": this.zoomCentre(1 / 1.2); return true;
          default: return false;
        }
      })();
      if (handled) e.preventDefault();
      return;
    }
    if (e.altKey) return;
    const toolKeys: Record<string, Tool | "image"> = { v: "select", h: "hand", n: "sticky", t: "text", s: "shape", l: "connector", p: "pen", f: "frame", i: "image" };
    if (toolKeys[key]) {
      e.preventDefault();
      const t = toolKeys[key];
      if (t === "shape") {
        this.tool = "shape";
        this.rebuildChrome();
      } else {
        this.pickTool(t);
      }
      return;
    }
    switch (e.key) {
      case "Escape":
        this.closePopover();
        if (this.tool !== "select") this.pickTool("select");
        else { this.selection.clear(); this.requestRender(); }
        break;
      case "Delete":
      case "Backspace":
        e.preventDefault();
        this.deleteSelection();
        break;
      case "]":
        this.reorder(true);
        break;
      case "[":
        this.reorder(false);
        break;
      case "Enter": {
        const sel = this.selectedItems();
        if (sel.length === 1) {
          e.preventDefault();
          this.beginEditing(sel[0].id);
        }
        break;
      }
      case "ArrowLeft":
      case "ArrowRight":
      case "ArrowUp":
      case "ArrowDown": {
        if (this.readOnly || this.selection.size === 0) break;
        e.preventDefault();
        const step = e.shiftKey ? 10 : 1;
        const dx = e.key === "ArrowLeft" ? -step : e.key === "ArrowRight" ? step : 0;
        const dy = e.key === "ArrowUp" ? -step : e.key === "ArrowDown" ? step : 0;
        this.mutateSelection((it) => {
          if (it.locked) return it;
          if (it.kind === "ink") return { ...it, points: it.points.map((v, i) => v + (i % 2 === 0 ? dx : dy)) };
          if (it.kind === "connector") {
            const mv = (en: ConnectorEnd): ConnectorEnd => ("item" in en ? en : { x: en.x + dx, y: en.y + dy });
            return { ...it, from: mv(it.from), to: mv(it.to) };
          }
          return { ...it, x: it.x + dx, y: it.y + dy };
        });
        break;
      }
      default:
        break;
    }
  }
}

function normRect(a: Pt, b: Pt): Rect {
  return { x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y) };
}
