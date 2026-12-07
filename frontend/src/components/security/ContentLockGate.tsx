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
import type { ContentLockKind } from "../../types/security";
import { LockClosedIcon } from "../icons/LocalIcons";

interface ContentLockGateProps {
  kind: ContentLockKind;
  targetId: string;
  name: string;
  onUnlocked: () => void;
}

/* Shown in place of a password protected server or channel until its password is entered */
export const ContentLockGate: React.FC<ContentLockGateProps> = ({
  kind,
  targetId,
  name,
  onUnlocked,
}) => {
  const { t } = useI18n();
  const unlockContent = useSecurityStore((s) => s.unlockContent);

  const [password, setPassword] = useState("");
  const [errorText, setErrorText] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password) {
      setErrorText(t("contentLock.errEmpty"));
      return;
    }
    setSubmitting(true);
    setErrorText(null);
    try {
      await unlockContent(kind, targetId, password);
      setPassword("");
      onUnlocked();
    } catch (err) {
      setErrorText(extractErrorMessage(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <section
      className="lock-screen-stage"
      aria-label={
        kind === "project"
          ? t("contentLock.projectTitle")
          : t("contentLock.categoryTitle")
      }
    >
      <div className="lock-card">
        <div className="lock-card-badge">
          <LockClosedIcon size={20} />
        </div>
        <h1 className="lock-card-title">
          {kind === "project"
            ? t("contentLock.projectTitle")
            : t("contentLock.categoryTitle")}
        </h1>
        <p className="lock-card-desc">
          {t("contentLock.gateDesc", {
            name: kind === "project" ? name : `# ${name}`,
          })}
        </p>

        <form onSubmit={handleSubmit} className="lock-card-form">
          {/* Backend refusals, including the wait after repeated wrong passwords */}
          {errorText && (
            <div className="form-error" role="alert">
              {errorText}
            </div>
          )}
          <input
            key={targetId}
            type="password"
            className="form-input"
            placeholder={t("contentLock.placeholder")}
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
            {t("contentLock.unlockBtn")}
          </button>
        </form>
      </div>
    </section>
  );
};
