// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useState } from "react";
import { useI18n } from "../../i18n";
import { extractErrorMessage } from "../../ipc/tauriClient";
import { useProjectStore } from "../../stores/useProjectStore";
import { useStreamStore } from "../../stores/useStreamStore";
import { hexToRgba } from "../../theme/applyThemeVariables";
import { METADATA_COLOR_CHOICES } from "../../theme/colorPresets";
import { CloseIcon, PlusIcon, TrashIcon } from "../icons/LocalIcons";

export const MetadataManagerModal: React.FC = () => {
  const { t } = useI18n();

  const modalKind = useStreamStore((s) => s.metadataModalKind);
  const metadataModalEditId = useStreamStore((s) => s.metadataModalEditId);
  const contexts = useStreamStore((s) => s.contexts);
  const entryTypes = useStreamStore((s) => s.entryTypes);
  const closeMetadataModal = useStreamStore((s) => s.closeMetadataModal);
  const createAndSelectContext = useStreamStore((s) => s.createAndSelectContext);
  const updateContextItem = useStreamStore((s) => s.updateContextItem);
  const deleteContextItem = useStreamStore((s) => s.deleteContextItem);
  const createAndSelectEntryType = useStreamStore(
    (s) => s.createAndSelectEntryType,
  );
  const updateEntryTypeItem = useStreamStore((s) => s.updateEntryTypeItem);
  const deleteEntryTypeItem = useStreamStore((s) => s.deleteEntryTypeItem);

  const categories = useProjectStore((s) => s.categories);
  const archivedCategories = useProjectStore((s) => s.archivedCategories);
  const activeProjectId = useProjectStore((s) => s.activeProjectId);
  const activeCategoryId = useProjectStore((s) => s.activeCategoryId);

  const [selectedItemId, setSelectedItemId] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [symbol, setSymbol] = useState("");
  const [colorHex, setColorHex] = useState("#E5B842");
  const [customHexDraft, setCustomHexDraft] = useState("#E5B842");
  const [localError, setLocalError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  const isContext = modalKind === "context";
  const items = isContext ? contexts : entryTypes;
  const activeCategory =
    categories.find((c) => c.id === activeCategoryId) ??
    archivedCategories.find((c) => c.id === activeCategoryId) ??
    null;

  const loadItemIntoForm = (targetId: string | null) => {
    setSelectedItemId(targetId);
    setLocalError(null);
    if (targetId) {
      const found = items.find((i) => i.id === targetId);
      if (found) {
        setName(found.name);
        setSymbol(found.symbol);
        const upperHex = found.colorHex.toUpperCase();
        setColorHex(upperHex);
        setCustomHexDraft(upperHex);
        return;
      }
    }
    const defaultHex = isContext ? "#D8B252" : "#4EA699";
    setName("");
    setSymbol("");
    setColorHex(defaultHex);
    setCustomHexDraft(defaultHex);
  };

  useEffect(() => {
    if (!modalKind) {
      return;
    }
    loadItemIntoForm(metadataModalEditId);
  }, [modalKind, metadataModalEditId]);

  if (!modalKind) {
    return null;
  }

  const editingItem = selectedItemId
    ? items.find((i) => i.id === selectedItemId) ?? null
    : null;

  const matchedPreset = METADATA_COLOR_CHOICES.find(
    (c) => c.hex.toUpperCase() === colorHex.toUpperCase(),
  );
  const colorPresetId = matchedPreset?.id ?? "custom";

  const derivedSymbol = deriveMetadataSymbol(name, symbol);
  const previewLabel = name.trim() || (isContext ? "Architecture" : "Decision");

  const handleApplyCustomHex = (rawValue: string) => {
    setCustomHexDraft(rawValue);
    const trimmed = rawValue.trim();
    const withHash = trimmed.startsWith("#") ? trimmed : `#${trimmed}`;
    if (/^#[0-9A-Fa-f]{6}$/.test(withHash)) {
      setColorHex(withHash.toUpperCase());
      setLocalError(null);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmedName = name.trim();
    if (!trimmedName) {
      setLocalError(
        isContext ? t("meta.contextNameEmpty") : t("meta.typeNameEmpty"),
      );
      return;
    }
    if (!/^#[0-9A-Fa-f]{6}$/.test(colorHex)) {
      setLocalError(t("theme.invalidHex"));
      return;
    }

    setIsSubmitting(true);
    setLocalError(null);
    try {
      const finalSymbol = deriveMetadataSymbol(trimmedName, symbol);
      const upperHex = colorHex.toUpperCase();

      if (editingItem) {
        if (isContext) {
          await updateContextItem(
            {
              id: editingItem.id,
              name: trimmedName,
              symbol: finalSymbol,
              colorPreset: colorPresetId,
              colorHex: upperHex,
              sortOrder: editingItem.sortOrder,
            },
            activeProjectId,
            activeCategoryId,
          );
        } else {
          await updateEntryTypeItem(
            {
              id: editingItem.id,
              name: trimmedName,
              symbol: finalSymbol,
              colorPreset: colorPresetId,
              colorHex: upperHex,
              sortOrder: editingItem.sortOrder,
            },
            activeProjectId,
            activeCategoryId,
          );
        }
      } else if (!activeCategoryId) {
        setLocalError("Select a text channel first");
        return;
      } else if (isContext) {
        await createAndSelectContext({
          projectId: activeProjectId,
          categoryId: activeCategoryId,
          name: trimmedName,
          symbol: finalSymbol,
          colorPreset: colorPresetId,
          colorHex: upperHex,
        });
      } else {
        await createAndSelectEntryType({
          projectId: activeProjectId,
          categoryId: activeCategoryId,
          name: trimmedName,
          symbol: finalSymbol,
          colorPreset: colorPresetId,
          colorHex: upperHex,
        });
      }
    } catch (err) {
      setLocalError(extractErrorMessage(err));
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleDeleteCurrent = async () => {
    if (!editingItem || isSubmitting) {
      return;
    }
    setIsSubmitting(true);
    setLocalError(null);
    try {
      const deletedId = editingItem.id;
      if (isContext) {
        await deleteContextItem(deletedId, activeProjectId, activeCategoryId);
      } else {
        await deleteEntryTypeItem(deletedId, activeProjectId, activeCategoryId);
      }
      const remaining = items.filter((i) => i.id !== deletedId);
      loadItemIntoForm(remaining[0]?.id ?? null);
    } catch (err) {
      setLocalError(extractErrorMessage(err));
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={closeMetadataModal}>
      <div
        className="modal-card"
        style={{ maxWidth: "490px" }}
        role="dialog"
        aria-modal="true"
        aria-label={isContext ? t("meta.contexts") : t("meta.entryTypes")}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: "8px", minWidth: 0 }}>
            <h2 className="modal-title">
              {isContext ? t("meta.contexts") : t("meta.entryTypes")}
              {activeCategory ? ` · #${activeCategory.name}` : ""}
            </h2>
            <span className="badge-green-local">{t("meta.serverOnly")}</span>
          </div>
          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.close")}
            onClick={closeMetadataModal}
          >
            <CloseIcon size={16} />
          </button>
        </div>

        <form onSubmit={handleSubmit}>
          <div className="modal-body" style={{ gap: "12px" }}>
            <div className="form-field">
              <span className="form-label">
                {isContext
                  ? t("meta.selectContextHint")
                  : t("meta.selectTypeHint")}
              </span>
              <div className="metadata-item-strip">
                {items.map((item) => {
                  const isActive = selectedItemId === item.id;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      className={`metadata-strip-pill ${isActive ? "is-selected" : ""}`}
                      style={{
                        backgroundColor: hexToRgba(
                          item.colorHex,
                          isActive ? 0.24 : 0.12,
                        ),
                        borderColor: hexToRgba(
                          item.colorHex,
                          isActive ? 0.85 : 0.35,
                        ),
                        color: item.colorHex,
                      }}
                      onClick={() => loadItemIntoForm(item.id)}
                    >
                      <span>{item.symbol}</span>
                      <span>{item.name}</span>
                    </button>
                  );
                })}
                <button
                  type="button"
                  className={`metadata-strip-pill is-new ${selectedItemId === null ? "is-selected" : ""}`}
                  onClick={() => loadItemIntoForm(null)}
                >
                  <PlusIcon size={11} />
                  <span>{t("common.new")}</span>
                </button>
              </div>
            </div>

            {localError && <div className="form-error">{localError}</div>}

            <div
              style={{
                display: "grid",
                gridTemplateColumns: "1fr 112px",
                gap: "10px",
              }}
            >
              <div className="form-field">
                <label className="form-label" htmlFor="meta_name_input">
                  {isContext ? t("meta.contextName") : t("meta.typeName")}
                </label>
                <input
                  id="meta_name_input"
                  type="text"
                  className="form-input"
                  placeholder={
                    isContext
                      ? t("meta.contextPlaceholder")
                      : t("meta.typePlaceholder")
                  }
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  autoFocus
                />
              </div>

              <div className="form-field">
                <label className="form-label" htmlFor="meta_symbol_input">
                  {t("meta.symbol")}
                </label>
                <input
                  id="meta_symbol_input"
                  type="text"
                  className="form-input"
                  maxLength={4}
                  placeholder={t("meta.symbolAuto")}
                  value={symbol}
                  onChange={(e) => setSymbol(e.target.value)}
                />
              </div>
            </div>

            <div className="form-field">
              <span className="form-label">{t("meta.colorLabel")}</span>
              <div className="color-preset-grid">
                {METADATA_COLOR_CHOICES.map((choice) => {
                  const selected =
                    colorHex.toUpperCase() === choice.hex.toUpperCase();
                  return (
                    <button
                      key={choice.id}
                      type="button"
                      className={`color-preset-card ${selected ? "is-selected" : ""}`}
                      style={
                        selected
                          ? {
                              borderColor: choice.hex,
                              backgroundColor: hexToRgba(choice.hex, 0.16),
                            }
                          : undefined
                      }
                      onClick={() => {
                        const upper = choice.hex.toUpperCase();
                        setColorHex(upper);
                        setCustomHexDraft(upper);
                        setLocalError(null);
                      }}
                    >
                      <span
                        className="color-swatch-dot"
                        style={{ backgroundColor: choice.hex }}
                      />
                      <span>{choice.label}</span>
                    </button>
                  );
                })}
              </div>

              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: "8px",
                  marginTop: "6px",
                }}
              >
                <label
                  title={t("common.choose")}
                  style={{
                    width: "30px",
                    height: "30px",
                    borderRadius: "var(--radius-sm)",
                    backgroundColor: colorHex,
                    border: "1px solid var(--border-subtle)",
                    cursor: "pointer",
                    display: "inline-flex",
                    overflow: "hidden",
                    flexShrink: 0,
                  }}
                >
                  <input
                    type="color"
                    aria-label={t("meta.colorLabel")}
                    value={
                      /^#[0-9A-Fa-f]{6}$/.test(colorHex) ? colorHex : "#E5B842"
                    }
                    onChange={(e) => {
                      const picked = e.target.value.toUpperCase();
                      setColorHex(picked);
                      setCustomHexDraft(picked);
                      setLocalError(null);
                    }}
                    style={{
                      opacity: 0,
                      width: "100%",
                      height: "100%",
                      cursor: "pointer",
                    }}
                  />
                </label>

                <input
                  type="text"
                  className="form-input tabular-nums"
                  style={{
                    width: "108px",
                    height: "30px",
                    fontFamily: "var(--font-mono)",
                  }}
                  aria-label={t("meta.colorLabel")}
                  placeholder="#E5B842"
                  value={customHexDraft}
                  onChange={(e) => handleApplyCustomHex(e.target.value)}
                />

                <span className="form-helper" style={{ flex: 1 }}>
                  {t("meta.customColorHint")}
                </span>
              </div>
            </div>

            <div className="form-field">
              <span className="form-label">{t("meta.livePreview")}</span>
              <div className="live-preview-bar">
                <span style={{ fontSize: "12px", color: "var(--text-muted)" }}>
                  {t("meta.badgeAndPill")}
                </span>
                <span
                  className="entry-framed-badge"
                  style={{
                    backgroundColor: hexToRgba(colorHex, 0.14),
                    borderColor: hexToRgba(colorHex, 0.45),
                    color: colorHex,
                  }}
                >
                  <span className="entry-framed-badge-label">
                    {isContext
                      ? t("entry.contextBadgeLabel")
                      : t("entry.typeBadgeLabel")}
                  </span>
                  <span className="entry-framed-badge-value">
                    {derivedSymbol} {previewLabel}
                  </span>
                </span>
              </div>
            </div>
          </div>

          <div
            className="modal-footer"
            style={{ justifyContent: editingItem ? "space-between" : "flex-end" }}
          >
            {editingItem && (
              <button
                type="button"
                className="btn-danger-subtle"
                disabled={isSubmitting}
                onClick={() => {
                  void handleDeleteCurrent();
                }}
              >
                <TrashIcon size={13} />
                <span>{t("common.delete")}</span>
              </button>
            )}

            <div style={{ display: "inline-flex", alignItems: "center", gap: "8px" }}>
              <button
                type="button"
                className="btn-secondary"
                onClick={closeMetadataModal}
              >
                {t("common.cancel")}
              </button>
              <button
                type="submit"
                className="btn-primary-gold"
                disabled={isSubmitting}
              >
                {editingItem
                  ? t("common.saveChanges")
                  : t("meta.createAndSelect")}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
};

function deriveMetadataSymbol(rawName: string, rawSymbol: string): string {
  const cleanSymbol = rawSymbol.trim();
  if (cleanSymbol) {
    return Array.from(cleanSymbol).slice(0, 3).join("");
  }
  const cleanName = rawName.trim();
  for (const ch of cleanName) {
    if (/[A-Za-z0-9\u00C0-\u024F]/.test(ch)) {
      return ch.toUpperCase();
    }
  }
  return "@";
}
