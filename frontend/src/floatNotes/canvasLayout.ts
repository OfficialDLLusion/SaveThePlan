// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Card layout of the canvas view ("Leinwand"). Stored as the note's canvas_json, a JSON object
the backend only checks for size and shape. Cards live on a fixed logical board that the view
scales to fit the window, so the layout looks the same at every window size. */

import { mergeCardMaps } from "./textMerge";

export const BOARD_WIDTH = 1000;
export const BOARD_HEIGHT = 625;
export const CARD_MIN_W = 80;
export const CARD_MIN_H = 60;

export const TEXT_CARD_ID = "text";
export const imageCardId = (imageId: string) => `img:${imageId}`;

export interface CanvasCard {
  x: number;
  y: number;
  w: number;
  h: number;
  z: number;
}

export interface CanvasLayout {
  v: 1;
  cards: Record<string, CanvasCard>;
}

const CARD_ID_PATTERN = /^(text|img:[0-9a-f]{32})$/;

export function emptyLayout(): CanvasLayout {
  return { v: 1, cards: {} };
}

function clampCard(raw: CanvasCard): CanvasCard {
  const w = Math.min(BOARD_WIDTH, Math.max(CARD_MIN_W, raw.w));
  const h = Math.min(BOARD_HEIGHT, Math.max(CARD_MIN_H, raw.h));
  return {
    x: Math.min(BOARD_WIDTH - w, Math.max(0, raw.x)),
    y: Math.min(BOARD_HEIGHT - h, Math.max(0, raw.y)),
    w,
    h,
    z: Math.max(0, Math.min(100_000, Math.round(raw.z))),
  };
}

function isFiniteNumber(v: unknown): v is number {
  return typeof v === "number" && Number.isFinite(v);
}

/* Defensive: anything unexpected is dropped, never thrown */
export function parseLayout(json: string): CanvasLayout {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    return emptyLayout();
  }
  if (typeof value !== "object" || value === null) {
    return emptyLayout();
  }
  const cardsRaw = (value as { cards?: unknown }).cards;
  const out = emptyLayout();
  if (typeof cardsRaw !== "object" || cardsRaw === null) {
    return out;
  }
  for (const [id, card] of Object.entries(cardsRaw as Record<string, unknown>)) {
    if (!CARD_ID_PATTERN.test(id) || typeof card !== "object" || card === null) {
      continue;
    }
    const c = card as Record<string, unknown>;
    if (isFiniteNumber(c.x) && isFiniteNumber(c.y) && isFiniteNumber(c.w) && isFiniteNumber(c.h)) {
      out.cards[id] = clampCard({
        x: c.x,
        y: c.y,
        w: c.w,
        h: c.h,
        z: isFiniteNumber(c.z) ? c.z : 0,
      });
    }
  }
  return out;
}

export function serializeLayout(layout: CanvasLayout): string {
  const cards: Record<string, CanvasCard> = {};
  for (const id of Object.keys(layout.cards).sort()) {
    const c = layout.cards[id];
    cards[id] = {
      x: Math.round(c.x),
      y: Math.round(c.y),
      w: Math.round(c.w),
      h: Math.round(c.h),
      z: c.z,
    };
  }
  return JSON.stringify({ v: 1, cards });
}

export function setCard(layout: CanvasLayout, id: string, card: CanvasCard): CanvasLayout {
  return { v: 1, cards: { ...layout.cards, [id]: clampCard(card) } };
}

export function topZ(layout: CanvasLayout): number {
  let z = 0;
  for (const c of Object.values(layout.cards)) {
    z = Math.max(z, c.z);
  }
  return z;
}

/* Every card that exists in the note gets a place; cards of removed images are dropped */
export function layoutWithDefaults(layout: CanvasLayout, imageIds: string[]): CanvasLayout {
  const cards: Record<string, CanvasCard> = {};
  let z = topZ(layout);
  cards[TEXT_CARD_ID] = layout.cards[TEXT_CARD_ID] ?? { x: 40, y: 40, w: 380, h: 300, z: 0 };
  let slot = 0;
  for (const id of imageIds) {
    const key = imageCardId(id);
    const existing = layout.cards[key];
    if (existing) {
      cards[key] = existing;
      continue;
    }
    /* New images cascade to the right of the text card */
    const col = slot % 3;
    const row = Math.floor(slot / 3) % 3;
    slot += 1;
    z += 1;
    cards[key] = clampCard({ x: 460 + col * 170, y: 40 + row * 190, w: 160, h: 170, z });
  }
  return { v: 1, cards };
}

export function mergeLayouts(
  baseJson: string,
  localJson: string,
  remoteJson: string,
): string {
  const merged = mergeCardMaps(
    parseLayout(baseJson).cards,
    parseLayout(localJson).cards,
    parseLayout(remoteJson).cards,
  );
  return serializeLayout({ v: 1, cards: merged });
}
