// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useContextMenuStore } from "../../stores/useContextMenuStore";
import { hexToRgba } from "../../theme/applyThemeVariables";
import { CheckIcon, EditIcon } from "../icons/LocalIcons";

export const FluentContextMenu: React.FC = () => {
  const isOpen = useContextMenuStore((s) => s.isOpen);
  const rawX = useContextMenuStore((s) => s.x);
  const rawY = useContextMenuStore((s) => s.y);
  const placement = useContextMenuStore((s) => s.placement);
  const variant = useContextMenuStore((s) => s.variant);
  const title = useContextMenuStore((s) => s.title);
  const items = useContextMenuStore((s) => s.items);
  const closeContextMenu = useContextMenuStore((s) => s.closeContextMenu);

  const menuRef = useRef<HTMLDivElement | null>(null);
  const [coords, setCoords] = useState<{ left: number; top: number }>({
    left: rawX,
    top: rawY,
  });

  useLayoutEffect(() => {
    if (!isOpen) {
      return;
    }
    const el = menuRef.current;
    if (!el) {
      setCoords({ left: rawX, top: rawY });
      return;
    }
    const rect = el.getBoundingClientRect();
    const pad = 8;
    const clampedLeft = Math.max(
      pad,
      Math.min(rawX, window.innerWidth - rect.width - pad),
    );
    const desiredTop = placement === "up" ? rawY - rect.height : rawY;
    const clampedTop = Math.max(
      pad,
      Math.min(desiredTop, window.innerHeight - rect.height - pad),
    );
    setCoords({ left: clampedLeft, top: clampedTop });
  }, [isOpen, rawX, rawY, placement, items.length]);

  useEffect(() => {
    if (!isOpen) {
      return;
    }

    const onMouseDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        closeContextMenu();
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        closeContextMenu();
      }
    };
    const onDismiss = () => closeContextMenu();

    window.addEventListener("mousedown", onMouseDown);
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("resize", onDismiss);
    window.addEventListener("blur", onDismiss);
    window.addEventListener("scroll", onDismiss, true);

    return () => {
      window.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("resize", onDismiss);
      window.removeEventListener("blur", onDismiss);
      window.removeEventListener("scroll", onDismiss, true);
    };
  }, [isOpen, closeContextMenu]);

  if (!isOpen || items.length === 0) {
    return null;
  }

  return (
    <div
      ref={menuRef}
      role="menu"
      className={`fluent-context-menu ${variant === "compact-picker" ? "is-compact-picker" : ""}`}
      style={{ left: `${coords.left}px`, top: `${coords.top}px` }}
      onContextMenu={(e) => e.preventDefault()}
    >
      {title && <div className="fluent-ctx-header">{title}</div>}

      {items.map((item) => (
        <React.Fragment key={item.id}>
          {item.separatorBefore && <div className="fluent-ctx-sep" />}
          {item.sectionLabel && (
            <div className="fluent-ctx-section">{item.sectionLabel}</div>
          )}
          <div key={item.id} className="fluent-ctx-row">
            <button
              type="button"
              role="menuitem"
              disabled={item.disabled}
              className={`fluent-ctx-item ${item.danger ? "is-danger" : ""}`}
              onClick={() => {
                if (item.disabled) {
                  return;
                }
                closeContextMenu();
                item.onSelect();
              }}
            >
              <span className="fluent-ctx-item-left">
                <span className="fluent-ctx-check">
                  {item.checked ? <CheckIcon size={12} /> : null}
                </span>
                {item.dotColor && (
                  <span
                    className="fluent-ctx-dot"
                    style={{ backgroundColor: item.dotColor }}
                  />
                )}
                {item.badgeSymbol && (
                  <span
                    className="fluent-ctx-symbol"
                    style={
                      item.dotColor
                        ? {
                            color: item.dotColor,
                            backgroundColor: hexToRgba(item.dotColor, 0.16),
                            borderColor: hexToRgba(item.dotColor, 0.38),
                          }
                        : undefined
                    }
                  >
                    {item.badgeSymbol}
                  </span>
                )}
                <span>{item.label}</span>
              </span>
              {item.shortcut && (
                <span className="fluent-ctx-shortcut">{item.shortcut}</span>
              )}
            </button>
            {item.secondaryAction && (
              <button
                type="button"
                className="fluent-ctx-secondary-btn"
                title={item.secondaryAction.title}
                aria-label={item.secondaryAction.title}
                onClick={(e) => {
                  e.stopPropagation();
                  closeContextMenu();
                  item.secondaryAction?.onClick();
                }}
              >
                <EditIcon size={12} />
              </button>
            )}
          </div>
        </React.Fragment>
      ))}
    </div>
  );
};
