// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import { create } from "zustand";
import { extractErrorMessage, tauriClient } from "../ipc/tauriClient";
import type {
  Category,
  CategoryGroup,
  CategoryPlacementInput,
  NewCategoryGroupInput,
  NewCategoryInput,
  NewProjectInput,
  Project,
  UpdateCategoryGroupInput,
  UpdateCategoryInput,
  UpdateProjectInput,
  UpdateProjectThemeInput,
  VaultStatusInfo,
  WorkspaceStageMode,
} from "../types/workspace";

export type StructureModalMode = "channel" | "group";

function splitProjects(all: Project[]): { active: Project[]; archived: Project[] } {
  const active: Project[] = [];
  const archived: Project[] = [];
  for (const p of all) {
    if (p.isArchived) {
      archived.push(p);
    } else {
      active.push(p);
    }
  }
  return { active, archived };
}

function splitCategories(all: Category[]): { active: Category[]; archived: Category[] } {
  const active: Category[] = [];
  const archived: Category[] = [];
  for (const c of all) {
    if (c.isArchived) {
      archived.push(c);
    } else {
      active.push(c);
    }
  }
  return { active, archived };
}

interface ProjectStoreState {
  projects: Project[];
  archivedProjects: Project[];
  categoryGroups: CategoryGroup[];
  categories: Category[];
  archivedCategories: Category[];
  activeProjectId: string | null;
  activeCategoryId: string | null;
  stageMode: WorkspaceStageMode;
  vaultStatus: VaultStatusInfo | null;

  isAllProjectsModalOpen: boolean;
  isProjectModalOpen: boolean;
  editingProject: Project | null;

  isCategoryModalOpen: boolean;
  structureModalMode: StructureModalMode;
  defaultParentGroupId: string | null;
  editingCategory: Category | null;
  editingCategoryGroup: CategoryGroup | null;

  errorMessage: string | null;

  initializeWorkspace: (preferredProjectId?: string | null) => Promise<void>;
  refreshWorkspaceSilently: () => Promise<void>;
  selectProject: (projectId: string) => Promise<void>;
  setStageMode: (mode: WorkspaceStageMode) => void;
  selectCategory: (categoryId: string) => void;
  selectCategoryByName: (targetName: string) => boolean;
  openProjectPlanWindow: (projectId?: string | null) => Promise<void>;

  openAllProjectsModal: () => void;
  closeAllProjectsModal: () => void;

  openCreateProjectModal: () => void;
  openEditProjectModal: (project: Project) => void;
  closeProjectModal: () => void;
  createProject: (input: NewProjectInput) => Promise<Project>;
  updateProject: (input: UpdateProjectInput) => Promise<Project>;
  updateProjectTheme: (input: UpdateProjectThemeInput) => Promise<Project>;
  saveProjectOverview: (projectId: string, overviewMarkdown: string) => Promise<Project>;
  reorderProjects: (orderedIds: string[]) => Promise<void>;
  archiveProject: (projectId: string) => Promise<void>;
  unarchiveProject: (projectId: string) => Promise<void>;
  deleteProject: (projectId: string) => Promise<void>;

  openCreateCategoryModal: (defaultGroupId?: string | null) => void;
  openCreateCategoryGroupModal: () => void;
  openEditCategoryModal: (category: Category) => void;
  openEditCategoryGroupModal: (group: CategoryGroup) => void;
  closeCategoryModal: () => void;

  createCategory: (input: NewCategoryInput) => Promise<Category>;
  updateCategory: (input: UpdateCategoryInput) => Promise<Category>;
  archiveCategory: (category: Category) => Promise<void>;
  unarchiveCategory: (category: Category) => Promise<void>;
  toggleCategoryHighlighted: (category: Category) => Promise<void>;
  setCategoryColor: (categoryId: string, colorHex: string | null) => Promise<void>;
  setCategoryEntryCount: (categoryId: string, count: number) => void;
  deleteCategory: (categoryId: string) => Promise<void>;
  moveAndReorderCategories: (
    projectId: string,
    placements: CategoryPlacementInput[],
  ) => Promise<void>;

  createCategoryGroup: (input: NewCategoryGroupInput) => Promise<CategoryGroup>;
  updateCategoryGroup: (input: UpdateCategoryGroupInput) => Promise<CategoryGroup>;
  setCategoryGroupColor: (groupId: string, colorHex: string | null) => Promise<void>;
  toggleCategoryGroupCollapsed: (group: CategoryGroup) => Promise<void>;
  reorderCategoryGroups: (projectId: string, orderedGroupIds: string[]) => Promise<void>;
  deleteCategoryGroup: (groupId: string) => Promise<void>;

  openVaultInExplorer: () => Promise<void>;
  relocateVaultRoot: (newPath: string) => Promise<void>;
  clearError: () => void;
}

export const useProjectStore = create<ProjectStoreState>()((set, get) => ({
  projects: [],
  archivedProjects: [],
  categoryGroups: [],
  categories: [],
  archivedCategories: [],
  activeProjectId: null,
  activeCategoryId: null,
  stageMode: "overview",
  vaultStatus: null,

  isAllProjectsModalOpen: false,
  isProjectModalOpen: false,
  editingProject: null,

  isCategoryModalOpen: false,
  structureModalMode: "channel",
  defaultParentGroupId: null,
  editingCategory: null,
  editingCategoryGroup: null,

  errorMessage: null,

  initializeWorkspace: async (preferredProjectId = null) => {
    try {
      const [allProjects, vaultStatus] = await Promise.all([
        tauriClient.listProjects(true),
        tauriClient.getVaultStatus(),
      ]);
      const { active: projects, archived: archivedProjects } = splitProjects(allProjects);

      if (projects.length === 0) {
        set({
          projects: [],
          archivedProjects,
          categoryGroups: [],
          categories: [],
          archivedCategories: [],
          activeProjectId: null,
          activeCategoryId: null,
          stageMode: "overview",
          vaultStatus,
          errorMessage: null,
        });
        return;
      }

      const chosenProject =
        (preferredProjectId
          ? projects.find((p) => p.id === preferredProjectId)
          : null) ?? projects[0];

      const [categoryGroups, allCategories] = await Promise.all([
        tauriClient.listCategoryGroups(chosenProject.id),
        tauriClient.listCategories(chosenProject.id, true),
      ]);
      const { active: categories, archived: archivedCategories } =
        splitCategories(allCategories);
      const firstCat = categories[0] ?? null;

      set({
        projects,
        archivedProjects,
        categoryGroups,
        categories,
        archivedCategories,
        activeProjectId: chosenProject.id,
        activeCategoryId: firstCat ? firstCat.id : null,
        stageMode: firstCat ? "category" : "overview",
        vaultStatus,
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  refreshWorkspaceSilently: async () => {
    try {
      const allProjects = await tauriClient.listProjects(true);
      const { active: projects, archived: archivedProjects } = splitProjects(allProjects);
      const currentActiveId = get().activeProjectId;
      const activeProject =
        projects.find((p) => p.id === currentActiveId) ?? projects[0] ?? null;

      if (!activeProject) {
        set({
          projects: [],
          archivedProjects,
          categoryGroups: [],
          categories: [],
          archivedCategories: [],
          activeProjectId: null,
          activeCategoryId: null,
        });
        return;
      }

      const [categoryGroups, allCategories] = await Promise.all([
        tauriClient.listCategoryGroups(activeProject.id),
        tauriClient.listCategories(activeProject.id, true),
      ]);
      const { active: categories, archived: archivedCategories } =
        splitCategories(allCategories);

      const currentCatId = get().activeCategoryId;
      const stillHasCat = currentCatId
        ? categories.some((c) => c.id === currentCatId) ||
          archivedCategories.some((c) => c.id === currentCatId)
        : false;
      const fallbackCat = categories[0]?.id ?? null;

      set({
        projects,
        archivedProjects,
        categoryGroups,
        categories,
        archivedCategories,
        activeProjectId: activeProject.id,
        activeCategoryId: stillHasCat ? currentCatId : fallbackCat,
      });
    } catch {
      /* Silent when locked or transitioning */
    }
  },

  selectProject: async (projectId: string) => {
    try {
      const [categoryGroups, allCategories] = await Promise.all([
        tauriClient.listCategoryGroups(projectId),
        tauriClient.listCategories(projectId, true),
      ]);
      const { active: categories, archived: archivedCategories } =
        splitCategories(allCategories);
      const firstCat = categories[0] ?? null;
      set({
        activeProjectId: projectId,
        categoryGroups,
        categories,
        archivedCategories,
        activeCategoryId: firstCat ? firstCat.id : null,
        stageMode: firstCat ? "category" : "overview",
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  setStageMode: (mode: WorkspaceStageMode) => {
    set({ stageMode: mode });
  },

  selectCategory: (categoryId: string) => {
    set({
      activeCategoryId: categoryId,
      stageMode: "category",
    });
  },

  selectCategoryByName: (targetName: string) => {
    const normalized = targetName.trim().replace(/\s+/g, " ").toLowerCase();
    const match = get().categories.find((c) => c.nameNormalized === normalized);
    if (!match) {
      return false;
    }
    set({
      activeCategoryId: match.id,
      stageMode: "category",
    });
    return true;
  },

  openProjectPlanWindow: async (projectId = null) => {
    try {
      const targetId = projectId ?? get().activeProjectId;
      await tauriClient.openProjectPlanWindow(targetId);
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  openAllProjectsModal: () => set({ isAllProjectsModalOpen: true }),
  closeAllProjectsModal: () => set({ isAllProjectsModalOpen: false }),

  openCreateProjectModal: () => {
    set({ isProjectModalOpen: true, editingProject: null });
  },

  openEditProjectModal: (project: Project) => {
    set({ isProjectModalOpen: true, editingProject: project });
  },

  closeProjectModal: () => {
    set({ isProjectModalOpen: false, editingProject: null });
  },

  createProject: async (input: NewProjectInput) => {
    const created = await tauriClient.createProject(input);
    const [allProjects, categoryGroups, allCategories] = await Promise.all([
      tauriClient.listProjects(true),
      tauriClient.listCategoryGroups(created.id),
      tauriClient.listCategories(created.id, true),
    ]);
    const { active: projects, archived: archivedProjects } = splitProjects(allProjects);
    const { active: categories, archived: archivedCategories } =
      splitCategories(allCategories);
    const firstCat = categories[0] ?? null;
    set({
      projects,
      archivedProjects,
      categoryGroups,
      categories,
      archivedCategories,
      activeProjectId: created.id,
      activeCategoryId: firstCat ? firstCat.id : null,
      stageMode: firstCat ? "category" : "overview",
      isProjectModalOpen: false,
      editingProject: null,
      errorMessage: null,
    });
    return created;
  },

  updateProject: async (input: UpdateProjectInput) => {
    const updated = await tauriClient.updateProject(input);
    const allProjects = await tauriClient.listProjects(true);
    const { active: projects, archived: archivedProjects } = splitProjects(allProjects);
    set({
      projects,
      archivedProjects,
      isProjectModalOpen: false,
      editingProject: null,
      errorMessage: null,
    });
    return updated;
  },

  updateProjectTheme: async (input: UpdateProjectThemeInput) => {
    const updated = await tauriClient.updateProjectTheme(input);
    const projects = get().projects.map((p) => (p.id === updated.id ? updated : p));
    set({ projects, errorMessage: null });
    return updated;
  },

  saveProjectOverview: async (projectId: string, overviewMarkdown: string) => {
    const updated = await tauriClient.updateProjectOverview(projectId, overviewMarkdown);
    const projects = get().projects.map((p) => (p.id === updated.id ? updated : p));
    set({ projects, errorMessage: null });
    return updated;
  },

  reorderProjects: async (orderedIds: string[]) => {
    try {
      await tauriClient.reorderProjects(orderedIds);
      const allProjects = await tauriClient.listProjects(true);
      const { active: projects, archived: archivedProjects } = splitProjects(allProjects);
      set({ projects, archivedProjects, errorMessage: null });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  archiveProject: async (projectId: string) => {
    try {
      await tauriClient.setProjectArchived(projectId, true);
      const allProjects = await tauriClient.listProjects(true);
      const { active: projects, archived: archivedProjects } = splitProjects(allProjects);
      const currentActive = get().activeProjectId;

      if (currentActive === projectId) {
        const nextProj = projects[0] ?? null;
        if (nextProj) {
          const [categoryGroups, allCategories] = await Promise.all([
            tauriClient.listCategoryGroups(nextProj.id),
            tauriClient.listCategories(nextProj.id, true),
          ]);
          const { active: categories, archived: archivedCategories } =
            splitCategories(allCategories);
          const firstCat = categories[0] ?? null;
          set({
            projects,
            archivedProjects,
            categoryGroups,
            categories,
            archivedCategories,
            activeProjectId: nextProj.id,
            activeCategoryId: firstCat ? firstCat.id : null,
            stageMode: firstCat ? "category" : "overview",
            errorMessage: null,
          });
        } else {
          set({
            projects: [],
            archivedProjects,
            categoryGroups: [],
            categories: [],
            archivedCategories: [],
            activeProjectId: null,
            activeCategoryId: null,
            stageMode: "overview",
            errorMessage: null,
          });
        }
      } else {
        set({ projects, archivedProjects, errorMessage: null });
      }
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  unarchiveProject: async (projectId: string) => {
    try {
      await tauriClient.setProjectArchived(projectId, false);
      const allProjects = await tauriClient.listProjects(true);
      const { active: projects, archived: archivedProjects } = splitProjects(allProjects);
      const [categoryGroups, allCategories] = await Promise.all([
        tauriClient.listCategoryGroups(projectId),
        tauriClient.listCategories(projectId, true),
      ]);
      const { active: categories, archived: archivedCategories } =
        splitCategories(allCategories);
      const firstCat = categories[0] ?? null;
      set({
        projects,
        archivedProjects,
        categoryGroups,
        categories,
        archivedCategories,
        activeProjectId: projectId,
        activeCategoryId: firstCat ? firstCat.id : null,
        stageMode: firstCat ? "category" : "overview",
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  deleteProject: async (projectId: string) => {
    /* The backend refuses before anything is deleted, for example while a file is in use */
    try {
      await tauriClient.deleteProject(projectId);
      const allProjects = await tauriClient.listProjects(true);
      const { active: projects, archived: archivedProjects } = splitProjects(allProjects);
      const currentActive = get().activeProjectId;

      if (currentActive === projectId) {
        const nextProj = projects[0] ?? null;
        if (nextProj) {
          const [categoryGroups, allCategories] = await Promise.all([
            tauriClient.listCategoryGroups(nextProj.id),
            tauriClient.listCategories(nextProj.id, true),
          ]);
          const { active: categories, archived: archivedCategories } =
            splitCategories(allCategories);
          const firstCat = categories[0] ?? null;
          set({
            projects,
            archivedProjects,
            categoryGroups,
            categories,
            archivedCategories,
            activeProjectId: nextProj.id,
            activeCategoryId: firstCat ? firstCat.id : null,
            stageMode: firstCat ? "category" : "overview",
            errorMessage: null,
          });
        } else {
          set({
            projects: [],
            archivedProjects,
            categoryGroups: [],
            categories: [],
            archivedCategories: [],
            activeProjectId: null,
            activeCategoryId: null,
            stageMode: "overview",
            errorMessage: null,
          });
        }
      } else {
        set({ projects, archivedProjects, errorMessage: null });
      }
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  openCreateCategoryModal: (defaultGroupId = null) => {
    set({
      isCategoryModalOpen: true,
      structureModalMode: "channel",
      defaultParentGroupId: defaultGroupId,
      editingCategory: null,
      editingCategoryGroup: null,
    });
  },

  openCreateCategoryGroupModal: () => {
    set({
      isCategoryModalOpen: true,
      structureModalMode: "group",
      defaultParentGroupId: null,
      editingCategory: null,
      editingCategoryGroup: null,
    });
  },

  openEditCategoryModal: (category: Category) => {
    set({
      isCategoryModalOpen: true,
      structureModalMode: "channel",
      defaultParentGroupId: category.groupId,
      editingCategory: category,
      editingCategoryGroup: null,
    });
  },

  openEditCategoryGroupModal: (group: CategoryGroup) => {
    set({
      isCategoryModalOpen: true,
      structureModalMode: "group",
      defaultParentGroupId: null,
      editingCategory: null,
      editingCategoryGroup: group,
    });
  },

  closeCategoryModal: () => {
    set({
      isCategoryModalOpen: false,
      defaultParentGroupId: null,
      editingCategory: null,
      editingCategoryGroup: null,
    });
  },

  createCategory: async (input: NewCategoryInput) => {
    const created = await tauriClient.createCategory(input);
    const [categoryGroups, allCategories] = await Promise.all([
      tauriClient.listCategoryGroups(input.projectId),
      tauriClient.listCategories(input.projectId, true),
    ]);
    const { active: categories, archived: archivedCategories } =
      splitCategories(allCategories);
    set({
      categoryGroups,
      categories,
      archivedCategories,
      activeCategoryId: created.id,
      stageMode: "category",
      isCategoryModalOpen: false,
      editingCategory: null,
      editingCategoryGroup: null,
      errorMessage: null,
    });
    return created;
  },

  updateCategory: async (input: UpdateCategoryInput) => {
    const updated = await tauriClient.updateCategory(input);
    const [categoryGroups, allCategories] = await Promise.all([
      tauriClient.listCategoryGroups(updated.projectId),
      tauriClient.listCategories(updated.projectId, true),
    ]);
    const { active: categories, archived: archivedCategories } =
      splitCategories(allCategories);
    set({
      categoryGroups,
      categories,
      archivedCategories,
      isCategoryModalOpen: false,
      editingCategory: null,
      editingCategoryGroup: null,
      errorMessage: null,
    });
    return updated;
  },

  archiveCategory: async (category: Category) => {
    try {
      await tauriClient.updateCategory({
        id: category.id,
        name: category.name,
        groupId: category.groupId,
        colorHex: category.colorHex,
        isHighlighted: category.isHighlighted,
        sortOrder: category.sortOrder,
        isArchived: true,
      });
      const allCategories = await tauriClient.listCategories(category.projectId, true);
      const { active: categories, archived: archivedCategories } =
        splitCategories(allCategories);
      const wasActive = get().activeCategoryId === category.id;
      const nextCat = categories[0] ?? null;
      set({
        categories,
        archivedCategories,
        activeCategoryId: wasActive
          ? nextCat
            ? nextCat.id
            : null
          : get().activeCategoryId,
        stageMode: wasActive
          ? nextCat
            ? "category"
            : "overview"
          : get().stageMode,
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  unarchiveCategory: async (category: Category) => {
    try {
      const updated = await tauriClient.updateCategory({
        id: category.id,
        name: category.name,
        groupId: category.groupId,
        colorHex: category.colorHex,
        isHighlighted: category.isHighlighted,
        sortOrder: category.sortOrder,
        isArchived: false,
      });
      const allCategories = await tauriClient.listCategories(category.projectId, true);
      const { active: categories, archived: archivedCategories } =
        splitCategories(allCategories);
      set({
        categories,
        archivedCategories,
        activeCategoryId: updated.id,
        stageMode: "category",
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  toggleCategoryHighlighted: async (category: Category) => {
    try {
      const updated = await tauriClient.setCategoryHighlighted(
        category.id,
        !category.isHighlighted,
      );
      set({
        categories: get().categories.map((c) =>
          c.id === updated.id ? updated : c,
        ),
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  setCategoryColor: async (categoryId: string, colorHex: string | null) => {
    try {
      const updated = await tauriClient.setCategoryColor(categoryId, colorHex);
      set({
        categories: get().categories.map((c) =>
          c.id === updated.id ? updated : c,
        ),
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  setCategoryEntryCount: (categoryId: string, count: number) => {
    set({
      categories: get().categories.map((c) =>
        c.id === categoryId ? { ...c, entryCount: count } : c,
      ),
      archivedCategories: get().archivedCategories.map((c) =>
        c.id === categoryId ? { ...c, entryCount: count } : c,
      ),
    });
  },

  deleteCategory: async (categoryId: string) => {
    const activeProjectId = get().activeProjectId;
    try {
      await tauriClient.deleteCategory(categoryId);
      if (!activeProjectId) {
        set({ errorMessage: null });
        return;
      }
      const allCategories = await tauriClient.listCategories(activeProjectId, true);
      const { active: categories, archived: archivedCategories } =
        splitCategories(allCategories);
      const wasActive = get().activeCategoryId === categoryId;
      const nextCat = categories[0] ?? null;

      set({
        categories,
        archivedCategories,
        activeCategoryId: wasActive
          ? nextCat
            ? nextCat.id
            : null
          : get().activeCategoryId,
        stageMode: wasActive
          ? nextCat
            ? "category"
            : "overview"
          : get().stageMode,
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  moveAndReorderCategories: async (
    projectId: string,
    placements: CategoryPlacementInput[],
  ) => {
    try {
      const categories = await tauriClient.moveAndReorderCategories(projectId, placements);
      set({ categories, errorMessage: null });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  createCategoryGroup: async (input: NewCategoryGroupInput) => {
    const created = await tauriClient.createCategoryGroup(input);
    const categoryGroups = await tauriClient.listCategoryGroups(input.projectId);
    set({
      categoryGroups,
      isCategoryModalOpen: false,
      editingCategory: null,
      editingCategoryGroup: null,
      errorMessage: null,
    });
    return created;
  },

  updateCategoryGroup: async (input: UpdateCategoryGroupInput) => {
    const updated = await tauriClient.updateCategoryGroup(input);
    const categoryGroups = await tauriClient.listCategoryGroups(updated.projectId);
    set({
      categoryGroups,
      isCategoryModalOpen: false,
      editingCategory: null,
      editingCategoryGroup: null,
      errorMessage: null,
    });
    return updated;
  },

  setCategoryGroupColor: async (groupId: string, colorHex: string | null) => {
    try {
      const updated = await tauriClient.setCategoryGroupColor(groupId, colorHex);
      set({
        categoryGroups: get().categoryGroups.map((g) =>
          g.id === updated.id ? updated : g,
        ),
        errorMessage: null,
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  toggleCategoryGroupCollapsed: async (group: CategoryGroup) => {
    try {
      const updated = await tauriClient.setCategoryGroupCollapsed(
        group.id,
        !group.isCollapsed,
      );
      set({
        categoryGroups: get().categoryGroups.map((g) =>
          g.id === updated.id ? updated : g,
        ),
      });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  reorderCategoryGroups: async (projectId: string, orderedGroupIds: string[]) => {
    try {
      const categoryGroups = await tauriClient.reorderCategoryGroups(
        projectId,
        orderedGroupIds,
      );
      set({ categoryGroups, errorMessage: null });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  deleteCategoryGroup: async (groupId: string) => {
    const activeProjectId = get().activeProjectId;
    try {
      await tauriClient.deleteCategoryGroup(groupId);
      if (!activeProjectId) {
        set({ errorMessage: null });
        return;
      }
      const [categoryGroups, allCategories] = await Promise.all([
        tauriClient.listCategoryGroups(activeProjectId),
        tauriClient.listCategories(activeProjectId, true),
      ]);
      const { active: categories, archived: archivedCategories } =
        splitCategories(allCategories);
      set({ categoryGroups, categories, archivedCategories, errorMessage: null });
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  openVaultInExplorer: async () => {
    try {
      await tauriClient.openVaultFolder();
    } catch (err) {
      set({ errorMessage: extractErrorMessage(err) });
    }
  },

  relocateVaultRoot: async (newPath: string) => {
    const vaultStatus = await tauriClient.relocateVaultRoot(newPath);
    set({ vaultStatus });
    await get().initializeWorkspace();
  },

  clearError: () => set({ errorMessage: null }),
}));
