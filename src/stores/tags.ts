import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { RemoteTags, Tag } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import { compareVersions } from "@/tagVersions";
import { useDialogsStore } from "./dialogs";
import { useGithubStore } from "./github";
import { useNoticesStore } from "./notices";
import { useOperationsStore } from "./operations";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { newest } from "@/newest";

/** Where a tag is: here and on the remote, only here, only on the remote, or different there. */
export type TagPlace = "both" | "local" | "remote" | "differs" | "unknown";

/** A tag as the Tags section lists it: a local tag, or one only a remote has. */
export interface TagRow {
  name: string;
  /** The commit, for local tags; null for a tag only the remote has. */
  hash: string | null;
  date: number;
  annotated: boolean;
  place: TagPlace;
  local: Tag | null;
}

/** Tags of the open repository with what the main remote has, and creating, pushing and deleting them. */
export const useTagsStore = defineStore("tags", () => {
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const github = useGithubStore();

  const remote = ref<RemoteTags | null>(null);
  const checking = ref(false);
  /** Bumped by every load and check; a cache read never replaces what a newer check found. */
  const token = newest();

  /** The cached answer of the remotes; no network. */
  async function load() {
    const current = repos.current;
    if (!current) {
      token.drop();
      remote.value = null;
      return;
    }
    // While the remotes are being asked, their answer is newer than the cache.
    if (checking.value) return;
    const mine = token.begin();
    try {
      const found = await api.remoteTags(current.path);
      if (mine()) remote.value = found;
    } catch {
      if (mine()) remote.value = null;
    }
  }

  watch(
    () => repo.branchInfo,
    () => void load(),
  );

  /** Asks the remotes again (the refresh button). */
  async function check() {
    const current = repos.current;
    if (!current || checking.value) return;
    checking.value = true;
    const mine = token.begin();
    try {
      const found = await api.refreshRemoteTags(current.path);
      if (mine()) remote.value = found;
      const failed = Object.entries(found.errors);
      if (failed.length) notices.fail(failed.map(([r, e]) => `${r}: ${e}`).join("\n"));
    } catch (e) {
      notices.fail(e);
    } finally {
      checking.value = false;
    }
  }

  /** The remote tags are compared with: the one GitHub uses, else origin, else the first. */
  const mainRemote = computed(() => {
    const names = Object.keys(remote.value?.remotes ?? {});
    const gh = github.status?.repo?.remote;
    if (gh && names.includes(gh)) return gh;
    return names.includes("origin") ? "origin" : (names[0] ?? null);
  });
  /** Every remote the repository has, for Push and Delete: those asked for tags, and those with branches. */
  const remotes = computed(() => [
    ...new Set([
      ...Object.keys(remote.value?.remotes ?? {}),
      ...Object.keys(remote.value?.errors ?? {}),
      ...(repo.branchInfo?.branches ?? []).filter((b) => b.kind === "remote" && b.remote).map((b) => b.remote!),
    ]),
  ]);
  /** Remotes that could not be asked last time, with git's message. */
  const errors = computed(() => Object.entries(remote.value?.errors ?? {}));

  /** Local tags by version, newest first, then tags only the main remote has. */
  const rows = computed<TagRow[]>(() => {
    const local = repo.branchInfo?.tags ?? [];
    const theirs = mainRemote.value ? remote.value?.remotes[mainRemote.value] : undefined;
    const objects = remote.value?.local ?? {};
    const out: TagRow[] = local.map((tag) => {
      let place: TagPlace = "unknown";
      if (theirs) {
        const there = theirs[tag.name];
        place = !there ? "local" : objects[tag.name] && there !== objects[tag.name] ? "differs" : "both";
      }
      return { name: tag.name, hash: tag.hash, date: tag.date, annotated: tag.annotated, place, local: tag };
    });
    const mine = new Set(local.map((x) => x.name));
    for (const name of Object.keys(theirs ?? {}))
      if (!mine.has(name)) out.push({ name, hash: null, date: 0, annotated: false, place: "remote", local: null });
    return out.sort((a, b) => compareVersions(a.name, b.name));
  });

  function create(target: string, label?: string) {
    useDialogsStore().open("tag", { target, label });
  }

  function push(name: string, to: string) {
    void useOperationsStore().run((r) => api.pushTag(r, to, name));
  }

  function pushAll(to: string) {
    void useOperationsStore().run((r) => api.pushAllTags(r, to));
  }

  /** Deletes the local tag; Undo brings it back. */
  async function deleteLocal(name: string) {
    const place = rows.value.find((r) => r.name === name)?.place;
    const ok = await useDialogsStore().confirm({
      title: t("tags.delete.title", { name }),
      message: t(place === "both" ? "tags.delete.messagePushed" : "tags.delete.message", {
        name,
        remote: mainRemote.value ?? "",
      }),
      command: `git tag -d ${name}`,
      confirmLabel: t("tags.delete.confirm"),
      danger: true,
      note: t("tags.delete.note"),
    });
    if (ok) void useOperationsStore().run((r) => api.deleteTag(r, name));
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
    if (ok) void useOperationsStore().run((r) => api.deleteRemoteTag(r, from, name));
  }

  return { remote, checking, errors, mainRemote, remotes, rows, load, check, create, push, pushAll, deleteLocal, deleteRemote };
});
