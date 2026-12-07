// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* "Leinwand" view: the note text and every image as free cards on a fixed logical board that is
scaled to fit the window. Moving or resizing a card is saved once the pointer is released. */

import React, { useEffect, useMemo, useRef, useState } from "react";
import { useI18n } from "../i18n";
import { toLocalAssetUrl } from "../ipc/tauriClient";
import {
  BOARD_HEIGHT,
  BOARD_WIDTH,
  CARD_MIN_H,
  CARD_MIN_W,
  TEXT_CARD_ID,
  imageCardId,
  layoutWithDefaults,
  parseLayout,
  serializeLayout,
  setCard,
  topZ,
  type CanvasCard,
} from "./canvasLayout";
import { FitIcon } from "./FloatIcons";
import { NoteTextEditor } from "./NoteTextEditor";
import { useFloatNoteStore } from "./useFloatNoteStore";
import type { FloatNoteImage } from "./types";

interface DragState {
  id: string;
  mode: "move" | "resize";
  pointerId: number;
  startX: number;
  startY: number;
  origin: CanvasCard;
}

interface CanvasViewProps {
  onPaste: (e: React.ClipboardEvent<HTMLElement>) => void;
  onShowImage: (image: FloatNoteImage) => void;
}

export const CanvasView: React.FC<CanvasViewProps> = ({ onPaste, onShowImage }) => {
  const { t } = useI18n();
  const canvasJson = useFloatNoteStore((s) => s.draft.canvasJson);
  const body = useFloatNoteStore((s) => s.draft.body);
  const externalVersion = useFloatNoteStore((s) => s.externalVersion);
  const images = useFloatNoteStore((s) => s.note?.images ?? []);
  const setBody = useFloatNoteStore((s) => s.setBody);
  const setCanvasJson = useFloatNoteStore((s) => s.setCanvasJson);

  const viewportRef = useRef<HTMLDivElement | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const [scale, setScale] = useState(0.5);
  const [drag, setDrag] = useState<DragState | null>(null);
  const [preview, setPreview] = useState<CanvasCard | null>(null);

  const imageIds = useMemo(() => images.map((img) => img.id), [images]);
  const layout = useMemo(
    () => layoutWithDefaults(parseLayout(canvasJson), imageIds),
    [canvasJson, imageIds],
  );

  /* Fit the board into the window, live on every resize */
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) {
      return;
    }
    const fit = () => {
      const pad = 12;
      const w = Math.max(1, el.clientWidth - pad * 2);
      const h = Math.max(1, el.clientHeight - pad * 2);
      setScale(Math.max(0.1, Math.min(w / BOARD_WIDTH, h / BOARD_HEIGHT)));
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const cardOf = (id: string): CanvasCard | undefined =>
    drag && drag.id === id && preview ? preview : layout.cards[id];

  const beginDrag = (
    e: React.PointerEvent<HTMLElement>,
    id: string,
    mode: DragState["mode"],
  ) => {
    if (e.button !== 0) {
      return;
    }
    const origin = layout.cards[id];
    if (!origin) {
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    const raised = { ...origin, z: origin.z === topZ(layout) ? origin.z : topZ(layout) + 1 };
    setDrag({ id, mode, pointerId: e.pointerId, startX: e.clientX, startY: e.clientY, origin: raised });
    setPreview(raised);
  };

  const moveDrag = (e: React.PointerEvent<HTMLElement>) => {
    if (!drag || e.pointerId !== drag.pointerId) {
      return;
    }
    const dx = (e.clientX - drag.startX) / scale;
    const dy = (e.clientY - drag.startY) / scale;
    const o = drag.origin;
    if (drag.mode === "move") {
      setPreview({
        ...o,
        x: Math.min(BOARD_WIDTH - o.w, Math.max(0, o.x + dx)),
        y: Math.min(BOARD_HEIGHT - o.h, Math.max(0, o.y + dy)),
      });
    } else {
      setPreview({
        ...o,
        w: Math.min(BOARD_WIDTH - o.x, Math.max(CARD_MIN_W, o.w + dx)),
        h: Math.min(BOARD_HEIGHT - o.y, Math.max(CARD_MIN_H, o.h + dy)),
      });
    }
  };

  const endDrag = (e: React.PointerEvent<HTMLElement>) => {
    if (!drag || e.pointerId !== drag.pointerId) {
      return;
    }
    const finalCard = preview ?? drag.origin;
    const changed = JSON.stringify(finalCard) !== JSON.stringify(layout.cards[drag.id]);
    setDrag(null);
    setPreview(null);
    if (changed) {
      setCanvasJson(serializeLayout(setCard(layout, drag.id, finalCard)));
    }
  };

  const raise = (id: string) => {
    const card = layout.cards[id];
    const top = topZ(layout);
    if (card && card.z < top) {
      setCanvasJson(serializeLayout(setCard(layout, id, { ...card, z: top + 1 })));
    }
  };

  const cardStyle = (card: CanvasCard): React.CSSProperties => ({
    left: card.x,
    top: card.y,
    width: card.w,
    height: card.h,
    zIndex: card.z + 1,
  });

  const textCard = cardOf(TEXT_CARD_ID);

  const handlers = {
    onPointerMove: moveDrag,
    onPointerUp: endDrag,
    onPointerCancel: endDrag,
  };

  return (
    <div className="float-canvas">
      <div className="float-canvas-viewport" ref={viewportRef}>
        <div
          className="float-canvas-board"
          style={{
            width: BOARD_WIDTH,
            height: BOARD_HEIGHT,
            transform: `translate(-50%, -50%) scale(${scale})`,
          }}
        >
          {textCard && (
            <div
              className={`float-card is-text${drag?.id === TEXT_CARD_ID ? " is-dragging" : ""}`}
              style={cardStyle(textCard)}
              onPointerDownCapture={() => raise(TEXT_CARD_ID)}
            >
              <div
                className="float-card-head"
                onPointerDown={(e) => beginDrag(e, TEXT_CARD_ID, "move")}
                {...handlers}
              >
                {t("float.textCard")}
              </div>
              <div className="float-card-body">
                <NoteTextEditor
                  value={body}
                  externalVersion={externalVersion}
                  placeholder={t("float.bodyPlaceholder")}
                  textareaRef={textareaRef}
                  onChange={setBody}
                  onPaste={onPaste}
                />
              </div>
              <div
                className="float-card-resize"
                onPointerDown={(e) => beginDrag(e, TEXT_CARD_ID, "resize")}
                {...handlers}
              />
            </div>
          )}
          {images.map((img) => {
            const id = imageCardId(img.id);
            const card = cardOf(id);
            if (!card) {
              return null;
            }
            return (
              <div
                key={img.id}
                className={`float-card is-image${drag?.id === id ? " is-dragging" : ""}`}
                style={cardStyle(card)}
                title={img.name}
              >
                <div
                  className="float-card-image"
                  onPointerDown={(e) => beginDrag(e, id, "move")}
                  onDoubleClick={() => onShowImage(img)}
                  {...handlers}
                >
                  <img src={toLocalAssetUrl(img.filePath)} alt={img.name} draggable={false} />
                </div>
                <div
                  className="float-card-resize"
                  onPointerDown={(e) => beginDrag(e, id, "resize")}
                  {...handlers}
                />
              </div>
            );
          })}
        </div>
      </div>
      <div className="float-canvas-footer">
        <span className="float-canvas-hint">{t("float.canvasHint")}</span>
        <span className="float-canvas-zoom" title={t("float.canvasFitTitle")}>
          <FitIcon size={11} />
          {t("float.canvasFit", { percent: Math.round(scale * 100) })}
        </span>
      </div>
    </div>
  );
};
