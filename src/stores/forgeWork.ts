import { defineStore } from "pinia";
import type { Checks, Pipeline, PullRequest, Release, ReleaseFile } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import { useDialogsStore } from "./dialogs";
import { useGithubStore } from "./github";
import { useHistoryStore } from "./history";
import { useNoticesStore } from "./notices";
import { useOperationsStore } from "./operations";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useUiStore } from "./ui";

/** The local branch a request from a fork is checked out as (the backend's `fork_branch`). */
export const forkBranch = (pr: PullRequest) => `pr-${pr.number}`;

/** The ref the forge serves a request's head under. */
export function forgeHeadRef(kind: "github" | "gitlab", n: number): string {
  return kind === "gitlab" ? `merge-requests/${n}/head` : `pull/${n}/head`;
}

/**
 * What the Pull requests, Pipelines and Releases sections do on the forge: show or check out a
 * request (fetching its head when it is not here), run a pipeline's failed jobs again, and make,
 * publish or delete releases. Anything public asks first.
 */
export const useForgeWorkStore = defineStore("forgeWork", () => {
  const github = useGithubStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const dialogs = useDialogsStore();

  const path = () => repos.current?.path ?? "";
  const remote = () => github.status?.repo?.remote ?? "origin";
  const kind = () => github.status?.repo?.kind ?? "github";

  /** The checks of a request's head commit. */
  function checksOf(pr: PullRequest): Checks | undefined {
    const c = github.status?.checks.find((x) => x.sha === pr.headSha)?.checks;
    return c && c.state !== "none" ? c : undefined;
  }

  /** The local branch that has the request's head: its own branch, or `pr-<n>` for a fork. */
  function localBranchOf(pr: PullRequest) {
    const name = pr.fork ? forkBranch(pr) : pr.head;
    return repo.branchInfo?.branches.find((b) => b.kind === "local" && b.branch === name);
  }

  /** The command that fetches a request's head, shown in tooltips. */
  function fetchCommand(pr: PullRequest): string {
    const r = remote();
    return `git fetch ${r} ${forgeHeadRef(kind(), pr.number)}:refs/pull/${r}/${pr.number}`;
  }

  /** Select the request's head in History, fetching it first when the graph does not have it. */
  async function show(pr: PullRequest) {
    const history = useHistoryStore();
    useUiStore().show("history");
    const inGraph = (hash: string) => !!hash && !!repo.graph?.rows.some((r) => r.hash === hash);
    if (inGraph(pr.headSha)) return history.selectAndReveal(pr.headSha);
    try {
      notices.say(t("forge.fetchingHead", { sign: github.words.sign, number: pr.number }));
      const sha = await api.fetchRequestHead(path(), pr.number);
      await repo.refresh();
      notices.dismissNotice();
      if (inGraph(sha)) history.selectAndReveal(sha);
      else notices.fail(t("history.olderThanLoaded", { branch: `${github.words.sign}${pr.number}` }));
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Switch to the request's branch; one from a fork becomes `pr-<n>`. */
  function checkOut(pr: PullRequest) {
    const ops = useOperationsStore();
    if (!pr.fork) return ops.switchTo(pr.head);
    void ops.run((r) => api.checkOutForkRequest(r, pr.number), t("forge.checkingOut", { branch: forkBranch(pr) }));
  }

  /** Runs the failed jobs again, after asking: it uses the forge's runners. */
  async function runAgain(p: Pipeline) {
    const ok = await dialogs.confirm({
      title: t("forge.runAgain.title", { name: p.name, number: p.number }),
      message: t("forge.runAgain.message", { forge: github.words.forge, branch: p.branch }),
      confirmLabel: t("forge.runAgain.confirm"),
    });
    if (!ok) return;
    try {
      notices.say(await api.runPipelineAgain(path(), p.id), { url: p.url });
      await github.load();
    } catch (e) {
      notices.fail(e);
    }
  }

  function newRelease(tag?: string) {
    dialogs.open("release", { tag: tag ?? null });
  }

  /** Publish a draft, after asking: everyone can see it then, and watchers are told. */
  async function publish(r: Release) {
    const ok = await dialogs.confirm({
      title: t("forge.publish.title", { name: r.name }),
      message:
        t("forge.publish.message", { forge: github.words.forge, tag: r.tag }) +
        (r.files.length ? ` ${t("forge.publish.files", { n: r.files.length }, r.files.length)}` : ""),
      lines: r.files.length ? r.files.map((f) => f.name) : undefined,
      warning: publishWarning(r),
      confirmLabel: t("forge.publish.confirm"),
    });
    if (!ok) return;
    try {
      const done = await api.publishRelease(path(), r.id);
      notices.say(t("forge.published", { name: done.name }), { url: done.url });
      await github.load();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** What the publish question warns about: a build of the tag still running or failed, no files. */
  function publishWarning(r: Release): string | undefined {
    const run = r.runs?.[0];
    const facts = run && { name: run.name, number: run.number, tag: r.tag };
    if (facts && (run.state === "running" || run.state === "queued" || run.state === "waiting")) return t("forge.publish.running", facts);
    if (facts && run.state === "failure") return t("forge.publish.failed", facts);
    if (!r.files.length) return t("forge.publish.noFiles");
    return undefined;
  }

  /** Delete a draft, after asking; the tag stays. */
  async function deleteDraft(r: Release) {
    const ok = await dialogs.confirm({
      title: t("forge.deleteDraft.title", { name: r.name }),
      message: t("forge.deleteDraft.message", { tag: r.tag }),
      confirmLabel: t("forge.deleteDraft.confirm"),
      danger: true,
    });
    if (!ok) return;
    try {
      await api.deleteReleaseDraft(path(), r.id);
      notices.say(t("forge.deletedDraft", { name: r.name }));
      await github.load();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Attach files from this computer to a draft. */
  function attachFiles(r: Release) {
    dialogs.open("attachFiles", { release: r });
  }

  /** Delete one file of a draft, after asking. */
  async function deleteFile(r: Release, f: ReleaseFile) {
    const ok = await dialogs.confirm({
      title: t("forge.deleteFile.title", { file: f.name }),
      message: t("forge.deleteFile.message", { name: r.name }),
      confirmLabel: t("forge.deleteFile.confirm"),
      danger: true,
    });
    if (!ok) return;
    try {
      await api.deleteReleaseFile(path(), r.id, f.id);
      notices.say(t("forge.deletedFile", { file: f.name }));
      await github.load();
    } catch (e) {
      notices.fail(e);
    }
  }

  return { checksOf, localBranchOf, fetchCommand, show, checkOut, runAgain, newRelease, publish, deleteDraft, attachFiles, deleteFile };
});
