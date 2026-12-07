// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Text editor of a floating note: a plain textarea over a mirror layer that colors #topics,
[[backlinks]] and **bold** the way the stream shows them. The stored text stays plain Markdown. */

import React, { useLayoutEffect, useMemo, useRef } from "react";

/* Same patterns as the stream view (components/stream/EntryCard.tsx) */
const TOKEN_PATTERN =
  /(\*\*[^*\n]+\*\*|\[\[[^[\]\n]+\]\]|(?<![A-Za-z0-9_#/&])#[A-Za-zÀ-ɏ][A-Za-z0-9_À-ɏ]{0,63})/g;
/* Beyond this the mirror is skipped and the textarea shows the text itself */
const HIGHLIGHT_MAX_CHARS = 150_000;

function renderMirror(text: string): React.ReactNode[] {
  const out: React.ReactNode[] = [];
  let last = 0;
  let key = 0;
  for (const match of text.matchAll(TOKEN_PATTERN)) {
    const index = match.index ?? 0;
    if (index > last) {
      out.push(text.slice(last, index));
    }
    const token = match[0];
    const className = token.startsWith("**")
      ? "float-hl-bold"
      : token.startsWith("[[")
        ? "float-hl-link"
        : "float-hl-topic";
    out.push(
      <span key={key} className={className}>
        {token}
      </span>,
    );
    key += 1;
    last = index + token.length;
  }
  out.push(text.slice(last));
  /* A trailing line break needs content after it to take up its line in the mirror */
  out.push("​");
  return out;
}

interface NoteTextEditorProps {
  value: string;
  externalVersion: number;
  placeholder: string;
  textareaRef: React.MutableRefObject<HTMLTextAreaElement | null>;
  onChange: (value: string) => void;
  onPaste: (e: React.ClipboardEvent<HTMLTextAreaElement>) => void;
  onKeyDown?: (e: React.KeyboardEvent<HTMLTextAreaElement>) => void;
}

export const NoteTextEditor: React.FC<NoteTextEditorProps> = ({
  value,
  externalVersion,
  placeholder,
  textareaRef,
  onChange,
  onPaste,
  onKeyDown,
}) => {
  const mirrorRef = useRef<HTMLDivElement | null>(null);
  const selectionRef = useRef<{ start: number; end: number; fromEnd: number } | null>(null);
  const highlight = value.length <= HIGHLIGHT_MAX_CHARS;
  const mirror = useMemo(() => (highlight ? renderMirror(value) : null), [value, highlight]);

  const syncScroll = () => {
    const ta = textareaRef.current;
    const mirrorEl = mirrorRef.current;
    if (ta && mirrorEl) {
      mirrorEl.scrollTop = ta.scrollTop;
      mirrorEl.scrollLeft = ta.scrollLeft;
    }
  };

  /* When the text was replaced from outside, keep the caret at the same distance from the end
  if it was behind the changed part, otherwise at the same offset */
  const lastExternal = useRef(externalVersion);
  useLayoutEffect(() => {
    const ta = textareaRef.current;
    if (!ta || lastExternal.current === externalVersion) {
      return;
    }
    lastExternal.current = externalVersion;
    const saved = selectionRef.current;
    if (saved && document.activeElement === ta) {
      const pos = Math.max(0, Math.min(value.length, saved.start));
      ta.setSelectionRange(pos, Math.max(pos, Math.min(value.length, saved.end)));
    }
    syncScroll();
  });

  return (
    <div className={`float-editor${highlight ? " has-mirror" : ""}`}>
      {highlight && (
        <div className="float-editor-mirror" ref={mirrorRef} aria-hidden="true">
          {mirror}
        </div>
      )}
      <textarea
        ref={textareaRef}
        className="float-editor-input"
        value={value}
        placeholder={placeholder}
        spellCheck={true}
        onChange={(e) => onChange(e.target.value)}
        onPaste={onPaste}
        onKeyDown={onKeyDown}
        onScroll={syncScroll}
        onSelect={(e) => {
          const ta = e.currentTarget;
          selectionRef.current = {
            start: ta.selectionStart,
            end: ta.selectionEnd,
            fromEnd: ta.value.length - ta.selectionEnd,
          };
        }}
      />
    </div>
  );
};

/* Wraps the selection (or inserts at the caret) and keeps the textarea's undo history */
export function insertAroundSelection(
  ta: HTMLTextAreaElement,
  before: string,
  after: string,
  placeholder: string,
): void {
  ta.focus();
  const start = ta.selectionStart;
  const end = ta.selectionEnd;
  const selected = ta.value.slice(start, end) || placeholder;
  const replacement = `${before}${selected}${after}`;
  /* execCommand keeps Ctrl+Z working; it still exists in Chromium for textareas */
  const ok = document.execCommand("insertText", false, replacement);
  if (!ok) {
    ta.setRangeText(replacement, start, end, "end");
    ta.dispatchEvent(new Event("input", { bubbles: true }));
  }
  ta.setSelectionRange(start + before.length, start + before.length + selected.length);
}

export function countWords(text: string): number {
  const matches = text.match(/[\p{L}\p{N}][\p{L}\p{N}'’_-]*/gu);
  return matches ? matches.length : 0;
}
