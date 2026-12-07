// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Entry point of the Whiteboard plugin view.

import { Board } from "./board";
import { Bridge } from "./bridge";

const root = document.getElementById("app");
if (root) {
  const board = new Board(root);
  const bridge = new Bridge({
    init: (doc, images, readOnly, theme, locale) => board.init(doc, images, readOnly, theme, locale),
    replaceItems: (items) => board.replaceItems(items),
    getItems: () => board.getItems(),
    getView: () => board.getView(),
    images: (list) => board.setImages(list),
    imageData: (id, mime, data) => board.imageData(id, mime, data),
    imageError: (id) => board.imageError(id),
    dropped: (ids, x, y) => board.dropped(ids, x, y),
    theme: (theme) => board.applyTheme(theme),
    locale: (locale) => board.setLocale(locale),
    status: (status, message) => board.setStatus(status, message),
  });
  board.setBridge(bridge);
  bridge.start();
}
