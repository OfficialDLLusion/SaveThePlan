// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useState } from "react";
import { useI18n } from "../../i18n";
import { extractErrorMessage } from "../../ipc/tauriClient";
import { useSecurityStore } from "../../stores/useSecurityStore";
import { ShieldLockIcon } from "../icons/LocalIcons";

interface AppLockScreenProps {
  onUnlocked: () => void;
}

export const AppLockScreen: React.FC<AppLockScreenProps> = ({ onUnlocked }) => {
  const { t } = useI18n();
  const unlockApp = useSecurityStore((s) => s.unlockApp);

  const [password, setPassword] = useState("");
  const [errorText, setErrorText] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password) {
      setErrorText(t("lock.errEmpty"));
      return;
    }

    setSubmitting(true);
    setErrorText(null);
    try {
      await unlockApp(password);
      setPassword("");
      onUnlocked();
    } catch (err) {
      setErrorText(extractErrorMessage(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <main className="lock-screen-stage" aria-label={t("lock.title")}>
      <div className="lock-card">
        <div className="lock-card-badge">
          <ShieldLockIcon size={22} />
        </div>
        <h1 className="lock-card-title">{t("lock.title")}</h1>
        <p className="lock-card-desc">{t("lock.desc")}</p>
        <p className="form-warning" role="note">
          <strong>{t("security.notEncryptionTitle")}</strong>{" "}
          {t("security.notEncryptionBody")}
        </p>

        <form onSubmit={handleSubmit} className="lock-card-form">
          {/* Backend refusals, including the wait after repeated wrong passwords */}
          {errorText && (
            <div className="form-error" role="alert">
              {errorText}
            </div>
          )}

          <input
            type="password"
            className="form-input"
            placeholder={t("lock.placeholder")}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoFocus
          />

          <button
            type="submit"
            className="btn-primary-gold"
            style={{ width: "100%", justifyContent: "center" }}
            disabled={submitting}
          >
            {t("lock.unlockBtn")}
          </button>
        </form>
      </div>
    </main>
  );
};
