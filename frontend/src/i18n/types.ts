// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

export type LocaleCode =
  | "en"
  | "de"
  | "es"
  | "fr"
  | "it"
  | "pt"
  | "nl"
  | "pl"
  | "tr"
  | "ru"
  | "ja"
  | "zh";

export interface LocaleOption {
  code: LocaleCode;
  nativeName: string;
  intlLocale: string;
}

export const LOCALE_OPTIONS: LocaleOption[] = [
  { code: "en", nativeName: "English", intlLocale: "en-US" },
  { code: "de", nativeName: "Deutsch", intlLocale: "de-DE" },
  { code: "es", nativeName: "Español", intlLocale: "es-ES" },
  { code: "fr", nativeName: "Français", intlLocale: "fr-FR" },
  { code: "it", nativeName: "Italiano", intlLocale: "it-IT" },
  { code: "pt", nativeName: "Português", intlLocale: "pt-BR" },
  { code: "nl", nativeName: "Nederlands", intlLocale: "nl-NL" },
  { code: "pl", nativeName: "Polski", intlLocale: "pl-PL" },
  { code: "tr", nativeName: "Türkçe", intlLocale: "tr-TR" },
  { code: "ru", nativeName: "Русский", intlLocale: "ru-RU" },
  { code: "ja", nativeName: "日本語", intlLocale: "ja-JP" },
  { code: "zh", nativeName: "简体中文", intlLocale: "zh-CN" },
];

export function normalizeLocaleCode(raw?: string | null): LocaleCode {
  const lower = (raw ?? "").trim().toLowerCase().split("-")[0];
  const found = LOCALE_OPTIONS.find((opt) => opt.code === lower);
  return found ? found.code : "en";
}
