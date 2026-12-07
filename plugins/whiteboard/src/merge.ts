// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Item-level 3-way merge (contract, section 6): base = last saved snapshot, local = current
// state, remote = the document another window saved.

import type { BoardItem } from "./doc";

function same(a: BoardItem | undefined, b: BoardItem | undefined): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

export function mergeItems(base: BoardItem[], local: BoardItem[], remote: BoardItem[]): BoardItem[] {
  const b = new Map(base.map((i) => [i.id, i] as const));
  const l = new Map(local.map((i) => [i.id, i] as const));
  const r = new Map(remote.map((i) => [i.id, i] as const));
  const baseOrder = base.map((i) => i.id);
  const localOrder = local.map((i) => i.id);

  const pick = (id: string): BoardItem | undefined => {
    const bi = b.get(id);
    const li = l.get(id);
    const ri = r.get(id);
    if (!bi) {
      /* Added locally or remotely */
      return li ?? ri;
    }
    if (li && !same(li, bi)) {
      return li;
    }
    if (!li) {
      /* Deleted locally: keep it only if the other window changed it */
      return ri && !same(ri, bi) ? ri : undefined;
    }
    return ri;
  };

  /* An item's local z-position changed when its index among the base items moved */
  const localBaseOrder = localOrder.filter((id) => b.has(id));
  const baseKept = baseOrder.filter((id) => l.has(id));
  const zChanged = new Set<string>();
  localBaseOrder.forEach((id, idx) => {
    if (baseKept[idx] !== id) {
      zChanged.add(id);
    }
  });

  const out: BoardItem[] = [];
  const used = new Set<string>();
  for (const ri of remote) {
    if (zChanged.has(ri.id)) {
      continue;
    }
    const it = pick(ri.id);
    if (it && !used.has(it.id)) {
      out.push(it);
      used.add(it.id);
    }
  }
  for (const id of localOrder) {
    if (used.has(id)) {
      continue;
    }
    const it = pick(id);
    if (it && (!b.has(id) || zChanged.has(id) || !r.has(id))) {
      out.push(it);
      used.add(id);
    }
  }
  return out;
}
