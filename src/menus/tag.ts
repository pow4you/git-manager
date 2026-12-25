// The menu of a tag, wherever it is clicked.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import { useMenuStore } from "@/stores/menu";
import type { TagRow } from "@/stores/tags";
import { useTagsVM } from "@/viewmodels/tags";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import { copyMenu, copyOne, copySha } from "./copy";
import { ICONS } from "./icons";
import type { MenuEntry } from "./types";
import { after, sub, tidy } from "./types";
import { useHistoryVM } from "@/viewmodels/history";

export function tagItems(row: TagRow): MenuEntry[] {
  const tags = useTagsVM();
  const history = useHistoryVM();
  const dialogs = useDialogsStore();
  const forge = useForgeVM();
  const name = row.name;
  const hash = row.hash;
  const remotes = tags.remotes;
  const theirs = (remote: string) => tags.onRemote(name, remote);
  const inGraph = tags.inGraph(hash);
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
      ...sub(ICONS.newFromHere, t("menus.new.title"), [
        {
          icon: ICONS.createBranch,
          label: t("menus.new.branch"),
          command: `git branch <name> ${name}`,
          run: () => dialogs.open("branch", { mode: "create", start: name }),
        },
        ...(forge.status?.repo
          ? [
              {
                icon: ICONS.release,
                label: t("menus.new.release"),
                hint: t("forge.menu.newReleaseHint"),
                disabled: (forge.status.releases?.some((r) => r.tag === name) ? t("forge.menu.hasRelease", { tag: name }) : false) as string | false,
                run: () => forge.newRelease(name),
              },
            ]
          : []),
        {
          icon: ICONS.openWorktree,
          label: t("menus.new.worktree"),
          command: `git worktree add --detach <folder> ${name}`,
          run: () => useWorktreesVM().create(name),
        },
      ]),
    );
  items.push(
    {
      icon: ICONS.showInGraph,
      label: t("menus.common.showInGraph"),
      disabled: inGraph ? false : t("menus.common.notInGraph"),
      run: () => hash && history.selectAndReveal(hash),
    },
    ...copyMenu(copyOne(t("menus.copy.tag"), name), copySha(hash)),
    "separator",
  );
  items.push({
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
        disabled: (theirs(remote) || !tags.checked ? false : t("menus.tag.notOnRemote", { remote })) as string | false,
        run: () => void tags.deleteRemote(name, remote),
      })),
    ],
  });
  return tidy(items);
}

export function openTagMenu(row: TagRow, x: number, y: number) {
  useMenuStore().open(x, y, row.name, tagItems(row));
}

/** The same menu where only the name is known: a label in the graph, the branch picker. */
export function openTagMenuOf(name: string, x: number, y: number, first?: () => void) {
  const row = useTagsVM().rows.find((r) => r.name === name);
  if (row) useMenuStore().open(x, y, name, after(first, tagItems(row)));
}
