// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* "Werkbank" view: image gallery next to the note text. Narrow windows put the gallery in a
strip above the text, very small windows hide the tool row (CSS container queries). */

import React, { useRef, useState } from "react";
import { CloseIcon, BacklinkIcon, ImageIcon, PlusIcon } from "../components/icons/LocalIcons";
import { useI18n } from "../i18n";
import { toLocalAssetUrl } from "../ipc/tauriClient";
import { BoldIcon, HashIcon } from "./FloatIcons";
import { NoteTextEditor, insertAroundSelection } from "./NoteTextEditor";
import { useFloatNoteStore } from "./useFloatNoteStore";
import type { FloatNoteImage } from "./types";

interface WorkbenchViewProps {
  onPaste: (e: React.ClipboardEvent<HTMLElement>) => void;
  onPickImages: () => void;
  onShowImage: (image: FloatNoteImage) => void;
}

export const WorkbenchView: React.FC<WorkbenchViewProps> = ({
  onPaste,
  onPickImages,
  onShowImage,
}) => {
  const { t } = useI18n();
  const body = useFloatNoteStore((s) => s.draft.body);
  const externalVersion = useFloatNoteStore((s) => s.externalVersion);
  const images = useFloatNoteStore((s) => s.note?.images ?? []);
  const setBody = useFloatNoteStore((s) => s.setBody);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  const wrap = (before: string, after: string, placeholder: string) => {
    const ta = textareaRef.current;
    if (ta) {
      insertAroundSelection(ta, before, after, placeholder);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "b") {
      e.preventDefault();
      wrap("**", "**", t("float.toolBoldPlaceholder"));
    }
  };

  return (
    <div className="float-workbench">
      <div className="float-tools" role="toolbar" aria-label={t("float.toolsLabel")}>
        <button
          type="button"
          className="float-tool"
          title={`${t("float.toolBold")} (Ctrl+B)`}
          onClick={() => wrap("**", "**", t("float.toolBoldPlaceholder"))}
        >
          <BoldIcon size={13} />
          <span>{t("float.toolBold")}</span>
        </button>
        <button
          type="button"
          className="float-tool"
          title={t("float.toolTopic")}
          onClick={() => wrap("#", "", t("float.toolTopicPlaceholder"))}
        >
          <HashIcon size={13} />
          <span>{t("float.toolTopicShort")}</span>
        </button>
        <button
          type="button"
          className="float-tool"
          title={t("float.toolLink")}
          onClick={() => wrap("[[", "]]", t("float.toolLinkPlaceholder"))}
        >
          <BacklinkIcon size={13} />
          <span>[[ ]]</span>
        </button>
        <button
          type="button"
          className="float-tool"
          title={t("float.toolImage")}
          onClick={onPickImages}
        >
          <ImageIcon size={13} />
          <span>{t("float.toolImageShort")}</span>
        </button>
      </div>

      <div className="float-workbench-grid">
        <ImageGallery images={images} onPickImages={onPickImages} onShowImage={onShowImage} />
        <NoteTextEditor
          value={body}
          externalVersion={externalVersion}
          placeholder={t("float.bodyPlaceholder")}
          textareaRef={textareaRef}
          onChange={setBody}
          onPaste={onPaste}
          onKeyDown={handleKeyDown}
        />
      </div>
    </div>
  );
};

interface ImageGalleryProps {
  images: FloatNoteImage[];
  onPickImages: () => void;
  onShowImage: (image: FloatNoteImage) => void;
}

const ImageGallery: React.FC<ImageGalleryProps> = ({ images, onPickImages, onShowImage }) => {
  const { t } = useI18n();
  const removeImage = useFloatNoteStore((s) => s.removeImage);
  const moveImage = useFloatNoteStore((s) => s.moveImage);
  const [confirmId, setConfirmId] = useState<string | null>(null);

  return (
    <div className="float-gallery" aria-label={t("float.galleryLabel")}>
      {images.map((img, index) => (
        <figure key={img.id} className="float-thumb" title={img.name}>
          <button
            type="button"
            className="float-thumb-open"
            aria-label={t("float.imageOpen")}
            onClick={() => onShowImage(img)}
          >
            <img src={toLocalAssetUrl(img.filePath)} alt={img.name} draggable={false} loading="lazy" />
          </button>
          <div className="float-thumb-actions">
            <button
              type="button"
              className="float-thumb-btn"
              title={t("float.imageMoveEarlier")}
              aria-label={t("float.imageMoveEarlier")}
              disabled={index === 0}
              onClick={() => {
                void moveImage(img.id, -1);
              }}
            >
              ‹
            </button>
            <button
              type="button"
              className="float-thumb-btn"
              title={t("float.imageMoveLater")}
              aria-label={t("float.imageMoveLater")}
              disabled={index === images.length - 1}
              onClick={() => {
                void moveImage(img.id, 1);
              }}
            >
              ›
            </button>
            {confirmId === img.id ? (
              <button
                type="button"
                className="float-thumb-btn is-danger is-wide"
                onClick={() => {
                  setConfirmId(null);
                  void removeImage(img.id);
                }}
                onBlur={() => setConfirmId(null)}
                autoFocus
              >
                {t("float.imageRemoveConfirm")}
              </button>
            ) : (
              <button
                type="button"
                className="float-thumb-btn is-danger"
                title={t("float.imageRemove")}
                aria-label={t("float.imageRemove")}
                onClick={() => setConfirmId(img.id)}
              >
                <CloseIcon size={10} />
              </button>
            )}
          </div>
        </figure>
      ))}
      <button type="button" className="float-drop-tile" onClick={onPickImages}>
        <PlusIcon size={16} />
        <span>{t("float.dropHint")}</span>
      </button>
    </div>
  );
};
