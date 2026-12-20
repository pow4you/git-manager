// Part of the branches view-model: the toolbar branch picker (Ctrl+B): actions, Recent, Local, each
// remote and Tags; while searching, each group as one ranked list. Built by `useBranchesVM` and
// read as `useBranchesVM().picker`; its state is the picker store.
import { computed, reactive } from "vue";
import type { Branch } from "@/gateway/branches";
import { branchTree } from "@/branchTree";
import { fuzzyFind } from "@/fuzzy";
import type { MessageKey } from "@/i18n";
import { t } from "@/i18n";
import { PICKER_ACTIONS, appActions } from "@/menus/app";
import { branchItems } from "@/menus/branch";
import { ICONS } from "@/menus/icons";
import { wrapRuns } from "@/menus/types";
import { useBranchesStore } from "@/stores/branches";
import { useMenuStore } from "@/stores/menu";
import { useOperationsStore } from "@/stores/operations";
import type { PickerOptions, PickerRow } from "@/stores/picker";
import { usePickerStore } from "@/stores/picker";
import { useRepoStore } from "@/stores/repo";

/** At most this many matches per group while searching. */
const SEARCH_LIMIT = 50;
const SHA = /^[0-9a-f]{4,40}$/i;

const dimOf = (name: string) => name.lastIndexOf("/") + 1;

const OPTION_LABELS: Record<keyof PickerOptions, MessageKey> = {
  folders: "toolbar.branch.options.folders",
  recent: "toolbar.branch.options.recent",
  tags: "toolbar.branch.options.tags",
};

/** `switchTo` is the branches view-model's: picking a branch switches to it. */
export function branchPicker(switchTo: (branch: string) => unknown) {
  const store = usePickerStore();
  const repo = useRepoStore();
  const order = useBranchesStore();

  function toggleFold(key: string) {
    store.foldedList = store.folded.has(key) ? store.foldedList.filter((k) => k !== key) : [...store.foldedList, key];
  }

  /** Small extra weight while searching, so favourites and recent branches win close calls. */
  function boost(b: Branch): number {
    const recent = repo.branchInfo?.recent ?? [];
    const i = b.kind === "local" ? recent.indexOf(b.branch) : -1;
    return (order.isFavourite(b) ? 0.1 : 0) + (i >= 0 ? 0.05 * (1 - i / recent.length) : 0);
  }

  // Until rewrite has its view-model, checking out a revision goes through the operations store.
  const checkoutRevision = (rev: string, shown: string, subject: string) =>
    useOperationsStore().checkoutRevision(rev, shown, subject);

  const rows = computed<PickerRow[]>(() => {
    const info = repo.branchInfo;
    const q = store.query.trim();
    const out: PickerRow[] = [];

    for (const m of fuzzyFind(q, appActions().filter((a) => PICKER_ACTIONS.includes(a.id)), { text: (a) => a.label }))
      out.push({ kind: "action", key: `action:${m.item.id}`, action: m.item, positions: m.positions });
    if (SHA.test(q))
      out.push({
        kind: "action",
        key: "action:checkout-rev",
        positions: [],
        action: {
          id: "checkoutRev",
          icon: ICONS.checkout,
          label: t("toolbar.branch.checkoutRev", { rev: q }),
          command: `git switch --detach ${q}`,
          run: () => void checkoutRevision(q, q, q),
        },
      });
    if (!info) return out;

    /** A group header, then its rows unless it is folded; nothing when there are no rows. */
    const group = (key: string, label: string, count: number, body: () => PickerRow[]) => {
      if (!count) return;
      const isOpen = !!q || !store.folded.has(key);
      out.push({ kind: "group", key, label, count, open: isOpen });
      if (isOpen) out.push(...body());
    };
    /** Branches of one group: ranked while searching; else a tree of folders, or a flat list. */
    const branches = (scope: string, list: Branch[], name: (b: Branch) => string) => {
      if (q) {
        const found = fuzzyFind(q, list, { text: name, boost, limit: SEARCH_LIMIT });
        return { count: found.length, rows: () => found.map((m) => branchRow(scope, m.item, name(m.item), dimOf(name(m.item)), 0, m.positions)) };
      }
      const sorted = [...list].sort(order.compare);
      const rows = (): PickerRow[] =>
        store.options.folders
          ? branchTree(sorted, `picker-${scope}`, {}, store.folded, order.compare).map((r) =>
              r.kind === "folder" ? r : branchRow(scope, r.b, r.label, 0, r.depth, []),
            )
          : sorted.map((b) => branchRow(scope, b, name(b), 0, 0, []));
      return { count: list.length, rows };
    };
    const branchRow = (scope: string, b: Branch, text: string, dim: number, depth: number, positions: readonly number[]): PickerRow => ({
      kind: "branch",
      key: `${scope}:${b.fullRef}`,
      b,
      text,
      dim,
      depth,
      positions,
    });

    if (!q && store.options.recent) {
      const recent = order.recent;
      group("group:recent", t("toolbar.branch.recent"), recent.length, () =>
        recent.map((b) => branchRow("recent", b, b.branch, 0, 0, [])),
      );
    }

    const locals = info.branches.filter((b) => b.kind === "local");
    const local = branches("local", locals, (b) => b.branch);
    group("group:local", t("toolbar.branch.local"), local.count, local.rows);

    const remotes = new Map<string, Branch[]>();
    for (const b of info.branches)
      if (b.kind === "remote" && b.remote && b.branch !== "HEAD") remotes.set(b.remote, [...(remotes.get(b.remote) ?? []), b]);
    for (const [name, list] of remotes) {
      const r = branches(`remote:${name}`, list, (b) => b.branch);
      group(`group:remote:${name}`, name, r.count, r.rows);
    }

    if (store.options.tags) {
      const found = fuzzyFind(q, info.tags, { text: (tag) => tag.name, limit: q ? SEARCH_LIMIT : 0 });
      group("group:tags", t("toolbar.branch.tags"), found.length, () =>
        found.map((m) => ({ kind: "tag", key: `tag:${m.item.name}`, tag: m.item, positions: m.positions })),
      );
    }
    return out;
  });

  /** Every row but group headers can be highlighted with Up and Down. */
  const selectable = computed(() => rows.value.filter((r) => r.kind !== "group"));
  const active = computed(() => selectable.value.find((r) => r.key === store.activeKey) ?? selectable.value[0] ?? null);

  function move(delta: number) {
    const list = selectable.value;
    if (!list.length) return;
    const i = active.value ? list.indexOf(active.value) : -1;
    store.activeKey = list[(i + delta + list.length) % list.length].key;
  }

  function setQuery(q: string) {
    store.query = q;
    store.activeKey = null;
  }

  function show() {
    store.query = "";
    store.activeKey = null;
    store.open = true;
  }

  function close() {
    store.open = false;
  }

  function toggle() {
    if (store.open) close();
    else show();
  }

  /** Enter or a click: runs an action, switches to a branch, checks out a tag, or folds. */
  function pick(row: PickerRow) {
    switch (row.kind) {
      case "group":
      case "folder":
        toggleFold(row.key);
        return;
      case "action":
        if (row.action.disabled) return;
        close();
        row.action.run();
        return;
      case "branch":
        close();
        if (!row.b.isHead) void switchTo(row.b.branch);
        return;
      case "tag":
        close();
        void checkoutRevision(row.tag.hash, row.tag.name, row.tag.name);
        return;
    }
  }

  /** The branch menu, from › or →. Picking one of its items closes the picker. */
  function openBranchMenu(b: Branch, x: number, y: number) {
    const items = wrapRuns(branchItems(b), (run) => () => (close(), run()));
    useMenuStore().open(x, y, b.name, items);
  }

  /** The gear menu: Group by folder, Show recent, Show tags. */
  function openOptionsMenu(x: number, y: number) {
    const items = (Object.keys(OPTION_LABELS) as (keyof PickerOptions)[]).map((k) => ({
      label: t(OPTION_LABELS[k]),
      checked: store.options[k],
      run: () => (store.options = { ...store.options, [k]: !store.options[k] }),
    }));
    useMenuStore().open(x, y, t("toolbar.branch.options.title"), items);
  }

  return reactive({
    open: computed(() => store.open),
    query: computed(() => store.query),
    options: computed(() => store.options),
    rows,
    active,
    move,
    setQuery,
    show,
    close,
    toggle,
    pick,
    toggleFold,
    openBranchMenu,
    openOptionsMenu,
  });
}
