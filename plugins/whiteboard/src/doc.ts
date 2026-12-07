// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Whiteboard document format v1 (contract, section 5) and its defensive loader. Loading never
// throws: unknown kinds, wrong types and non-finite numbers are dropped or repaired.

export type PaletteKey = "yellow" | "amber" | "green" | "teal" | "blue" | "violet" | "pink" | "gray" | "white" | "dark";
export type ColorValue = PaletteKey | `#${string}`;

export interface BoxBase { id: string; x: number; y: number; w: number; h: number; locked?: boolean }

export type ShapeKind = "rect" | "rounded" | "ellipse" | "diamond" | "triangle";
export type Side = "top" | "right" | "bottom" | "left" | "auto";
export type ConnectorEnd = { item: string; side: Side } | { x: number; y: number };

export type StickyItem = BoxBase & { kind: "sticky"; color: PaletteKey; text: string };
export type TextItem = BoxBase & { kind: "text"; text: string; color: ColorValue; size: number; align: "left" | "center" | "right"; bold: boolean };
export type ShapeItem = BoxBase & { kind: "shape"; shape: ShapeKind; fill: ColorValue | "none"; stroke: ColorValue; strokeWidth: number; text: string };
export type ImageItem = BoxBase & { kind: "image"; imageId: string };
export type FrameItem = BoxBase & { kind: "frame"; title: string; fill: ColorValue | "none" };
export type ConnectorItem = { id: string; kind: "connector"; from: ConnectorEnd; to: ConnectorEnd; stroke: ColorValue; width: number;
  style: "straight" | "elbow" | "curve"; startArrow: boolean; endArrow: boolean; dashed: boolean; label: string; locked?: boolean };
export type InkItem = { id: string; kind: "ink"; points: number[]; stroke: ColorValue; width: number; locked?: boolean };

export type BoxItem = StickyItem | TextItem | ShapeItem | ImageItem | FrameItem;
export type BoardItem = BoxItem | ConnectorItem | InkItem;

export interface BoardDocV1 {
  format: "stp-whiteboard";
  version: 1;
  items: BoardItem[];
  view?: { x: number; y: number; zoom: number };
}

export const PALETTE: Record<PaletteKey, { fill: string; text: string }> = {
  yellow: { fill: "#F6E27A", text: "#2A2414" },
  amber: { fill: "#F3B562", text: "#2A1A08" },
  green: { fill: "#A8D69B", text: "#14261A" },
  teal: { fill: "#8ED6CF", text: "#0F2624" },
  blue: { fill: "#9CC4F2", text: "#0F1E33" },
  violet: { fill: "#C3B1F0", text: "#1E1533" },
  pink: { fill: "#F2A8C8", text: "#33121F" },
  gray: { fill: "#C9CDD4", text: "#1D1F24" },
  white: { fill: "#F7F7F5", text: "#1D1F24" },
  dark: { fill: "#2A2D35", text: "#EBEDF2" },
};
export const PALETTE_KEYS = Object.keys(PALETTE) as PaletteKey[];
export const SHAPES: ShapeKind[] = ["rect", "rounded", "ellipse", "diamond", "triangle"];

export const TEXT_MAX = 10000;
export const MAX_INK_POINTS = 4000;
const ID_RE = /^[A-Za-z0-9_-]{1,40}$/;
const HEX_RE = /^#[0-9a-fA-F]{6}$/;
const COORD_LIMIT = 1_000_000;

export function newId(): string {
  const bytes = new Uint8Array(12);
  crypto.getRandomValues(bytes);
  let out = "";
  for (const b of bytes) {
    out += (b % 36).toString(36);
  }
  return out;
}

export function emptyDoc(): BoardDocV1 {
  return { format: "stp-whiteboard", version: 1, items: [] };
}

export function isBox(item: BoardItem): item is BoxItem {
  return item.kind !== "connector" && item.kind !== "ink";
}

/** Resolves a colour value to CSS; palette keys use their fill colour. */
export function colorCss(c: ColorValue | "none", fallback: string): string {
  if (c === "none") {
    return "transparent";
  }
  if (c in PALETTE) {
    return PALETTE[c as PaletteKey].fill;
  }
  return HEX_RE.test(c) ? c : fallback;
}

type Raw = Record<string, unknown>;

function rec(v: unknown): Raw | null {
  return typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Raw) : null;
}

function num(v: unknown, def: number, min = -COORD_LIMIT, max = COORD_LIMIT): number {
  return typeof v === "number" && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : def;
}

function text(v: unknown): string {
  return typeof v === "string" ? v.slice(0, TEXT_MAX) : "";
}

function palette(v: unknown, def: PaletteKey): PaletteKey {
  return typeof v === "string" && v in PALETTE ? (v as PaletteKey) : def;
}

function color(v: unknown, def: ColorValue): ColorValue {
  if (typeof v === "string" && (v in PALETTE || HEX_RE.test(v))) {
    return v as ColorValue;
  }
  return def;
}

function colorOrNone(v: unknown, def: ColorValue | "none"): ColorValue | "none" {
  return v === "none" ? "none" : color(v, def === "none" ? "gray" : def);
}

function oneOf<T extends string>(v: unknown, list: readonly T[], def: T): T {
  return typeof v === "string" && (list as readonly string[]).includes(v) ? (v as T) : def;
}

function box(r: Raw): Omit<BoxBase, "id"> | null {
  const x = num(r.x, NaN);
  const y = num(r.y, NaN);
  if (!Number.isFinite(x) || !Number.isFinite(y)) {
    return null;
  }
  return { x, y, w: num(r.w, 160, 4, 100000), h: num(r.h, 120, 4, 100000), ...(r.locked === true ? { locked: true } : {}) };
}

function end(v: unknown): ConnectorEnd | null {
  const r = rec(v);
  if (!r) {
    return null;
  }
  if (typeof r.item === "string" && ID_RE.test(r.item)) {
    return { item: r.item, side: oneOf<Side>(r.side, ["top", "right", "bottom", "left", "auto"], "auto") };
  }
  const x = num(r.x, NaN);
  const y = num(r.y, NaN);
  return Number.isFinite(x) && Number.isFinite(y) ? { x, y } : null;
}

function loadItem(v: unknown): BoardItem | null {
  const r = rec(v);
  if (!r || typeof r.id !== "string" || !ID_RE.test(r.id)) {
    return null;
  }
  const id = r.id;
  const locked = r.locked === true ? { locked: true } : {};
  switch (r.kind) {
    case "sticky": {
      const b = box(r);
      return b && { id, ...b, kind: "sticky", color: palette(r.color, "yellow"), text: text(r.text) };
    }
    case "text": {
      const b = box(r);
      return b && { id, ...b, kind: "text", text: text(r.text), color: color(r.color, "white"), size: num(r.size, 20, 8, 200),
        align: oneOf(r.align, ["left", "center", "right"] as const, "left"), bold: r.bold === true };
    }
    case "shape": {
      const b = box(r);
      return b && { id, ...b, kind: "shape", shape: oneOf(r.shape, SHAPES, "rect"), fill: colorOrNone(r.fill, "blue"),
        stroke: color(r.stroke, "gray"), strokeWidth: num(r.strokeWidth, 2, 0, 24), text: text(r.text) };
    }
    case "image": {
      const b = box(r);
      return b && typeof r.imageId === "string" && /^[A-Za-z0-9_-]{1,64}$/.test(r.imageId)
        ? { id, ...b, kind: "image", imageId: r.imageId } : null;
    }
    case "frame": {
      const b = box(r);
      return b && { id, ...b, kind: "frame", title: text(r.title).slice(0, 200), fill: colorOrNone(r.fill, "none") };
    }
    case "connector": {
      const from = end(r.from);
      const to = end(r.to);
      return from && to ? { id, kind: "connector", from, to, stroke: color(r.stroke, "gray"), width: num(r.width, 2, 1, 16),
        style: oneOf(r.style, ["straight", "elbow", "curve"] as const, "straight"), startArrow: r.startArrow === true,
        endArrow: r.endArrow !== false, dashed: r.dashed === true, label: text(r.label).slice(0, 500), ...locked } : null;
    }
    case "ink": {
      if (!Array.isArray(r.points)) {
        return null;
      }
      const pts = r.points.filter((p): p is number => typeof p === "number" && Number.isFinite(p)).slice(0, MAX_INK_POINTS * 2);
      if (pts.length % 2 === 1) {
        pts.pop();
      }
      return pts.length >= 4 ? { id, kind: "ink", points: pts, stroke: color(r.stroke, "white"), width: num(r.width, 3, 1, 40), ...locked } : null;
    }
    default:
      return null;
  }
}

function lastKnownPoint(items: Map<string, BoardItem>, e: ConnectorEnd): { x: number; y: number } {
  if ("item" in e) {
    const it = items.get(e.item);
    if (it && isBox(it)) {
      return { x: it.x + it.w / 2, y: it.y + it.h / 2 };
    }
    return { x: 0, y: 0 };
  }
  return e;
}

/** Loads any value as a board document; anything invalid becomes an empty or repaired board. */
export function loadDoc(value: unknown): BoardDocV1 {
  const r = rec(value);
  const doc = emptyDoc();
  if (!r || r.format !== "stp-whiteboard" || !Array.isArray(r.items)) {
    return doc;
  }
  const seen = new Set<string>();
  const items: BoardItem[] = [];
  for (const raw of r.items) {
    const it = loadItem(raw);
    if (it && !seen.has(it.id)) {
      seen.add(it.id);
      items.push(it);
    }
  }
  const byId = new Map(items.map((i) => [i.id, i] as const));
  doc.items = items.map((it) => {
    if (it.kind !== "connector") {
      return it;
    }
    const fix = (e: ConnectorEnd): ConnectorEnd => {
      if ("item" in e) {
        const target = byId.get(e.item);
        if (!target || !isBox(target)) {
          return lastKnownPoint(byId, e);
        }
      }
      return e;
    };
    return { ...it, from: fix(it.from), to: fix(it.to) };
  });
  const v = rec(r.view);
  if (v) {
    doc.view = { x: num(v.x, 0), y: num(v.y, 0), zoom: num(v.zoom, 1, 0.1, 4) };
  }
  return doc;
}

export function cloneItems(items: BoardItem[]): BoardItem[] {
  return JSON.parse(JSON.stringify(items)) as BoardItem[];
}
