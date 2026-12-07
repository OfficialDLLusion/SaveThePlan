// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useCallback, useLayoutEffect, useRef, useState } from "react";
import { useI18n } from "../../i18n";
import {
  extractErrorMessage,
  tauriClient,
  toLocalAssetUrl,
} from "../../ipc/tauriClient";
import { useContextMenuStore } from "../../stores/useContextMenuStore";
import {
  type LightboxMediaItem,
  useLightboxStore,
} from "../../stores/useLightboxStore";
import { useStreamStore } from "../../stores/useStreamStore";
import { hexToRgba } from "../../theme/applyThemeVariables";
import {
  classifyLocalMedia,
  extractLeafFileName,
} from "../../utils/mediaClassification";
import {
  ChevronDownIcon,
  CloseIcon,
  FormatTextIcon,
  PaletteIcon,
  PaperclipIcon,
  PlayIcon,
  PlusIcon,
  SendIcon,
} from "../icons/LocalIcons";

interface EntryComposerProps {
  projectId: string;
  categoryId: string;
  categoryName: string;
}

export const EntryComposer: React.FC<EntryComposerProps> = ({
  projectId,
  categoryId,
  categoryName,
}) => {
  const { t } = useI18n();

  const contexts = useStreamStore((s) => s.contexts);
  const entryTypes = useStreamStore((s) => s.entryTypes);
  const selectedContextId = useStreamStore((s) => s.selectedContextId);
  const selectedEntryTypeId = useStreamStore((s) => s.selectedEntryTypeId);
  const draftBody = useStreamStore((s) => s.draftBody);
  const stagedFilePaths = useStreamStore((s) => s.stagedFilePaths);

  const setSelectedContextId = useStreamStore((s) => s.setSelectedContextId);
  const setSelectedEntryTypeId = useStreamStore((s) => s.setSelectedEntryTypeId);
  const setDraftBody = useStreamStore((s) => s.setDraftBody);
  const addStagedFilePaths = useStreamStore((s) => s.addStagedFilePaths);
  const removeStagedFilePath = useStreamStore((s) => s.removeStagedFilePath);
  const openMetadataModal = useStreamStore((s) => s.openMetadataModal);
  const sendEntry = useStreamStore((s) => s.sendEntry);

  const openLightbox = useLightboxStore((s) => s.openLightbox);
  const openContextMenu = useContextMenuStore((s) => s.openContextMenu);

  const [showFormatHelper, setShowFormatHelper] = useState(false);
  const [isSending, setIsSending] = useState(false);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  const syncTextareaHeight = useCallback(() => {
    const el = textareaRef.current;
    if (!el) {
      return;
    }
    const maxHeight = Math.min(
      Math.max(260, Math.round(window.innerHeight * 0.42)),
      420,
    );
    el.style.height = "auto";
    const measured = Math.max(32, el.scrollHeight);
    const nextHeight = Math.min(measured, maxHeight);
    el.style.height = `${nextHeight}px`;
    el.style.overflowY = measured > maxHeight ? "auto" : "hidden";
  }, []);

  useLayoutEffect(() => {
    syncTextareaHeight();
  }, [draftBody, syncTextareaHeight]);

  useLayoutEffect(() => {
    const onResize = () => syncTextareaHeight();
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, [syncTextareaHeight]);

  const handleAttachFiles = async () => {
    try {
      const picked = await tauriClient.pickLocalFiles(
        t("composer.attachDialogTitle"),
      );
      if (picked.length > 0) {
        addStagedFilePaths(picked);
      }
    } catch (err) {
      useStreamStore.setState({ streamError: extractErrorMessage(err) });
    }
  };

  const insertSnippet = (snippet: string) => {
    const el = textareaRef.current;
    if (!el) {
      setDraftBody(`${draftBody}${snippet}`);
      return;
    }
    const start = el.selectionStart ?? draftBody.length;
    const end = el.selectionEnd ?? draftBody.length;
    const updated = `${draftBody.slice(0, start)}${snippet}${draftBody.slice(end)}`;
    setDraftBody(updated);
    requestAnimationFrame(() => {
      el.focus();
      const cursor = start + snippet.length;
      el.setSelectionRange(cursor, cursor);
    });
  };

  const handleSend = async () => {
    if ((!draftBody.trim() && stagedFilePaths.length === 0) || isSending) {
      return;
    }
    setIsSending(true);
    try {
      await sendEntry(projectId, categoryId);
    } finally {
      setIsSending(false);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void handleSend();
    }
  };

  const stagedLightboxItems: LightboxMediaItem[] = stagedFilePaths
    .map((p) => ({
      path: p,
      kind: classifyLocalMedia(p),
    }))
    .filter(
      (item): item is { path: string; kind: "image" | "video" } =>
        item.kind === "image" || item.kind === "video",
    )
    .map((item) => ({
      id: item.path,
      kind: item.kind,
      url: toLocalAssetUrl(item.path),
      fileName: extractLeafFileName(item.path),
      byteSize: null,
      vaultPath: item.path,
    }));

  const placeholderText = t("composer.placeholder", { channel: categoryName });
  const selectedContext =
    contexts.find((c) => c.id === selectedContextId) ?? null;
  const selectedEntryType =
    entryTypes.find((tp) => tp.id === selectedEntryTypeId) ?? null;

  /* Opens UPWARDS above the composer button in a compact picker style so it never hits the OS taskbar */
  const openContextPickerAt = (x: number, y: number) => {
    openContextMenu(
      x,
      y,
      [
        {
          id: "ctx_none",
          label: t("common.none"),
          checked: selectedContextId === null,
          onSelect: () => setSelectedContextId(null),
        },
        ...contexts.map((ctx, idx) => ({
          id: `ctx_pick_${ctx.id}`,
          label: ctx.name,
          dotColor: ctx.colorHex,
          badgeSymbol: ctx.symbol,
          separatorBefore: idx === 0,
          checked: selectedContextId === ctx.id,
          secondaryAction: {
            title: t("composer.customizeItem", { name: ctx.name }),
            onClick: () => openMetadataModal("context", ctx.id),
          },
          onSelect: () => setSelectedContextId(ctx.id),
        })),
        {
          id: "ctx_create_new",
          label: t("composer.newContext"),
          separatorBefore: true,
          onSelect: () => openMetadataModal("context", null),
        },
      ],
      t("composer.contextPickerTitle"),
      { placement: "up", variant: "compact-picker" },
    );
  };

  const openTypePickerAt = (x: number, y: number) => {
    openContextMenu(
      x,
      y,
      [
        {
          id: "type_none",
          label: t("common.none"),
          checked: selectedEntryTypeId === null,
          onSelect: () => setSelectedEntryTypeId(null),
        },
        ...entryTypes.map((tp, idx) => ({
          id: `type_pick_${tp.id}`,
          label: tp.name,
          dotColor: tp.colorHex,
          badgeSymbol: tp.symbol,
          separatorBefore: idx === 0,
          checked: selectedEntryTypeId === tp.id,
          secondaryAction: {
            title: t("composer.customizeItem", { name: tp.name }),
            onClick: () => openMetadataModal("type", tp.id),
          },
          onSelect: () => setSelectedEntryTypeId(tp.id),
        })),
        {
          id: "type_create_new",
          label: t("composer.newType"),
          separatorBefore: true,
          onSelect: () => openMetadataModal("type", null),
        },
      ],
      t("composer.typePickerTitle"),
      { placement: "up", variant: "compact-picker" },
    );
  };

  return (
    <div className="composer-shell">
      <div className="composer-box">
        <div className="composer-meta-bar">
          <div className="composer-selectors-left">
            <div className="composer-field-group">
              <span className="composer-field-label">
                {t("composer.contextLabel")}
              </span>
              <button
                type="button"
                className={`composer-color-select-btn ${selectedContext ? "has-selection" : ""}`}
                style={
                  selectedContext
                    ? {
                        backgroundColor: hexToRgba(selectedContext.colorHex, 0.16),
                        borderColor: hexToRgba(selectedContext.colorHex, 0.45),
                        color: selectedContext.colorHex,
                      }
                    : undefined
                }
                title={t("composer.contextPickerTitle")}
                onClick={(e) => {
                  const rect = e.currentTarget.getBoundingClientRect();
                  openContextPickerAt(rect.left, rect.top - 6);
                }}
              >
                {selectedContext ? (
                  <>
                    <span
                      className="composer-color-dot"
                      style={{ backgroundColor: selectedContext.colorHex }}
                    />
                    <span className="composer-color-symbol">
                      {selectedContext.symbol}
                    </span>
                    <span>{selectedContext.name}</span>
                  </>
                ) : (
                  <span>{t("common.none")}</span>
                )}
                <ChevronDownIcon size={11} />
              </button>
              <button
                type="button"
                className="composer-mini-btn"
                title={t("composer.createContextTooltip")}
                onClick={() => openMetadataModal("context", null)}
              >
                <PlusIcon size={11} />
              </button>
              <button
                type="button"
                className="composer-mini-btn"
                title={t("composer.customizeContextsTooltip")}
                onClick={() =>
                  openMetadataModal(
                    "context",
                    selectedContextId ?? contexts[0]?.id ?? null,
                  )
                }
              >
                <PaletteIcon size={12} />
              </button>
            </div>

            <div className="composer-field-group">
              <span className="composer-field-label">
                {t("composer.typeLabel")}
              </span>
              <button
                type="button"
                className={`composer-color-select-btn ${selectedEntryType ? "has-selection" : ""}`}
                style={
                  selectedEntryType
                    ? {
                        backgroundColor: hexToRgba(
                          selectedEntryType.colorHex,
                          0.16,
                        ),
                        borderColor: hexToRgba(
                          selectedEntryType.colorHex,
                          0.45,
                        ),
                        color: selectedEntryType.colorHex,
                      }
                    : undefined
                }
                title={t("composer.typePickerTitle")}
                onClick={(e) => {
                  const rect = e.currentTarget.getBoundingClientRect();
                  openTypePickerAt(rect.left, rect.top - 6);
                }}
              >
                {selectedEntryType ? (
                  <>
                    <span
                      className="composer-color-dot"
                      style={{ backgroundColor: selectedEntryType.colorHex }}
                    />
                    <span className="composer-color-symbol">
                      {selectedEntryType.symbol}
                    </span>
                    <span>{selectedEntryType.name}</span>
                  </>
                ) : (
                  <span>{t("common.none")}</span>
                )}
                <ChevronDownIcon size={11} />
              </button>
              <button
                type="button"
                className="composer-mini-btn"
                title={t("composer.createTypeTooltip")}
                onClick={() => openMetadataModal("type", null)}
              >
                <PlusIcon size={11} />
              </button>
              <button
                type="button"
                className="composer-mini-btn"
                title={t("composer.customizeTypesTooltip")}
                onClick={() =>
                  openMetadataModal(
                    "type",
                    selectedEntryTypeId ?? entryTypes[0]?.id ?? null,
                  )
                }
              >
                <PaletteIcon size={12} />
              </button>
            </div>
          </div>

          <div className="composer-tools-right">
            <button
              type="button"
              className="composer-mini-btn"
              onClick={() => setShowFormatHelper((v) => !v)}
            >
              <FormatTextIcon size={12} />
              <span>{t("composer.format")}</span>
            </button>

            <button
              type="button"
              className="composer-mini-btn"
              title={t("composer.attachTooltip")}
              onClick={() => {
                void handleAttachFiles();
              }}
            >
              <PaperclipIcon size={12} />
              <span>{t("composer.attach")}</span>
            </button>
          </div>
        </div>

        {showFormatHelper && (
          <div style={{ display: "flex", gap: "5px", flexWrap: "wrap" }}>
            <button
              type="button"
              className="composer-mini-btn"
              onClick={() => insertSnippet("**bold**")}
            >
              {t("composer.bold")}
            </button>
            <button
              type="button"
              className="composer-mini-btn"
              onClick={() => insertSnippet("`inline code`")}
            >
              {t("composer.code")}
            </button>
            <button
              type="button"
              className="composer-mini-btn"
              onClick={() => insertSnippet("[[Channel]]")}
            >
              {t("composer.backlink")}
            </button>
            <button
              type="button"
              className="composer-mini-btn"
              onClick={() => insertSnippet("#Topic")}
            >
              {t("composer.topic")}
            </button>
          </div>
        )}

        {stagedFilePaths.length > 0 && (
          <div className="composer-staged-files">
            {stagedFilePaths.map((fullPath) => {
              const leaf = extractLeafFileName(fullPath);
              const mediaKind = classifyLocalMedia(fullPath);
              const lightboxIdx = stagedLightboxItems.findIndex(
                (i) => i.id === fullPath,
              );

              return (
                <span
                  key={fullPath}
                  className="staged-file-pill"
                  onContextMenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    openContextMenu(
                      e.clientX,
                      e.clientY,
                      [
                        ...(lightboxIdx >= 0
                          ? [
                              {
                                id: "preview_staged",
                                label: t("composer.previewMedia"),
                                onSelect: () =>
                                  openLightbox(stagedLightboxItems, lightboxIdx),
                              },
                            ]
                          : []),
                        {
                          id: "remove_staged",
                          label: t("composer.removeStaged"),
                          danger: true,
                          onSelect: () => removeStagedFilePath(fullPath),
                        },
                      ],
                      leaf,
                    );
                  }}
                >
                  {mediaKind === "image" ? (
                    <img
                      src={toLocalAssetUrl(fullPath)}
                      alt={leaf}
                      className="staged-media-thumb"
                      onClick={() => {
                        if (lightboxIdx >= 0) {
                          openLightbox(stagedLightboxItems, lightboxIdx);
                        }
                      }}
                    />
                  ) : mediaKind === "video" ? (
                    <button
                      type="button"
                      className="icon-action-btn"
                      style={{ width: "22px", height: "22px", color: "var(--accent)" }}
                      title={t("composer.previewMedia")}
                      onClick={() => {
                        if (lightboxIdx >= 0) {
                          openLightbox(stagedLightboxItems, lightboxIdx);
                        }
                      }}
                    >
                      <PlayIcon size={12} />
                    </button>
                  ) : (
                    <PaperclipIcon size={12} />
                  )}
                  <span style={{ maxWidth: "180px", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {leaf}
                  </span>
                  <button
                    type="button"
                    className="icon-action-btn"
                    style={{ width: "18px", height: "18px" }}
                    aria-label={t("composer.removeStaged")}
                    onClick={() => removeStagedFilePath(fullPath)}
                  >
                    <CloseIcon size={11} />
                  </button>
                </span>
              );
            })}
          </div>
        )}

        <div className="composer-input-row">
          <textarea
            ref={textareaRef}
            className="composer-textarea"
            placeholder={placeholderText}
            value={draftBody}
            onChange={(e) => setDraftBody(e.target.value)}
            onKeyDown={handleKeyDown}
            rows={1}
          />

          <button
            type="button"
            className="btn-primary-gold"
            disabled={isSending || (!draftBody.trim() && stagedFilePaths.length === 0)}
            onClick={() => {
              void handleSend();
            }}
          >
            <SendIcon size={13} />
            <span>{t("composer.send")}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
