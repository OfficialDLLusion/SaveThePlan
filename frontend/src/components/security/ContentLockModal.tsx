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
import {
  hasContentPassword,
  useSecurityStore,
} from "../../stores/useSecurityStore";
import { CloseIcon, LockClosedIcon } from "../icons/LocalIcons";

const MIN_PASSWORD_CHARS = 8;

/* Sets, changes or removes the optional password of one server or channel */
export const ContentLockModal: React.FC = () => {
  const { t } = useI18n();
  const target = useSecurityStore((s) => s.contentLockDialog);
  const contentLocks = useSecurityStore((s) => s.contentLocks);
  const closeDialog = useSecurityStore((s) => s.closeContentLockDialog);
  const setContentPassword = useSecurityStore((s) => s.setContentPassword);
  const removeContentPassword = useSecurityStore((s) => s.removeContentPassword);

  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [errorText, setErrorText] = useState<string | null>(null);
  const [noticeText, setNoticeText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setCurrentPassword("");
    setNewPassword("");
    setConfirmPassword("");
    setErrorText(null);
    setNoticeText(null);
  }, [target?.kind, target?.targetId]);

  if (!target) {
    return null;
  }

  const isProtected = hasContentPassword(contentLocks, target.kind, target.targetId);
  const displayName = target.kind === "project" ? target.name : `# ${target.name}`;

  const resetFields = () => {
    setCurrentPassword("");
    setNewPassword("");
    setConfirmPassword("");
  };

  const handleSave = async () => {
    setErrorText(null);
    setNoticeText(null);
    if (isProtected && !currentPassword) {
      setErrorText(t("contentLock.errNeedCurrent"));
      return;
    }
    if ([...newPassword].length < MIN_PASSWORD_CHARS) {
      setErrorText(t("security.errMinChars", { count: MIN_PASSWORD_CHARS }));
      return;
    }
    if (newPassword !== confirmPassword) {
      setErrorText(t("security.errMismatch"));
      return;
    }
    setBusy(true);
    try {
      await setContentPassword(
        target.kind,
        target.targetId,
        isProtected ? currentPassword : null,
        newPassword,
      );
      resetFields();
      setNoticeText(t("contentLock.noticeSet"));
    } catch (err) {
      setErrorText(extractErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRemove = async () => {
    setErrorText(null);
    setNoticeText(null);
    if (!currentPassword) {
      setErrorText(t("contentLock.errNeedCurrent"));
      return;
    }
    setBusy(true);
    try {
      await removeContentPassword(target.kind, target.targetId, currentPassword);
      resetFields();
      setNoticeText(t("contentLock.noticeRemoved"));
    } catch (err) {
      setErrorText(extractErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={closeDialog}>
      <div
        className="modal-card"
        style={{ maxWidth: "440px" }}
        role="dialog"
        aria-modal="true"
        aria-label={t("contentLock.dialogTitle", { name: displayName })}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: "8px", minWidth: 0 }}>
            <LockClosedIcon size={15} />
            <h2
              className="modal-title"
              style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
            >
              {t("contentLock.dialogTitle", { name: displayName })}
            </h2>
          </div>
          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.close")}
            onClick={closeDialog}
          >
            <CloseIcon size={15} />
          </button>
        </div>

        <form
          className="modal-body"
          style={{ gap: "10px" }}
          onSubmit={(e) => {
            e.preventDefault();
            void handleSave();
          }}
        >
          <p className="form-helper" style={{ margin: 0 }}>
            {target.kind === "project"
              ? t("contentLock.dialogDescProject")
              : t("contentLock.dialogDescCategory")}
          </p>
          <p className="form-warning" role="note" style={{ margin: 0 }}>
            <strong>{t("security.notEncryptionTitle")}</strong>{" "}
            {t("contentLock.notEncryptionBody")}
          </p>

          {errorText && (
            <div className="form-error" role="alert">
              {errorText}
            </div>
          )}
          {noticeText && (
            <div className="form-helper" role="status" style={{ color: "var(--success)" }}>
              {noticeText}
            </div>
          )}

          {isProtected && (
            <div className="form-field">
              <label className="form-label" htmlFor="content-lock-current">
                {t("security.currentPwd")}
              </label>
              <input
                id="content-lock-current"
                type="password"
                className="form-input"
                value={currentPassword}
                onChange={(e) => setCurrentPassword(e.target.value)}
                autoFocus
              />
            </div>
          )}
          <div className="form-field">
            <label className="form-label" htmlFor="content-lock-new">
              {t("security.newPwd")}
            </label>
            <input
              id="content-lock-new"
              type="password"
              className="form-input"
              placeholder={t("security.minCharsPlaceholder", { count: MIN_PASSWORD_CHARS })}
              value={newPassword}
              onChange={(e) => setNewPassword(e.target.value)}
              autoFocus={!isProtected}
            />
          </div>
          <div className="form-field">
            <label className="form-label" htmlFor="content-lock-confirm">
              {t("security.confirmPwd")}
            </label>
            <input
              id="content-lock-confirm"
              type="password"
              className="form-input"
              placeholder={t("security.repeatPwdPlaceholder")}
              value={confirmPassword}
              onChange={(e) => setConfirmPassword(e.target.value)}
            />
          </div>
          <p className="form-helper" style={{ margin: 0 }}>
            {t("contentLock.forgotHint")}
          </p>

          <div className="modal-footer" style={{ padding: 0, borderTop: "none" }}>
            {isProtected && (
              <button
                type="button"
                className="btn-secondary"
                disabled={busy}
                onClick={() => {
                  void handleRemove();
                }}
              >
                {t("security.removePwd")}
              </button>
            )}
            <button type="submit" className="btn-primary-gold" disabled={busy}>
              {isProtected ? t("security.changePwd") : t("security.setPwd")}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
