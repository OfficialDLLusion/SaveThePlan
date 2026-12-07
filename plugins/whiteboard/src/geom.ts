// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Geometry helpers: connector end points and paths, shape outlines, bounding boxes.

import { isBox, type BoardItem, type BoxItem, type ConnectorEnd, type ConnectorItem, type ShapeKind, type Side } from "./doc";

export interface Pt { x: number; y: number }
export interface Rect { x: number; y: number; w: number; h: number }

export function sideAnchor(b: Rect, side: Exclude<Side, "auto">): Pt {
  switch (side) {
    case "top": return { x: b.x + b.w / 2, y: b.y };
    case "bottom": return { x: b.x + b.w / 2, y: b.y + b.h };
    case "left": return { x: b.x, y: b.y + b.h / 2 };
    case "right": return { x: b.x + b.w, y: b.y + b.h / 2 };
  }
}

/** The side of `b` that faces point `p` best. */
export function autoSide(b: Rect, p: Pt): Exclude<Side, "auto"> {
  const cx = b.x + b.w / 2;
  const cy = b.y + b.h / 2;
  const dx = (p.x - cx) / Math.max(1, b.w);
  const dy = (p.y - cy) / Math.max(1, b.h);
  if (Math.abs(dx) > Math.abs(dy)) {
    return dx > 0 ? "right" : "left";
  }
  return dy > 0 ? "bottom" : "top";
}

export function rectOf(it: BoxItem): Rect {
  return { x: it.x, y: it.y, w: it.w, h: it.h };
}

export function centre(r: Rect): Pt {
  return { x: r.x + r.w / 2, y: r.y + r.h / 2 };
}

export interface ResolvedEnd { p: Pt; side: Exclude<Side, "auto"> | null }

function roughPoint(byId: Map<string, BoardItem>, e: ConnectorEnd): Pt {
  if ("item" in e) {
    const it = byId.get(e.item);
    return it && isBox(it) ? centre(rectOf(it)) : { x: 0, y: 0 };
  }
  return e;
}

export function resolveEnds(byId: Map<string, BoardItem>, c: ConnectorItem): [ResolvedEnd, ResolvedEnd] {
  const resolve = (e: ConnectorEnd, other: Pt): ResolvedEnd => {
    if ("item" in e) {
      const it = byId.get(e.item);
      if (it && isBox(it)) {
        const r = rectOf(it);
        const side = e.side === "auto" ? autoSide(r, other) : e.side;
        return { p: sideAnchor(r, side), side };
      }
      return { p: { x: 0, y: 0 }, side: null };
    }
    return { p: { x: e.x, y: e.y }, side: null };
  };
  const a = resolve(c.from, roughPoint(byId, c.to));
  const b = resolve(c.to, a.p);
  return [a, b];
}

function normal(side: Exclude<Side, "auto"> | null, from: Pt, to: Pt): Pt {
  switch (side) {
    case "top": return { x: 0, y: -1 };
    case "bottom": return { x: 0, y: 1 };
    case "left": return { x: -1, y: 0 };
    case "right": return { x: 1, y: 0 };
    default: {
      const dx = to.x - from.x;
      const dy = to.y - from.y;
      return Math.abs(dx) > Math.abs(dy) ? { x: Math.sign(dx) || 1, y: 0 } : { x: 0, y: Math.sign(dy) || 1 };
    }
  }
}

export interface ConnectorPath { d: string; mid: Pt; startDir: Pt; endDir: Pt }

/** SVG path of a connector plus the directions in which its ends point (for arrow heads). */
export function connectorPath(a: ResolvedEnd, b: ResolvedEnd, style: ConnectorItem["style"]): ConnectorPath {
  const p = a.p;
  const q = b.p;
  if (style === "straight") {
    const dir = unit({ x: q.x - p.x, y: q.y - p.y });
    return { d: `M${p.x} ${p.y}L${q.x} ${q.y}`, mid: { x: (p.x + q.x) / 2, y: (p.y + q.y) / 2 },
      startDir: { x: -dir.x, y: -dir.y }, endDir: dir };
  }
  const na = normal(a.side, p, q);
  const nb = normal(b.side, q, p);
  if (style === "curve") {
    const k = Math.max(30, Math.hypot(q.x - p.x, q.y - p.y) * 0.4);
    const c1 = { x: p.x + na.x * k, y: p.y + na.y * k };
    const c2 = { x: q.x + nb.x * k, y: q.y + nb.y * k };
    const mid = {
      x: 0.125 * p.x + 0.375 * c1.x + 0.375 * c2.x + 0.125 * q.x,
      y: 0.125 * p.y + 0.375 * c1.y + 0.375 * c2.y + 0.125 * q.y,
    };
    return { d: `M${p.x} ${p.y}C${c1.x} ${c1.y} ${c2.x} ${c2.y} ${q.x} ${q.y}`, mid,
      startDir: unit({ x: p.x - c1.x, y: p.y - c1.y }), endDir: unit({ x: q.x - c2.x, y: q.y - c2.y }) };
  }
  /* Elbow: leave and enter along the side normals */
  const horizontalStart = na.x !== 0;
  let pts: Pt[];
  if (horizontalStart) {
    const mx = nb.x !== 0 ? (p.x + q.x) / 2 : q.x;
    pts = nb.x !== 0 ? [p, { x: mx, y: p.y }, { x: mx, y: q.y }, q] : [p, { x: mx, y: p.y }, q];
  } else {
    const my = nb.y !== 0 ? (p.y + q.y) / 2 : q.y;
    pts = nb.y !== 0 ? [p, { x: p.x, y: my }, { x: q.x, y: my }, q] : [p, { x: p.x, y: my }, q];
  }
  const d = pts.map((pt, i) => `${i === 0 ? "M" : "L"}${pt.x} ${pt.y}`).join("");
  const midIdx = Math.floor((pts.length - 1) / 2);
  const m1 = pts[midIdx];
  const m2 = pts[midIdx + 1];
  const last = pts[pts.length - 2];
  return { d, mid: { x: (m1.x + m2.x) / 2, y: (m1.y + m2.y) / 2 },
    startDir: unit({ x: p.x - pts[1].x, y: p.y - pts[1].y }), endDir: unit({ x: q.x - last.x, y: q.y - last.y }) };
}

export function unit(v: Pt): Pt {
  const l = Math.hypot(v.x, v.y);
  return l < 1e-6 ? { x: 1, y: 0 } : { x: v.x / l, y: v.y / l };
}

/** Arrow head triangle at `tip`, pointing along `dir`. */
export function arrowHead(tip: Pt, dir: Pt, width: number): string {
  const len = 8 + width * 2.5;
  const half = 4 + width * 1.4;
  const bx = tip.x - dir.x * len;
  const by = tip.y - dir.y * len;
  return `M${tip.x} ${tip.y}L${bx - dir.y * half} ${by + dir.x * half}L${bx + dir.y * half} ${by - dir.x * half}Z`;
}

/** Outline of a shape inside a w x h box, inset by half the stroke. */
export function shapePath(shape: ShapeKind, w: number, h: number, inset: number): string {
  const x0 = inset;
  const y0 = inset;
  const x1 = Math.max(x0 + 1, w - inset);
  const y1 = Math.max(y0 + 1, h - inset);
  const cx = w / 2;
  const cy = h / 2;
  switch (shape) {
    case "rect": return `M${x0} ${y0}H${x1}V${y1}H${x0}Z`;
    case "rounded": {
      const r = Math.min(18, (x1 - x0) / 4, (y1 - y0) / 4);
      return `M${x0 + r} ${y0}H${x1 - r}Q${x1} ${y0} ${x1} ${y0 + r}V${y1 - r}Q${x1} ${y1} ${x1 - r} ${y1}H${x0 + r}Q${x0} ${y1} ${x0} ${y1 - r}V${y0 + r}Q${x0} ${y0} ${x0 + r} ${y0}Z`;
    }
    case "ellipse": {
      const rx = (x1 - x0) / 2;
      const ry = (y1 - y0) / 2;
      return `M${cx - rx} ${cy}A${rx} ${ry} 0 1 0 ${cx + rx} ${cy}A${rx} ${ry} 0 1 0 ${cx - rx} ${cy}Z`;
    }
    case "diamond": return `M${cx} ${y0}L${x1} ${cy}L${cx} ${y1}L${x0} ${cy}Z`;
    case "triangle": return `M${cx} ${y0}L${x1} ${y1}L${x0} ${y1}Z`;
  }
}

/** Smooth SVG path through ink points (quadratic midpoints). */
export function inkPath(points: number[]): string {
  if (points.length < 4) {
    return "";
  }
  let d = `M${points[0]} ${points[1]}`;
  if (points.length === 4) {
    return `${d}L${points[2]} ${points[3]}`;
  }
  for (let i = 2; i < points.length - 2; i += 2) {
    const mx = (points[i] + points[i + 2]) / 2;
    const my = (points[i + 1] + points[i + 3]) / 2;
    d += `Q${points[i]} ${points[i + 1]} ${mx} ${my}`;
  }
  return `${d}L${points[points.length - 2]} ${points[points.length - 1]}`;
}

export function inkBounds(points: number[]): Rect {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (let i = 0; i < points.length; i += 2) {
    minX = Math.min(minX, points[i]);
    maxX = Math.max(maxX, points[i]);
    minY = Math.min(minY, points[i + 1]);
    maxY = Math.max(maxY, points[i + 1]);
  }
  return { x: minX, y: minY, w: Math.max(1, maxX - minX), h: Math.max(1, maxY - minY) };
}

export function itemBounds(it: BoardItem, byId: Map<string, BoardItem>): Rect {
  if (isBox(it)) {
    return rectOf(it);
  }
  if (it.kind === "ink") {
    return inkBounds(it.points);
  }
  const [a, b] = resolveEnds(byId, it);
  return { x: Math.min(a.p.x, b.p.x), y: Math.min(a.p.y, b.p.y), w: Math.max(1, Math.abs(a.p.x - b.p.x)), h: Math.max(1, Math.abs(a.p.y - b.p.y)) };
}

export function unionRects(rects: Rect[]): Rect | null {
  if (rects.length === 0) {
    return null;
  }
  let x0 = Infinity;
  let y0 = Infinity;
  let x1 = -Infinity;
  let y1 = -Infinity;
  for (const r of rects) {
    x0 = Math.min(x0, r.x);
    y0 = Math.min(y0, r.y);
    x1 = Math.max(x1, r.x + r.w);
    y1 = Math.max(y1, r.y + r.h);
  }
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}

export function intersects(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
}

export function contains(outer: Rect, inner: Rect): boolean {
  return inner.x >= outer.x && inner.y >= outer.y && inner.x + inner.w <= outer.x + outer.w && inner.y + inner.h <= outer.y + outer.h;
}
