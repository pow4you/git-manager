// The branch menu, opened from the sidebar and from branch labels on graph rows.
import type { Branch, RefLabel } from "@/api";
import { t } from "@/i18n";
import { useBranchesStore } from "@/stores/branches";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { prOf } from "./github";
import type { MenuEntry } from "./types";
import { tidy } from "./types";

export function branchItems(b: Branch): MenuEntry[] {
  const repo = useRepoStore();
  const github = useGithubStore();
  const dialogs = useDialogsStore();
  const ops = useOperationsStore();
  const info = repo.branchInfo;
  if (!info) return [];
  const head = info.head;
  const def = info.defaultBranch;
  const gh = github.status?.repo ?? null;
  const items: MenuEntry[] = [];

  const mergeTargets = new Set<string>();
  const mergeInto = (source: string, target: string | null) => {
    if (!target || target === source || mergeTargets.has(target)) return;
    mergeTargets.add(target);
    items.push({
      label: t("menus.branch.mergeInto", { target }),
      command: t("menus.branch.mergeIntoCmd", { source, target }),
      run: () => ops.merge(source, target),
    });
  };
  const pr = prOf(b, info, github.status);
  const openPr = () =>
    pr && items.push({ label: t("menus.branch.openPr", { number: pr.number }), command: pr.url, run: () => github.open(pr.url) });

  if (b.kind === "remote") {
    if (!info.branches.some((l) => l.kind === "local" && l.branch === b.branch))
      items.push({
        label: t("menus.branch.checkOutAsLocal", { branch: b.branch }),
        command: `git switch ${b.branch}`,
        run: () => ops.switchTo(b.branch),
      });
    items.push({
      label: t("menus.branch.newFromHere"),
      command: `git branch <name> ${b.name}`,
      run: () => dialogs.open("branch", { mode: "create", start: b.name }),
    });
    mergeInto(b.name, head);
    mergeInto(b.name, def);
    openPr();
    items.push("separator", favouriteItem(b));
    return tidy(items);
  }

  const name = b.branch;
  const parent = info.parents?.[name] ?? null;
  const unpushed = !b.upstream || b.ahead > 0;

  if (!b.isHead) items.push({ label: t("menus.branch.switchTo", { branch: name }), command: `git switch ${name}`, run: () => ops.switchTo(name) });
  items.push({
    label: t("menus.branch.newFromHere"),
    command: `git branch <name> ${name}`,
    run: () => dialogs.open("branch", { mode: "create", start: name, parent: parent ?? undefined }),
  });
  items.push({
    label: t("menus.branch.newChild"),
    command: `git branch <name> ${name}; git config branch.<name>.gm-parent ${name}`,
    run: () => dialogs.open("branch", { mode: "create", start: name, parent: name }),
  });
  // The checked-out feature branch can take in what happened on the default branch.
  const base = info.defaultRemoteBranch ?? def;
  if (b.isHead && def && name !== def && base)
    items.push({
      label: t("menus.branch.updateFrom", { base }),
      command: t("menus.branch.updateFromCmd", { base }),
      run: () => void ops.updateFrom(base),
    });
  mergeInto(name, parent);
  mergeInto(name, def);
  mergeInto(name, head);

  items.push("separator");
  if (gh && unpushed)
    items.push({
      label: t("menus.branch.pushTo", { remote: gh.remote }),
      command: `git push --set-upstream ${gh.remote} ${name}`,
      run: () => ops.push(name),
    });
  if (unpushed) {
    items.push({
      label: t("menus.branch.pushLater"),
      command: t("menus.branch.pushLaterCmd", { branch: name }),
      run: () => dialogs.open("schedule", { mode: "push", branch: name }),
    });
    items.push({
      label: t("menus.branch.drip"),
      command: t("menus.branch.dripCmd", { branch: name }),
      run: () => dialogs.open("schedule", { mode: "drip", branch: name }),
    });
    items.push({
      label: t("menus.branch.redate"),
      command: t("menus.branch.redateCmd"),
      run: () => dialogs.open("redate", { branch: name }),
    });
  }
  if (pr) openPr();
  else if (gh && name !== def)
    items.push({
      label: t("menus.branch.createPr"),
      command: `POST /repos/${gh.owner}/${gh.name}/pulls`,
      run: () => dialogs.open("createPr", { branch: name }),
    });
  if (name !== def)
    items.push({
      label: t("menus.branch.resplit"),
      command: t("menus.branch.resplitCmd"),
      run: () => ops.resplit(name),
    });

  items.push("separator");
  items.push({
    label: t(parent ? "menus.branch.changeParent" : "menus.branch.putUnderParent"),
    command: `git config branch.${name}.gm-parent <parent>`,
    run: () => dialogs.open("parent", { branch: name }),
  });
  const auto = !!info.branchOff?.includes(name);
  items.push({
    label: t(auto ? "menus.branch.commitHere" : "menus.branch.autoBranch"),
    command: auto ? `git config branch.${name}.gm-branch-off false` : `git config --unset branch.${name}.gm-branch-off`,
    run: () => void ops.setBranchOff(name, !auto),
  });
  if (name !== def)
    items.push({
      label: t("menus.branch.intoChildren"),
      command: t("menus.branch.intoChildrenCmd"),
      run: () => ops.resplit(name, { intoChildren: true }),
    });

  items.push("separator");
  items.push(favouriteItem(b));
  items.push({
    label: t("menus.branch.rename"),
    command: `git branch -m ${name} <new name>`,
    run: () => dialogs.open("branch", { mode: "rename", from: name }),
  });
  items.push({
    label: t("menus.branch.delete"),
    command: `git branch -D ${name}`,
    danger: true,
    disabled: b.isHead ? t("menus.branch.checkedOut", { branch: name }) : false,
    run: () => void ops.deleteBranch(b),
  });
  return tidy(items);
}

function favouriteItem(b: Branch): MenuEntry {
  const branches = useBranchesStore();
  const on = branches.isFavourite(b);
  return { label: t(on ? "menus.branch.unfavourite" : "menus.branch.favourite"), run: () => branches.toggleFavourite(b) };
}

export function openBranchMenu(b: Branch, x: number, y: number) {
  useMenuStore().open(x, y, b.name, branchItems(b));
}

/** A branch label on a graph row opens the same menu as the sidebar. */
export function openRefMenu(label: RefLabel, x: number, y: number) {
  const list = useRepoStore().branchInfo?.branches ?? [];
  const b =
    label.kind === "remote"
      ? list.find((x) => x.kind === "remote" && x.name === label.name)
      : list.find((x) => x.kind === "local" && x.branch === label.name);
  if (b) openBranchMenu(b, x, y);
}
