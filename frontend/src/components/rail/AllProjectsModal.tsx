// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useMemo, useState } from "react";
import { useI18n } from "../../i18n";
import { toLocalAssetUrl } from "../../ipc/tauriClient";
import { useDeleteConfirmStore } from "../../stores/useDeleteConfirmStore";
import { useProjectStore } from "../../stores/useProjectStore";
import {
  buildProjectBadgeGradient,
  pickReadableForeground,
} from "../../theme/applyThemeVariables";
import {
  CloseIcon,
  PlusIcon,
  RestoreIcon,
  SearchIcon,
  TrashIcon,
} from "../icons/LocalIcons";

export const AllProjectsModal: React.FC = () => {
  const { t } = useI18n();
  const isOpen = useProjectStore((s) => s.isAllProjectsModalOpen);
  const projects = useProjectStore((s) => s.projects);
  const archivedProjects = useProjectStore((s) => s.archivedProjects);
  const activeProjectId = useProjectStore((s) => s.activeProjectId);

  const closeAllProjectsModal = useProjectStore((s) => s.closeAllProjectsModal);
  const selectProject = useProjectStore((s) => s.selectProject);
  const openCreateProjectModal = useProjectStore((s) => s.openCreateProjectModal);
  const unarchiveProject = useProjectStore((s) => s.unarchiveProject);
  const deleteProject = useProjectStore((s) => s.deleteProject);
  const requestDeleteConfirm = useDeleteConfirmStore((s) => s.requestDeleteConfirm);

  const [query, setQuery] = useState("");
  const [tab, setTab] = useState<"active" | "archived">("active");

  useEffect(() => {
    if (isOpen) {
      setQuery("");
      setTab("active");
    }
  }, [isOpen]);

  const list = tab === "active" ? projects : archivedProjects;

  const filteredProjects = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) {
      return list;
    }
    return list.filter(
      (p) =>
        p.name.toLowerCase().includes(q) ||
        p.initials.toLowerCase().includes(q),
    );
  }, [list, query]);

  if (!isOpen) {
    return null;
  }

  return (
    <div className="modal-backdrop" onClick={closeAllProjectsModal}>
      <div
        className="modal-card all-projects-modal"
        style={{ maxWidth: "460px" }}
        role="dialog"
        aria-modal="true"
        aria-label={t("allProjects.title")}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <h2 className="modal-title">{t("allProjects.title")}</h2>
          <button
            type="button"
            className="icon-action-btn"
            aria-label={t("common.close")}
            onClick={closeAllProjectsModal}
          >
            <CloseIcon size={15} />
          </button>
        </div>

        <div className="modal-body" style={{ gap: "10px" }}>
          <div className="all-projects-search-box">
            <SearchIcon size={14} />
            <input
              type="text"
              className="all-projects-search-input"
              placeholder={t("allProjects.searchPlaceholder")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              autoFocus
            />
            {query && (
              <button
                type="button"
                className="icon-action-btn"
                style={{ width: "20px", height: "20px" }}
                aria-label={t("common.close")}
                onClick={() => setQuery("")}
              >
                <CloseIcon size={11} />
              </button>
            )}
          </div>

          {archivedProjects.length > 0 && (
            <div className="segmented-tabs" style={{ width: "fit-content" }}>
              <button
                type="button"
                className={`segmented-tab-btn ${tab === "active" ? "is-active" : ""}`}
                onClick={() => setTab("active")}
              >
                {t("common.active")} ({projects.length})
              </button>
              <button
                type="button"
                className={`segmented-tab-btn ${tab === "archived" ? "is-active" : ""}`}
                onClick={() => setTab("archived")}
              >
                {t("common.archived")} ({archivedProjects.length})
              </button>
            </div>
          )}

          {tab === "archived" && (
            <div className="form-helper">{t("allProjects.archivedHint")}</div>
          )}

          <div className="all-projects-list">
            {filteredProjects.length === 0 ? (
              <div className="all-projects-empty">
                {tab === "active"
                  ? t("allProjects.emptyActive")
                  : t("allProjects.emptyArchived")}
              </div>
            ) : (
              filteredProjects.map((project) => {
                const isActive =
                  tab === "active" && project.id === activeProjectId;
                return (
                  <div
                    key={project.id}
                    className={`all-projects-row ${isActive ? "is-active" : ""}`}
                    onClick={() => {
                      if (tab === "active") {
                        void selectProject(project.id);
                        closeAllProjectsModal();
                      }
                    }}
                  >
                    <div
                      className="all-projects-avatar"
                      style={{
                        background: project.iconImagePath
                          ? "transparent"
                          : buildProjectBadgeGradient(project.iconBgHex),
                        color: pickReadableForeground(project.iconBgHex),
                      }}
                    >
                      {project.iconImagePath ? (
                        <img
                          src={toLocalAssetUrl(project.iconImagePath)}
                          alt={project.name}
                          className="rail-project-img"
                        />
                      ) : (
                        <span>{project.initials}</span>
                      )}
                    </div>

                    <div className="all-projects-row-name">{project.name}</div>

                    {tab === "archived" && (
                      <div
                        className="all-projects-row-actions"
                        onClick={(e) => e.stopPropagation()}
                      >
                        <button
                          type="button"
                          className="composer-mini-btn"
                          title={t("allProjects.restoreProject")}
                          onClick={() => {
                            void unarchiveProject(project.id);
                            closeAllProjectsModal();
                          }}
                        >
                          <RestoreIcon size={12} />
                          <span>{t("allProjects.restoreProject")}</span>
                        </button>
                        <button
                          type="button"
                          className="icon-action-btn is-danger"
                          title={t("sidebar.deleteProject")}
                          onClick={() => {
                            requestDeleteConfirm({
                              title: t("deleteConfirm.projectTitle"),
                              targetName: project.name,
                              description: t("deleteConfirm.projectDesc", {
                                name: project.name,
                              }),
                              confirmLabel: t("deleteConfirm.projectConfirm"),
                              severity: "critical",
                              onConfirm: () => deleteProject(project.id),
                            });
                          }}
                        >
                          <TrashIcon size={13} />
                        </button>
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>
        </div>

        <div className="modal-footer">
          <button
            type="button"
            className="btn-primary-gold"
            onClick={() => {
              closeAllProjectsModal();
              openCreateProjectModal();
            }}
          >
            <PlusIcon size={14} />
            <span>{t("allProjects.newProject")}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
