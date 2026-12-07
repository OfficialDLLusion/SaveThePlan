// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Pure local file extension classification and byte size formatting utilities */

export type LocalMediaKind = "image" | "video" | "audio" | "file";

const IMAGE_EXTENSIONS = new Set([
  "png",
  "jpg",
  "jpeg",
  "webp",
  "gif",
  "bmp",
  "ico",
  "avif",
]);

const VIDEO_EXTENSIONS = new Set([
  "mp4",
  "webm",
  "mov",
  "m4v",
  "ogv",
]);

const AUDIO_EXTENSIONS = new Set([
  "mp3",
  "wav",
  "ogg",
  "flac",
  "m4a",
  "aac",
  "opus",
]);

function extractExtensionLower(pathOrExt: string): string {
  const trimmed = pathOrExt.trim().replace(/^\.+/, "");
  if (!trimmed.includes(".") && !trimmed.includes("/") && !trimmed.includes("\\")) {
    return trimmed.toLowerCase();
  }
  const leaf = extractLeafFileName(trimmed);
  const dotIdx = leaf.lastIndexOf(".");
  if (dotIdx <= 0 || dotIdx === leaf.length - 1) {
    return "";
  }
  return leaf.slice(dotIdx + 1).toLowerCase();
}

export function classifyLocalMedia(pathOrExt: string): LocalMediaKind {
  const ext = extractExtensionLower(pathOrExt);
  if (!ext) {
    return "file";
  }
  if (IMAGE_EXTENSIONS.has(ext)) {
    return "image";
  }
  if (VIDEO_EXTENSIONS.has(ext)) {
    return "video";
  }
  if (AUDIO_EXTENSIONS.has(ext)) {
    return "audio";
  }
  return "file";
}

export function extractLeafFileName(fullPath: string): string {
  const parts = fullPath.split(/[\\/]/);
  return parts[parts.length - 1] || fullPath;
}

export function formatBytesCompact(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}
