// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Plugin manager of floating notes: lists installed plugins, installs a .stpplugin file the user
picks (shown for confirmation first) and removes plugins. SaveThePlan never downloads plugins. */

import React, { useEffect, useState } from "react";
import { useI18n } from "../i18n";
import { extractErrorMessage } from "../ipc/tauriClient";
import { PluginViewGlyph, PlugIcon } from "./FloatIcons";
import { floatNotesClient } from "./floatNotesClient";
import { localizedText, usePluginList } from "./usePluginList";
import type { PluginInstallPreview } from "./types";

interface PluginManagerModalProps {
  onClose: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const PluginManagerModal: React.FC<PluginManagerModalProps> = ({ onClose }) => {
  const { t, locale } = useI18n();
  const { plugins, loaded, error, reload } = usePluginList(true);
  const [preview, setPreview] = useState<PluginInstallPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ tone: "ok" | "error"; text: string } | null>(null);
  const [confirmRemoveId, setConfirmRemoveId] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        if (preview) {
          setPreview(null);
        } else {
          onClose();
        }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [preview, onClose]);

  const pickFile = async () => {
    setBusy(true);
    setMessage(null);
    try {
      const picked = await floatNotesClient.pickPluginFile(t("float.plugins.pickTitle"));
      if (picked) {
        setPreview(picked);
      }
    } catch (err) {
      setMessage({ tone: "error", text: extractErrorMessage(err) });
    } finally {
      setBusy(false);
    }
  };

  const install = async () => {
    if (!preview) {
      return;
    }
    setBusy(true);
    try {
      const info = await floatNotesClient.installPlugin(preview.token);
      setPreview(null);
      setMessage({ tone: "ok", text: t("float.plugins.installed", { name: info.manifest.name }) });
      reload();
    } catch (err) {
      setMessage({ tone: "error", text: extractErrorMessage(err) });
    } finally {
      setBusy(false);
    }
  };

  const remove = async (pluginId: string) => {
    setBusy(true);
    setConfirmRemoveId(null);
    try {
      await floatNotesClient.removePlugin(pluginId);
      reload();
    } catch (err) {
      setMessage({ tone: "error", text: extractErrorMessage(err) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-card is-xl float-plugins-modal"
        role="dialog"
        aria-modal="true"
        aria-label={t("float.plugins.title")}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <h2 className="modal-title">
            {preview
              ? t("float.plugins.confirmTitle", {
                  name: preview.manifest.name,
                  version: preview.manifest.version,
                })
              : t("float.plugins.title")}
          </h2>
        </div>

        {preview ? (
          <div className="modal-body">
            <p className="float-plugins-desc">
              {localizedText(preview.manifest.description, locale)}
            </p>
            {preview.installedVersion && (
              <p className="float-plugins-note">
                {t("float.plugins.confirmUpdate", { version: preview.installedVersion })}
              </p>
            )}
            <dl className="float-plugins-facts">
              <dt>{t("float.plugins.author")}</dt>
              <dd>{preview.manifest.author || "-"}</dd>
              <dt>{t("float.plugins.license")}</dt>
              <dd>{preview.manifest.license || "-"}</dd>
              <dt>{t("float.plugins.views")}</dt>
              <dd className="float-plugins-views">
                {preview.manifest.floatNoteViews.map((v) => (
                  <span key={v.id}>
                    <PluginViewGlyph icon={v.icon} size={12} />
                    {localizedText(v.title, locale)}
                  </span>
                ))}
              </dd>
              <dt>{t("float.plugins.file")}</dt>
              <dd>
                {preview.fileName} · {formatBytes(preview.byteSize)}
              </dd>
              <dt>{t("float.plugins.checksum")}</dt>
              <dd className="float-plugins-hash">{preview.sha256}</dd>
            </dl>
            <p className="float-plugins-note">{t("float.plugins.trustHint")}</p>
          </div>
        ) : (
          <div className="modal-body">
            <p className="float-plugins-desc">{t("float.plugins.desc")}</p>
            {message && (
              <div className={`float-plugins-message is-${message.tone}`} role="status">
                {message.text}
              </div>
            )}
            {error && <div className="float-plugins-message is-error">{error}</div>}
            {loaded && plugins.length === 0 && !error && (
              <div className="float-plugins-empty">{t("float.plugins.empty")}</div>
            )}
            <ul className="float-plugins-list">
              {plugins.map((p) => (
                <li key={p.manifest.id} className="float-plugins-item">
                  <PlugIcon size={16} />
                  <div className="float-plugins-item-main">
                    <div className="float-plugins-item-name">
                      {p.manifest.name}
                      <span>{t("float.plugins.version", { version: p.manifest.version })}</span>
                    </div>
                    <div className="float-plugins-item-desc">
                      {localizedText(p.manifest.description, locale)}
                    </div>
                  </div>
                  {confirmRemoveId === p.manifest.id ? (
                    <div className="float-plugins-remove-confirm">
                      <span>{t("float.plugins.removeConfirm", { name: p.manifest.name })}</span>
                      <button type="button" className="btn-secondary" onClick={() => setConfirmRemoveId(null)}>
                        {t("common.cancel")}
                      </button>
                      <button
                        type="button"
                        className="btn-danger-solid"
                        disabled={busy}
                        onClick={() => void remove(p.manifest.id)}
                      >
                        {t("float.plugins.remove")}
                      </button>
                    </div>
                  ) : (
                    <button
                      type="button"
                      className="btn-danger-subtle"
                      disabled={busy}
                      onClick={() => setConfirmRemoveId(p.manifest.id)}
                    >
                      {t("float.plugins.remove")}
                    </button>
                  )}
                </li>
              ))}
            </ul>
          </div>
        )}

        <div className="modal-footer">
          {preview ? (
            <>
              <button type="button" className="btn-secondary" onClick={() => setPreview(null)}>
                {t("common.cancel")}
              </button>
              <button
                type="button"
                className="btn-primary-gold"
                disabled={busy}
                onClick={() => void install()}
              >
                {t("float.plugins.installBtn")}
              </button>
            </>
          ) : (
            <>
              <button type="button" className="btn-secondary" onClick={onClose}>
                {t("common.close")}
              </button>
              <button
                type="button"
                className="btn-primary-gold"
                disabled={busy}
                onClick={() => void pickFile()}
              >
                {t("float.plugins.install")}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
