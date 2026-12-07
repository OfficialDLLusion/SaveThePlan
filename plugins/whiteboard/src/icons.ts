// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Inline stroke icons (24 x 24), built with DOM calls only.

const ICONS: Record<string, string[]> = {
  select: ["M5 3l14 8-6 2-2 6z"],
  hand: ["M8 13V5.5a1.5 1.5 0 0 1 3 0V12", "M11 11V4.5a1.5 1.5 0 0 1 3 0V12", "M14 11V6.5a1.5 1.5 0 0 1 3 0V14a6 6 0 0 1-6 6h-1a6 6 0 0 1-5-2.7l-2.5-4a1.5 1.5 0 0 1 2.5-1.6L8 14"],
  sticky: ["M4 4h16v11l-5 5H4z", "M15 20v-5h5"],
  text: ["M5 6V4h14v2", "M12 4v16", "M9 20h6"],
  shape: ["M3 14h8v7H3z", "M17 3l4 7h-8z", "M17 21a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7"],
  connector: ["M5 19L19 5", "M13 5h6v6", "M5 21a2 2 0 1 0 0-4 2 2 0 0 0 0 4"],
  pen: ["M4 20l4-1L19 8l-3-3L5 16z", "M14 7l3 3"],
  frame: ["M7 3v18", "M17 3v18", "M3 7h18", "M3 17h18"],
  image: ["M3 4h18v16H3z", "M8.5 10a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3", "M21 15l-5-5L5 20"],
  rect: ["M4 6h16v12H4z"],
  rounded: ["M8 6h8a4 4 0 0 1 4 4v4a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4v-4a4 4 0 0 1 4-4"],
  ellipse: ["M12 18c4.4 0 8-2.7 8-6s-3.6-6-8-6-8 2.7-8 6 3.6 6 8 6"],
  diamond: ["M12 3l9 9-9 9-9-9z"],
  triangle: ["M12 4l9 16H3z"],
  zoomIn: ["M5 12h14", "M12 5v14"],
  zoomOut: ["M5 12h14"],
  fit: ["M4 9V4h5", "M20 9V4h-5", "M4 15v5h5", "M20 15v5h-5"],
  undo: ["M9 14L4 9l5-5", "M4 9h11a5 5 0 0 1 0 10h-4"],
  redo: ["M15 14l5-5-5-5", "M20 9H9a5 5 0 0 0 0 10h4"],
  more: ["M6 12h.01", "M12 12h.01", "M18 12h.01"],
  toFront: ["M8 8h12v12H8z", "M4 4h10v2", "M4 4v10h2"],
  toBack: ["M4 4h12v12H4z", "M18 10h2v10H10v-2"],
  duplicate: ["M9 9h12v12H9z", "M5 15H3V3h12v2"],
  lock: ["M5 11h14v10H5z", "M8 11V7a4 4 0 0 1 8 0v4"],
  unlock: ["M5 11h14v10H5z", "M8 11V7a4 4 0 0 1 7.5-2"],
  trash: ["M3 6h18", "M8 6V4h8v2", "M6 6l1 14h10l1-14"],
  bold: ["M7 4h6a4 4 0 0 1 0 8H7z", "M7 12h7a4 4 0 0 1 0 8H7z"],
  alignLeft: ["M4 6h16", "M4 10h10", "M4 14h16", "M4 18h10"],
  alignCenter: ["M4 6h16", "M7 10h10", "M4 14h16", "M7 18h10"],
  alignRight: ["M4 6h16", "M10 10h10", "M4 14h16", "M10 18h10"],
  straight: ["M4 20L20 4"],
  elbow: ["M4 20v-8h16V4"],
  curve: ["M4 20C4 8 20 16 20 4"],
  startArrow: ["M20 12H4", "M9 7l-5 5 5 5"],
  endArrow: ["M4 12h16", "M15 7l5 5-5 5"],
  dashed: ["M3 12h4", "M10 12h4", "M17 12h4"],
  smaller: ["M6 12h12"],
  larger: ["M6 12h12", "M12 6v12"],
  noFill: ["M4 4h16v16H4z", "M4 20L20 4"],
};

const SVG_NS = "http://www.w3.org/2000/svg";

export function icon(name: string, size = 16): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "2");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  for (const d of ICONS[name] ?? []) {
    const p = document.createElementNS(SVG_NS, "path");
    p.setAttribute("d", d);
    svg.appendChild(p);
  }
  return svg;
}

export function svgEl<K extends keyof SVGElementTagNameMap>(tag: K): SVGElementTagNameMap[K] {
  return document.createElementNS(SVG_NS, tag);
}
