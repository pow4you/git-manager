// The menu of a tag in the sidebar.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeWorkStore } from "@/stores/forgeWork";
import { useGithubStore } from "@/stores/github";
import { useHistoryStore } from "@/stores/history";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import type { TagRow } from "@/stores/tags";
import { useTagsStore } from "@/stores/tags";
import { useWorktreesStore } from "@/stores/worktrees";
import { copyShaItem } from "./commit";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

export function tagItems(row: TagRow): MenuEntry[] {
  const tags = useTagsStore();
  const ops = useOperationsStore();
  const repo = useRepoStore();
  const history = useHistoryStore();
  const dialogs = useDialogsStore();
  const name = row.name;
  const hash = row.hash;
  const remotes = tags.remotes;
  const theirs = (remote: string) => tags.remote?.remotes[remote]?.[name] !== undefined;
  const inGraph = !!hash && !!repo.graph?.rows.some((r) => r.hash === hash);
  const noRemote = remotes.length ? false : t("menus.tag.noRemote");

  const items: MenuEntry[] = [];
  if (hash)
    items.push(
      {
        icon: ICONS.push,
        label: t("menus.tag.push"),
        disabled: noRemote,
        variants: remotes.map((remote) => ({
          label: remote,
          hint: t("menus.tag.pushHint", { remote }),
          command: `git push ${remote} refs/tags/${name}`,
          preferred: remote === tags.mainRemote,
          run: () => tags.push(name, remote),
        })),
        run: remotes.length === 1 ? () => tags.push(name, remotes[0]) : undefined,
      },
      "separator",
      {
        icon: ICONS.createBranch,
        label: t("menus.commit.createBranch"),
        command: `git branch <name> ${name}`,
        run: () => dialogs.open("branch", { mode: "create", start: name }),
      },
      ...(useGithubStore().status?.repo
        ? [
            {
              icon: ICONS.release,
              label: t("forge.menu.newRelease"),
              hint: t("forge.menu.newReleaseHint"),
              disabled: (useGithubStore().status?.releases?.some((r) => r.tag === name)
                ? t("forge.menu.hasRelease", { tag: name })
                : false) as string | false,
              run: () => useForgeWorkStore().newRelease(name),
            },
          ]
        : []),
      {
        icon: ICONS.openWorktree,
        label: t("menus.tag.newWorktree"),
        command: `git worktree add --detach <folder> ${name}`,
        run: () => useWorktreesStore().create(name),
      },
      "separator",
    );
  items.push({
    id: "deleteTag",
    icon: ICONS.delete,
    label: t("menus.tag.delete"),
    danger: true,
    variants: [
      ...(hash
        ? [
            {
              label: t("menus.common.local"),
              hint: t("menus.tag.deleteLocalHint"),
              command: `git tag -d ${name}`,
              run: () => void tags.deleteLocal(name),
            },
          ]
        : []),
      ...remotes.map((remote) => ({
        label: remote,
        hint: t("menus.tag.deleteRemoteHint", { remote }),
        command: `git push ${remote} --delete refs/tags/${name}`,
        disabled: (theirs(remote) || !tags.remote?.checked ? false : t("menus.tag.notOnRemote", { remote })) as string | false,
        run: () => void tags.deleteRemote(name, remote),
      })),
    ],
  });
  items.push(
    "separator",
    {
      icon: ICONS.copyName,
      label: t("menus.tag.copyName"),
      command: name,
      run: () => ops.copyText(name, t("menus.tag.name")),
    },
    hash ? copyShaItem(hash) : "separator",
    "separator",
    {
      icon: ICONS.showInGraph,
      label: t("menus.common.showInGraph"),
      disabled: inGraph ? false : t("menus.common.notInGraph"),
      run: () => hash && history.selectAndReveal(hash),
    },
  );
  return tidy(items);
}

export function openTagMenu(row: TagRow, x: number, y: number) {
  useMenuStore().open(x, y, row.name, tagItems(row));
}
