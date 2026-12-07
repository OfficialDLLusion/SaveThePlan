// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Three-way merge of the note text when two windows of the same note saved at nearly the same
time. Nothing typed is ever dropped: changes in different places are combined, overlapping
changes keep both versions one after the other. */

interface ChangedRegion {
  /* Start and end (exclusive) of the replaced part of the base text */
  start: number;
  end: number;
  /* The text that replaces base[start, end) */
  insert: string;
}

function changedRegion(base: string, changed: string): ChangedRegion {
  let start = 0;
  const maxStart = Math.min(base.length, changed.length);
  while (start < maxStart && base.charCodeAt(start) === changed.charCodeAt(start)) {
    start += 1;
  }
  let endBase = base.length;
  let endChanged = changed.length;
  while (
    endBase > start &&
    endChanged > start &&
    base.charCodeAt(endBase - 1) === changed.charCodeAt(endChanged - 1)
  ) {
    endBase -= 1;
    endChanged -= 1;
  }
  return { start, end: endBase, insert: changed.slice(start, endChanged) };
}

export function mergeText(base: string, local: string, remote: string): string {
  if (local === remote || remote === base) {
    return local;
  }
  if (local === base) {
    return remote;
  }
  const mine = changedRegion(base, local);
  const theirs = changedRegion(base, remote);

  /* Disjoint edits: apply the later one first so the earlier offsets stay valid */
  if (mine.end <= theirs.start || theirs.end <= mine.start) {
    const [first, second] = mine.start <= theirs.start ? [mine, theirs] : [theirs, mine];
    /* Two pure insertions at the same spot count as overlapping, see below */
    if (!(first.start === second.start && first.end === first.start && second.end === second.start)) {
      let merged = base.slice(0, second.start) + second.insert + base.slice(second.end);
      merged = merged.slice(0, first.start) + first.insert + merged.slice(first.end);
      return merged;
    }
  }

  /* Overlapping edits: keep the remote text and add the local version of that region after it */
  const start = Math.min(mine.start, theirs.start);
  const end = Math.max(mine.end, theirs.end);
  const localPart = local.slice(start, local.length - (base.length - end));
  const remotePart = remote.slice(start, remote.length - (base.length - end));
  if (localPart === remotePart) {
    return remote;
  }
  const joiner = remotePart.endsWith("\n") || remotePart.length === 0 ? "" : "\n";
  return base.slice(0, start) + remotePart + joiner + localPart + base.slice(end);
}

/* Canvas layout merge: cards are merged one by one (local change wins, otherwise remote) */
export function mergeCardMaps<T>(
  base: Record<string, T>,
  local: Record<string, T>,
  remote: Record<string, T>,
): Record<string, T> {
  const out: Record<string, T> = {};
  const keys = new Set([...Object.keys(base), ...Object.keys(local), ...Object.keys(remote)]);
  for (const key of keys) {
    const b = base[key];
    const l = local[key];
    const r = remote[key];
    const localChanged = JSON.stringify(l) !== JSON.stringify(b);
    const remoteChanged = JSON.stringify(r) !== JSON.stringify(b);
    if (localChanged && l !== undefined) {
      out[key] = l;
    } else if (localChanged && l === undefined) {
      /* Deleted locally: keep it only if the other window changed it meanwhile */
      if (remoteChanged && r !== undefined) {
        out[key] = r;
      }
    } else if (r !== undefined) {
      out[key] = r;
    }
  }
  return out;
}
