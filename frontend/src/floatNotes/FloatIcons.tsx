// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

/* Local inline SVG icons of floating notes (no external assets) */

import React from "react";
import type { IconProps } from "../components/icons/LocalIcons";
import type { PluginViewIcon } from "./types";

const Svg: React.FC<IconProps & { children: React.ReactNode }> = ({
  size = 14,
  className,
  children,
}) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="2"
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    aria-hidden="true"
  >
    {children}
  </svg>
);

export const NoteIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M5 3h10l4 4v14H5z" />
    <path d="M15 3v4h4" />
    <line x1="8" y1="12" x2="16" y2="12" />
    <line x1="8" y1="16" x2="13" y2="16" />
  </Svg>
);

export const OpacityIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <circle cx="12" cy="12" r="9" />
    <path d="M12 3a9 9 0 0 1 0 18z" fill="currentColor" stroke="none" />
  </Svg>
);

export const DuplicateIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <rect x="9" y="9" width="12" height="12" />
    <path d="M5 15H3V3h12v2" />
  </Svg>
);

export const WorkbenchIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <rect x="3" y="4" width="18" height="16" />
    <line x1="10" y1="4" x2="10" y2="20" />
    <line x1="13" y1="9" x2="18" y2="9" />
    <line x1="13" y1="13" x2="18" y2="13" />
  </Svg>
);

export const CanvasIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <rect x="3" y="4" width="9" height="8" />
    <rect x="14" y="7" width="7" height="6" />
    <rect x="6" y="14" width="8" height="6" />
  </Svg>
);

export const BoardIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <rect x="3" y="3" width="18" height="18" />
    <rect x="6" y="6" width="5" height="5" />
    <circle cx="16" cy="15" r="3" />
    <path d="M11 9l3 4" />
  </Svg>
);

export const ListViewIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <line x1="9" y1="6" x2="20" y2="6" />
    <line x1="9" y1="12" x2="20" y2="12" />
    <line x1="9" y1="18" x2="20" y2="18" />
    <circle cx="4.5" cy="6" r="1" />
    <circle cx="4.5" cy="12" r="1" />
    <circle cx="4.5" cy="18" r="1" />
  </Svg>
);

export const GridViewIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <rect x="3" y="3" width="7" height="7" />
    <rect x="14" y="3" width="7" height="7" />
    <rect x="3" y="14" width="7" height="7" />
    <rect x="14" y="14" width="7" height="7" />
  </Svg>
);

export const ChartViewIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <line x1="4" y1="20" x2="20" y2="20" />
    <rect x="6" y="11" width="3" height="9" />
    <rect x="11" y="6" width="3" height="14" />
    <rect x="16" y="14" width="3" height="6" />
  </Svg>
);

export const PenViewIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M4 20l4-1L19 8l-3-3L5 16z" />
    <line x1="14" y1="7" x2="17" y2="10" />
  </Svg>
);

export const BoldIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M7 4h6a4 4 0 0 1 0 8H7z" />
    <path d="M7 12h7a4 4 0 0 1 0 8H7z" />
  </Svg>
);

export const HashIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <line x1="9" y1="3" x2="7" y2="21" />
    <line x1="17" y1="3" x2="15" y2="21" />
    <line x1="4" y1="9" x2="20" y2="9" />
    <line x1="3" y1="15" x2="19" y2="15" />
  </Svg>
);

export const PlugIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M9 2v5M15 2v5" />
    <path d="M6 7h12v4a6 6 0 0 1-12 0z" />
    <path d="M12 17v5" />
  </Svg>
);

export const FitIcon: React.FC<IconProps> = (p) => (
  <Svg {...p}>
    <path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />
  </Svg>
);

export const PluginViewGlyph: React.FC<IconProps & { icon: PluginViewIcon }> = ({
  icon,
  ...p
}) => {
  switch (icon) {
    case "board":
      return <BoardIcon {...p} />;
    case "canvas":
      return <CanvasIcon {...p} />;
    case "list":
      return <ListViewIcon {...p} />;
    case "grid":
      return <GridViewIcon {...p} />;
    case "chart":
      return <ChartViewIcon {...p} />;
    case "pen":
      return <PenViewIcon {...p} />;
    default:
      return <BoardIcon {...p} />;
  }
};
