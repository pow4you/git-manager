// View-model: tags. Reads the tags store first, asks the backend (`@/gateway/tags`) when it has
// to, and writes what comes back into the tags store. Views read this, never the store.
import { defineStore } from "pinia";
import { computed, watch } from "vue";
import { tagsApi } from "@/gateway/tags";
import { formatDate, relativeTime } from "@/format";
import { t } from "@/i18n";
import { newest } from "@/newest";
import { filterList } from "@/stores/sidebar";
import { useDialogsStore } from "@/stores/dialogs";
import { useHistoryStore } from "@/stores/history";
import { useNoticesStore } from "@/stores/notices";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import type { TagRow } from "@/stores/tags";
import { useTagsStore } from "@/stores/tags";
import { nextVersion } from "@/tagVersions";

/** The mark beside a tag that is only here, only on the remote, or different there. */
export interface TagMark {
  text: string;
  title: string;
  tone: "local" | "remote" | "warn";
}

export const useTagsVM = defineStore("tagsVM", () => {
  const tags = useTagsStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const sections = useSidebarSectionsStore();

  /** Bumped by every load and check; a cache read never replaces what a newer check found. */
  const token = newest();

  // ---- reading -------------------------------------------------------------------------------

  /** The cached answer of the remotes; no network. */
  async function load() {
    const current = repos.current;
    if (!current) {
      token.drop();
      tags.remote = null;
      return;
    }
    // While the remotes are being asked, their answer is newer than the cache.
    if (tags.checking) return;
    const mine = token.begin();
    try {
      const found = await tagsApi.remoteTags(current.path);
      if (mine()) tags.remote = found;
    } catch {
      if (mine()) tags.remote = null;
    }
  }

  // New branch info (a switch, a refresh, another repository) may mean new tags.
  watch(
    () => repo.branchInfo,
    () => void load(),
  );

  /** Asks the remotes again (the refresh button). */
  async function check() {
    const current = repos.current;
    if (!current || tags.checking) return;
    tags.checking = true;
    const mine = token.begin();
    try {
      const found = await tagsApi.refreshRemoteTags(current.path);
      if (mine()) tags.remote = found;
      const failed = Object.entries(found.errors);
      if (failed.length) notices.fail(failed.map(([r, e]) => `${r}: ${e}`).join("\n"));
    } catch (e) {
      notices.fail(e);
    } finally {
      tags.checking = false;
    }
  }

  // ---- state for views -----------------------------------------------------------------------

  const rows = computed(() => tags.rows);
  const mainRemote = computed(() => tags.mainRemote);
  const remotes = computed(() => tags.remotes);
  const errors = computed(() => tags.errors);
  const checking = computed(() => tags.checking);
  /** When the remotes were last asked, unix seconds; 0 when never. */
  const checked = computed(() => tags.remote?.checked ?? 0);
  /** The checked-out commit, where + puts a new tag. */
  const head = computed(() => repo.branchInfo?.headHash ?? null);

  /** The rows the sidebar filter lets through. */
  const shown = computed(() => filterList(sections.filter, tags.rows, (r) => r.name));
  /** The sidebar filter has text, so an empty list means no matches rather than no tags. */
  const filtering = computed(() => !!sections.filter.trim());

  /** The refresh button's tooltip: when the remotes were asked, and which could not be reached. */
  const checkTitle = computed(() => {
    const when = tags.remote?.checked;
    const base = when ? t("sidebar.checkTagsWhen", { when: relativeTime(when) }) : t("sidebar.checkTags");
    const failed = tags.errors.map(([remote, e]) => `${remote}: ${e}`);
    return failed.length ? [base, t("sidebar.checkTagsFailed"), ...failed].join("\n") : base;
  });

  /** Whether a remote has the tag, as last asked. */
  function onRemote(name: string, remote: string) {
    return tags.remote?.remotes[remote]?.[name] !== undefined;
  }

  /** A tag row's mark: only here, only on the remote, or different there; null when it matches. */
  function mark(row: TagRow): TagMark | null {
    const remote = tags.mainRemote ?? "";
    switch (row.place) {
      case "local":
        return { text: t("sidebar.tag.localOnly"), title: t("sidebar.tag.localOnlyTitle", { remote }), tone: "local" };
      case "remote":
        return { text: t("sidebar.tag.remoteOnly"), title: t("sidebar.tag.remoteOnlyTitle", { remote }), tone: "remote" };
      case "differs":
        return { text: t("sidebar.tag.differs"), title: t("sidebar.tag.differsTitle", { remote }), tone: "warn" };
      default:
        return null;
    }
  }

  /** A tag row's tooltip: name, short hash and date, and whether it is annotated. */
  function title(row: TagRow): string {
    if (!row.hash) return row.name;
    return [row.name, `${row.hash.slice(0, 7)}, ${formatDate(row.date)}`, t(row.annotated ? "sidebar.tag.annotated" : "sidebar.tag.lightweight")].join("\n");
  }

  /** Whether the tag's commit is among the loaded History rows. */
  function inGraph(hash: string | null) {
    return !!hash && !!repo.graph?.rows.some((r) => r.hash === hash);
  }

  // ---- commands ------------------------------------------------------------------------------

  /** Shows the tag's commit in History, or says it is older than what is loaded. */
  function show(row: TagRow) {
    const hash = row.hash;
    if (!hash) return;
    // Until History has its view-model, this goes straight to the history store.
    if (inGraph(hash)) useHistoryStore().selectAndReveal(hash);
    else notices.fail(t("history.olderThanLoaded", { branch: row.name }));
  }

  /** Opens New tag on a commit. */
  function create(target: string, label?: string) {
    useDialogsStore().open("tag", { target, label });
  }

  function push(name: string, to: string) {
    void useOperationsStore().run((r) => tagsApi.pushTag(r, to, name));
  }

  function pushAll(to: string) {
    void useOperationsStore().run((r) => tagsApi.pushAllTags(r, to));
  }

  /** Deletes the local tag; Undo brings it back. */
  async function deleteLocal(name: string) {
    const place = tags.rows.find((r) => r.name === name)?.place;
    const ok = await useDialogsStore().confirm({
      title: t("tags.delete.title", { name }),
      message: t(place === "both" ? "tags.delete.messagePushed" : "tags.delete.message", {
        name,
        remote: tags.mainRemote ?? "",
      }),
      command: `git tag -d ${name}`,
      confirmLabel: t("tags.delete.confirm"),
      danger: true,
      note: t("tags.delete.note"),
    });
    if (ok) void useOperationsStore().run((r) => tagsApi.deleteTag(r, name));
  }

  /** Deletes the tag on a remote; the local tag stays, so pushing it again undoes this. */
  async function deleteRemote(name: string, from: string) {
    const hasLocal = !!repo.branchInfo?.tags.some((x) => x.name === name);
    const ok = await useDialogsStore().confirm({
      title: t("tags.deleteRemote.title", { name, remote: from }),
      message: t("tags.deleteRemote.message", { name, remote: from }),
      warning: hasLocal ? undefined : t("tags.deleteRemote.noLocal", { name }),
      command: `git push ${from} --delete refs/tags/${name}`,
      confirmLabel: t("tags.deleteRemote.confirm"),
      danger: true,
      note: hasLocal ? t("tags.deleteRemote.note", { name }) : undefined,
    });
    if (ok) void useOperationsStore().run((r) => tagsApi.deleteRemoteTag(r, from, name));
  }

  // ---- for New tag ---------------------------------------------------------------------------

  /** The version after the newest local tag, as New tag's first name. */
  function nextName() {
    return nextVersion((repo.branchInfo?.tags ?? []).map((x) => x.name));
  }

  /** Why the name cannot be a new tag, or null when it can (or there is no repository). */
  async function nameProblem(name: string): Promise<string | null> {
    const current = repos.current;
    if (!name.trim() || !current) return null;
    return tagsApi.tagNameProblem(current.path, name);
  }

  /** Creates the tag; an empty message makes a lightweight one. Git's answer, or null without a repository. */
  async function createTag(name: string, target: string, message: string): Promise<string | null> {
    const current = repos.current;
    if (!current) return null;
    return tagsApi.createTag(current.path, name, target, message);
  }

  /** After New tag closed: says what happened, reloads, and pushes the tag when asked. */
  async function created(done: string, name: string, pushTo: string | null) {
    notices.say(done);
    await repo.refresh();
    if (pushTo) push(name, pushTo);
  }

  return {
    rows,
    shown,
    filtering,
    mainRemote,
    remotes,
    errors,
    checking,
    checked,
    checkTitle,
    head,
    onRemote,
    mark,
    title,
    inGraph,
    load,
    check,
    show,
    create,
    push,
    pushAll,
    deleteLocal,
    deleteRemote,
    nextName,
    nameProblem,
    createTag,
    created,
  };
});
