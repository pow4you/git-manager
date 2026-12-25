// The menus of the toolbar's buttons: a few things that belong to each one. The branch has the menu it
// has everywhere else, and so has a repository, in the toolbar and in its picker.
import type { LinkedWorktree, RepoEntry, Settings } from "@/api";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useMenuStore } from "@/stores/menu";
import { useUiStore } from "@/stores/ui";
import { useAppVM } from "@/viewmodels/app";
import { useBranchesVM } from "@/viewmodels/branches";
import { useForgeVM } from "@/viewmodels/forge";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useSyncVM } from "@/viewmodels/sync";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { blocked, commitsItems, pullItem, pushItem, requestItem, updateItem } from "./branch";
import { copyLink, copyMenu, copyOne, openOnForge } from "./copy";
import { ICONS } from "./icons";
import { openInItems } from "./openIn";
import type { MenuEntry } from "./types";
import { worktreeItems } from "./worktree";
import { after, asItems, sub, tidy } from "./types";

/** The one menu of a repository. `url` is its page on GitHub or GitLab. */
function repoItems(r: RepoEntry, url: string | null): MenuEntry[] {
  const app = useAppVM();
  const repos = useRepositoriesVM();
  const open = repos.current?.path === r.path;
  const favourite = repos.picker.isFavourite(r);
  return tidy([
    ...(open ? [] : [{ icon: ICONS.openRepo, label: t("menus.repo.open"), run: () => void repos.open(r) }]),
    ...sub(
      ICONS.openIn,
      t("menus.openIn.title"),
      openInItems({ ide: () => app.openInIde(r.path), terminal: () => app.openInTerminal(r.path), folder: () => app.openFolder(r.path) }),
    ),
    ...openOnForge(url),
    ...copyMenu(copyOne(t("menus.copy.path"), r.path), copyLink(url)),
    "separator",
    ...(open ? [{ icon: ICONS.health, label: t("menus.app.health"), run: () => useDialogsStore().open("health") }] : []),
    {
      icon: ICONS.favourite,
      label: t(favourite ? "menus.branch.unfavourite" : "menus.branch.favourite"),
      run: () => repos.picker.toggleFavourite(r),
    },
    { icon: ICONS.forget, label: t("menus.repo.remove"), hint: t("toolbar.repo.removeTitle"), run: () => void repos.remove(r) },
  ]);
}

/** A repository in the picker; an item closes the picker first. */
export function openRepoMenu(r: RepoEntry, url: string | null, x: number, y: number) {
  const close = useRepositoriesVM().picker.close;
  useMenuStore().open(x, y, r.name, after(close, repoItems(r, url)));
}

/** A worktree in the picker: the menu it has in the sidebar, or what works on one of another repository. */
export function openPickerWorktreeMenu(w: LinkedWorktree, x: number, y: number) {
  const { close, pickWorktree } = useRepositoriesVM().picker;
  const app = useAppVM();
  const known = useWorktreesVM().list.find((o) => o.path === w.path);
  const items = known
    ? worktreeItems(known)
    : tidy([
        { icon: ICONS.openWorktree, label: t("menus.worktree.open"), hint: t("menus.worktree.openHint"), run: () => void pickWorktree(w) },
        ...sub(
          ICONS.openIn,
          t("menus.openIn.title"),
          openInItems({ ide: () => app.openInIde(w.path), terminal: () => app.openInTerminal(w.path), folder: () => app.openFolder(w.path) }),
        ),
        ...copyMenu(copyOne(t("menus.copy.path"), w.path), copyOne(t("menus.copy.branch"), w.branch)),
      ]);
  useMenuStore().open(x, y, w.name, after(close, items));
}

/** The open repository, from its button. */
export function openCurrentRepoMenu(x: number, y: number) {
  const repo = useRepositoriesVM().current;
  if (repo) openRepoMenu(repo, useForgeVM().status?.repo?.webUrl ?? null, x, y);
}

/** Minutes between automatic fetches to choose from; 0 is off. */
const FETCH_EVERY = [0, 5, 10, 30, 60];

function syncItems(): MenuEntry[] {
  const app = useAppVM();
  const sync = useSyncVM();
  const now = app.values.fetchMinutes;
  const choices = [...new Set([...FETCH_EVERY, now])].sort((a, b) => a - b);
  return [
    {
      icon: ICONS.updateFrom,
      label: t("menus.app.syncNow"),
      command: "git fetch --all --prune",
      disabled: sync.fetching ? t("toolbar.syncing") : false,
      run: () => void sync.syncNow(),
    },
    ...sub(
      ICONS.pushLater,
      t("menus.app.fetchEvery"),
      choices.map((n) => ({
        label: n ? t("menus.app.minutes", { n }) : t("menus.app.never"),
        checked: n === now,
        run: () => void app.saveSettings({ ...app.values, fetchMinutes: n }),
      })),
    ),
    "separator",
    { icon: ICONS.gitLog, label: t("menus.app.gitLog"), hint: t("menus.app.gitLogHint"), run: () => (void app.gitLog.load(), useUiStore().toggleLog()) },
  ];
}

export const openSyncMenu = (x: number, y: number) => useMenuStore().open(x, y, t("toolbar.sync"), syncItems());

/** The menus about the checked-out branch: what they do and its name on top. */
function openAboutHead(x: number, y: number, what: string, items: (b: NonNullable<ReturnType<typeof useBranchesVM>["headBranch"]>) => MenuEntry[]) {
  const head = useBranchesVM().headBranch;
  if (head) useMenuStore().open(x, y, `${what}: ${head.branch}`, tidy(items(head)));
}

/** Pull: how, or from the default branch. */
export const openPullMenu = (x: number, y: number) =>
  openAboutHead(x, y, t("toolbar.pull"), (b) => [...pullItem(b).flatMap(asItems), "separator", ...updateItem(b)]);

/** Push: when; then its request. */
export const openPushMenu = (x: number, y: number) =>
  openAboutHead(x, y, t("toolbar.push"), (b) => [...pushItem(b).flatMap(asItems), "separator", ...requestItem(b)]);

/** Reshape: what else there is to do with the branch's commits. */
export const openReshapeMenu = (x: number, y: number) => openAboutHead(x, y, t("toolbar.reshape"), commitsItems);

export function openPublishMenu(x: number, y: number) {
  useMenuStore().open(x, y, t("toolbar.publish"), [
    { icon: ICONS.publish, label: t("toolbar.publish"), hint: t("toolbar.publishTitle"), disabled: blocked(), run: () => useDialogsStore().open("publish") },
    { icon: ICONS.account, label: t("menus.app.accounts"), run: () => useUiStore().openSettings("accounts") },
  ]);
}

/** Who commits here. */
export function openAccountMenu(x: number, y: number) {
  const id = useForgeVM().identity;
  const login = id?.login.value;
  useMenuStore().open(
    x,
    y,
    id?.name.value ?? t("menus.app.accounts"),
    tidy([
      ...openOnForge(login && id ? `https://${id.host}/${login}` : null),
      ...copyMenu(copyOne(t("menus.copy.name"), id?.name.value), copyOne(t("menus.copy.email"), id?.email.value), copyOne(t("menus.copy.login"), login)),
      "separator",
      { icon: ICONS.account, label: t("menus.app.accounts"), run: () => useUiStore().openSettings("accounts") },
    ]),
  );
}

const THEMES: Settings["theme"][] = ["system", "light", "dark"];

/** The settings people go back to. */
export function openSettingsMenu(x: number, y: number) {
  const app = useAppVM();
  const ui = useUiStore();
  useMenuStore().open(x, y, t("toolbar.settings"), [
    ...sub(
      ICONS.theme,
      t("settings.appearance.theme"),
      THEMES.map((theme) => ({ label: t(`settings.appearance.themes.${theme}`), checked: app.values.theme === theme, run: () => void app.saveSettings({ ...app.values, theme }) })),
    ),
    { icon: ICONS.accessibility, label: t("settings.sections.accessibility"), run: () => ui.openSettings("accessibility") },
    { icon: ICONS.shortcuts, label: t("settings.sections.shortcuts"), run: () => ui.openSettings("shortcuts") },
    "separator",
    { icon: ICONS.feedback, label: t("menus.app.feedback"), run: () => app.feedback.open() },
  ]);
}
