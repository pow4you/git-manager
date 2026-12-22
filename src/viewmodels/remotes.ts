// View-model: remotes: choosing the main one and removing one. Keeps nothing: a remote's menu asks
// the backend (`@/gateway/remotes`) when it opens.
import { defineStore } from "pinia";
import type { Remote } from "@/gateway/remotes";
import { remotesApi } from "@/gateway/remotes";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useReposStore } from "@/stores/repos";
import { useForgeVM } from "./forge";
import { useRewriteVM } from "./rewrite";

export const useRemotesVM = defineStore("remotesVM", () => {
  const repos = useReposStore();

  /** Every remote of the open repository. Throws. */
  const list = (): Promise<Remote[]> => (repos.current ? remotesApi.listRemotes(repos.current.path) : Promise.resolve([]));

  /** Runs a change; requests, pipelines and releases may be another forge's after it. */
  async function change(action: (repo: string) => Promise<string>) {
    const path = repos.current?.path;
    await useRewriteVM().run(action);
    if (path && repos.current?.path === path) await useForgeVM().load();
  }

  const useAsMain = (r: Remote) => change((repo) => remotesApi.setMainRemote(repo, r.name));

  /** Removes a remote after asking; local branches that followed it are listed. */
  async function remove(r: Remote) {
    const followers = r.trackedBy.length;
    const ok = await useDialogsStore().confirm({
      title: t("operations.removeRemote.title", { name: r.name }),
      message: t("operations.removeRemote.message", { name: r.name, n: r.branches }, r.branches),
      warning: followers ? t("operations.removeRemote.followers", { n: followers }, followers) : undefined,
      lines: followers ? r.trackedBy : undefined,
      note: t("operations.removeRemote.note", { command: `git remote add ${r.name} ${r.url}` }),
      command: `git remote remove ${r.name}`,
      confirmLabel: t("operations.removeRemote.confirm"),
      danger: true,
    });
    if (ok) await change((repo) => remotesApi.removeRemote(repo, r.name));
  }

  return { list, useAsMain, remove };
});
