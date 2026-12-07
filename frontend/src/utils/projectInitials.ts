// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Exact mirror of backend/src/domain/initials.rs so ProjectModal previews match stored initials 1:1 */

const ALPHANUMERIC_CHAR = /[\p{L}\p{N}]/u;
const UPPERCASE_CHAR = /\p{Lu}/u;
const LOWER_OR_DIGIT_CHAR = /[\p{Ll}\p{N}]/u;

function firstUpperCodePoint(ch: string): string {
  const upper = ch.toUpperCase();
  const cp = Array.from(upper)[0];
  return cp ?? "";
}

function extractCamelBoundaries(word: string): string {
  const chars = Array.from(word);
  let caps = "";
  let prevWasLowerOrDigit = false;

  chars.forEach((ch, idx) => {
    if (idx === 0) {
      if (UPPERCASE_CHAR.test(ch)) {
        caps += firstUpperCodePoint(ch);
      }
    } else if (UPPERCASE_CHAR.test(ch) && prevWasLowerOrDigit) {
      caps += firstUpperCodePoint(ch);
    }
    prevWasLowerOrDigit = LOWER_OR_DIGIT_CHAR.test(ch);
  });

  return caps;
}

export function generateProjectInitials(
  projectName: string,
  customInitials?: string | null,
): string {
  if (customInitials) {
    const cleanedCustom = Array.from(customInitials.trim())
      .filter((ch) => !/\s/u.test(ch))
      .slice(0, 4)
      .map((ch) => ch.toUpperCase())
      .join("")
      .slice(0, 4);
    if (cleanedCustom.length > 0) {
      return cleanedCustom;
    }
  }

  const words: string[] = [];
  let current = "";
  for (const ch of Array.from(projectName)) {
    if (ALPHANUMERIC_CHAR.test(ch)) {
      current += ch;
    } else if (current.length > 0) {
      words.push(current);
      current = "";
    }
  }
  if (current.length > 0) {
    words.push(current);
  }

  if (words.length >= 2) {
    const multi = words
      .slice(0, 3)
      .map((w) => {
        const first = Array.from(w)[0];
        return first ? firstUpperCodePoint(first) : "";
      })
      .join("");
    if (multi.length > 0) {
      return multi;
    }
  }

  if (words.length >= 1) {
    const single = words[0];
    const camelCaps = Array.from(extractCamelBoundaries(single));
    if (camelCaps.length >= 2) {
      return camelCaps.slice(0, 3).join("");
    }

    const firstTwo = Array.from(single)
      .slice(0, 2)
      .map(firstUpperCodePoint)
      .join("");
    if (firstTwo.length > 0) {
      return firstTwo;
    }
  }

  const fallbackSymbol = Array.from(projectName).find((ch) => !/\s/u.test(ch));
  if (fallbackSymbol) {
    const upper = firstUpperCodePoint(fallbackSymbol);
    if (upper) {
      return upper;
    }
  }

  return "P";
}
