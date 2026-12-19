import { defineStore } from "pinia";
import { ref } from "vue";
import type { Archived } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import { newest } from "@/newest";
import { useDialogsStore } from "./dialogs";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useSettingsStore } from "./settings";

/** The Archive section: deleted branches, dropped stashes and detached work, kept for the days
 * Settings says, ready to restore. */
export const useArchiveStore = defineStore("archive", () => {
  const items = ref<Archived[]>([]);
  const token = newest();

  async function load() {
    const path = useReposStore().current?.path;
    const mine = token.begin();
    if (!path) {
      items.value = [];
      return;
    }
    try {
      const list = await api.archiveList(path, useSettingsStore().values.archiveDays);
      if (mine()) items.value = list;
    } catch {
      if (mine()) items.value = [];
    }
  }

  /** A branch or stash comes back as it was; detached work gets a branch through the dialog. */
  async function restore(item: Archived) {
    if (item.kind === "detached") {
      useDialogsStore().open("branch", { mode: "create", start: item.hash });
      return;
    }
    const path = useReposStore().current?.path;
    if (!path) return;
    const notices = useNoticesStore();
    try {
      notices.say(await api.archiveRestore(path, item.refName));
      await useRepoStore().refresh();
      await load();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Remove one entry for good, after asking. */
  async function forget(item: Archived) {
    const path = useReposStore().current?.path;
    if (!path) return;
    const ok = await useDialogsStore().confirm({
      title: t("sidebar.archive.forgetTitle", { name: item.name }),
      message: t("sidebar.archive.forgetMessage"),
      confirmLabel: t("sidebar.archive.forget"),
      danger: true,
    });
    if (!ok) return;
    const notices = useNoticesStore();
    try {
      notices.say(await api.archiveForget(path, item.refName));
      await load();
    } catch (e) {
      notices.fail(e);
    }
  }

  return { items, load, restore, forget };
});
