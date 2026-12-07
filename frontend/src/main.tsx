// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import { FloatNoteApp } from "./floatNotes/FloatNoteApp";
import "./styles/tokens.css";
import "./styles/reset.css";
import "./styles/layout.css";
import "./styles/components.css";
import "./styles/float-notes.css";

/* Floating note windows load the same page with ?window=float_note&noteId=<id> */
const isFloatNoteWindow =
  new URLSearchParams(window.location.search).get("window") === "float_note";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {isFloatNoteWindow ? <FloatNoteApp /> : <App />}
  </React.StrictMode>,
);
