// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { useCallback, useMemo } from "react";
import { useThemeStore } from "../stores/useThemeStore";
import { en, type TranslationDict, type TranslationKey } from "./en";
import { de } from "./locales/de";
import { es } from "./locales/es";
import { fr } from "./locales/fr";
import { it } from "./locales/it";
import { ja } from "./locales/ja";
import { nl } from "./locales/nl";
import { pl } from "./locales/pl";
import { pt } from "./locales/pt";
import { ru } from "./locales/ru";
import { tr } from "./locales/tr";
import { zh } from "./locales/zh";
import {
  LOCALE_OPTIONS,
  type LocaleCode,
  normalizeLocaleCode,
} from "./types";

export { LOCALE_OPTIONS, normalizeLocaleCode, type LocaleCode };
export type { TranslationKey };

const TRANSLATIONS: Record<LocaleCode, TranslationDict> = {
  en,
  de,
  es,
  fr,
  it,
  pt,
  nl,
  pl,
  tr,
  ru,
  ja,
  zh,
};

function translate(
  locale: LocaleCode,
  key: TranslationKey,
  vars?: Record<string, string | number>,
): string {
  const dict = TRANSLATIONS[locale] ?? en;
  let template = dict[key] ?? en[key];
  if (vars) {
    for (const [varKey, value] of Object.entries(vars)) {
      template = template.replaceAll(`{${varKey}}`, String(value));
    }
  }
  return template;
}

function getIntlLocale(locale: LocaleCode): string {
  return (
    LOCALE_OPTIONS.find((opt) => opt.code === locale)?.intlLocale ?? "en-US"
  );
}

function formatRelativeDateTimeForLocale(
  epochMs: number,
  locale: LocaleCode,
): string {
  const date = new Date(epochMs);
  const now = new Date();
  const intl = getIntlLocale(locale);
  const timePart = date.toLocaleTimeString(intl, {
    hour: "2-digit",
    minute: "2-digit",
  });

  const startOfToday = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate(),
  ).getTime();
  /* Calendar arithmetic, not 24 h: on daylight saving days a local day has 23 or 25 hours */
  const startOfYesterday = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() - 1,
  ).getTime();
  const targetDay = new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate(),
  ).getTime();

  if (targetDay === startOfToday) {
    return `${translate(locale, "common.today")}, ${timePart}`;
  }
  if (targetDay === startOfYesterday) {
    return `${translate(locale, "common.yesterday")}, ${timePart}`;
  }

  return date.toLocaleString(intl, {
    ...yearOptionFor(date),
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/* Dates outside the current year show their year, so entries from different years never look alike */
function yearOptionFor(date: Date): Intl.DateTimeFormatOptions {
  return date.getFullYear() !== new Date().getFullYear() ? { year: "numeric" } : {};
}

function formatShortDateForLocale(
  epochMs: number,
  locale: LocaleCode,
): string {
  const date = new Date(epochMs);
  return date.toLocaleDateString(getIntlLocale(locale), {
    ...yearOptionFor(date),
    month: "short",
    day: "numeric",
  });
}

export function useI18n() {
  const rawLang = useThemeStore((s) => s.settings.language);
  const locale = useMemo(() => normalizeLocaleCode(rawLang), [rawLang]);

  const t = useCallback(
    (key: TranslationKey, vars?: Record<string, string | number>): string =>
      translate(locale, key, vars),
    [locale],
  );

  const formatDateTime = useCallback(
    (epochMs: number): string => {
      const date = new Date(epochMs);
      return date.toLocaleString(getIntlLocale(locale), {
        ...yearOptionFor(date),
        month: "short",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      });
    },
    [locale],
  );

  const formatRelativeDateTime = useCallback(
    (epochMs: number): string =>
      formatRelativeDateTimeForLocale(epochMs, locale),
    [locale],
  );

  const formatShortDate = useCallback(
    (epochMs: number): string => formatShortDateForLocale(epochMs, locale),
    [locale],
  );

  return {
    locale,
    t,
    formatDateTime,
    formatRelativeDateTime,
    formatShortDate,
  };
}
