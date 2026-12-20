import type { InjectionKey } from "vue";
import { computed, inject, onBeforeUnmount, onMounted, provide, reactive, ref, watch } from "vue";
import type { FileDiff, FileStatus, Hunk, Selection } from "@/api";
import { NOT_DOWNLOADED } from "@/api";
import type { Token } from "@/highlight";
import { languageFor, tokenize } from "@/highlight";
import { t } from "@/i18n";
import type { Ranges } from "@/inlineDiff";
import { changedWords } from "@/inlineDiff";
import { useNoticesStore } from "@/stores/notices";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { newest } from "@/newest";
import { useHistoryVM } from "@/viewmodels/history";
import { useChangesVM } from "@/viewmodels/changes";

/** A file of a commit, shown read-only against the commit's first parent. */
export interface CommitFileRef {
  hash: string;
  path: string;
  oldPath: string | null;
  status: string;
}

export type SectionName = "staged" | "unstaged";

/** What a diff shows: a work tree file (with staging) or a file of a commit (read-only). */
export interface DiffSource {
  file?: FileStatus | null;
  commit?: CommitFileRef | null;
  /** Shown as a preview with a close button. */
  closable?: boolean;
}

export interface DiffSectionView {
  name: SectionName;
  title: string;
  hunks: Hunk[];
}

interface Pos {
  section: SectionName;
  hunk: number;
  line: number;
}

const order = (p: { hunk: number; line: number }) => p.hunk * 1_000_000 + p.line;

function inRange(d: { start: Pos; end: Pos }, hunk: number, line: number) {
  const k = order({ hunk, line });
  const [a, b] = [order(d.start), order(d.end)].sort((x, y) => x - y);
  return k >= a && k <= b;
}

/** Loads a file's diff, highlights it, and stages or unstages lines and hunks of it. */
function createDiff(source: () => DiffSource) {
  const notices = useNoticesStore();
  const operations = useOperationsStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const settings = useSettingsStore();

  const readonly = computed(() => !!source().commit);
  const path = computed(() => source().file?.path ?? source().commit?.path ?? "");
  const deleted = computed(() => {
    const { file, commit } = source();
    return file ? file.worktree === "D" : commit?.status === "D";
  });
  const conflicted = computed(() => !!source().file?.conflicted);
  /** For merge commits: the first parent the preview compares with. */
  const firstParent = ref<string | null>(null);
  const notText = ref(false);
  /** A commit's file whose contents this partial clone has not downloaded. */
  const notDownloaded = ref(false);
  /** The Download button was pressed: the next load may fetch the contents. */
  let download = false;

  const diff = ref<FileDiff | null>(null);
  const loading = ref(false);
  const busy = ref(false);
  const tokens = ref(new Map<string, Token[]>());

  const loadToken = newest();
  async function load() {
    const token = loadToken.begin();
    const repoPath = repos.current?.path;
    const { file, commit } = source();
    if (!repoPath || (!file && !commit)) return;
    loading.value = true;
    notDownloaded.value = false;
    const fetchContents = download;
    download = false;
    try {
      let d: FileDiff;
      if (commit) {
        const c = await useHistoryVM().commitFileDiff(repoPath, commit.hash, commit.path, commit.oldPath, fetchContents);
        if (!token()) return;
        firstParent.value = c.firstParent;
        notText.value = !c.text;
        // Shown as one section; the staged side stays empty.
        d = {
          path: c.path,
          staged: { hunks: [], binary: false },
          unstaged: c.section,
          untracked: false,
          tooLarge: c.tooLarge,
          lineStaging: false,
        };
      } else {
        d = await useChangesVM().fileDiff(repoPath, file!.path, file!.untracked);
        if (!token()) return;
      }
      diff.value = d;
      void highlight(d, token);
    } catch (e) {
      if (token()) {
        diff.value = null;
        if (String(e).startsWith(NOT_DOWNLOADED)) notDownloaded.value = true;
        else notices.fail(e);
      }
    } finally {
      if (token()) loading.value = false;
    }
  }

  // A work tree file reloads whenever the work tree changes; a commit's file does not change.
  watch(
    () => [repos.current?.path, path.value, source().file ? repo.version : 0, source().commit?.hash],
    load,
    { immediate: true },
  );

  // Highlight each side of each hunk separately so the grammar sees real source order.
  async function highlight(d: FileDiff, token: () => boolean) {
    const lang = languageFor(d.path);
    if (!lang) {
      tokens.value = new Map();
      return;
    }
    const map = new Map<string, Token[]>();
    const sections: [SectionName, Hunk[]][] = [
      ["staged", d.staged.hunks],
      ["unstaged", d.unstaged.hunks],
    ];
    try {
      for (const [name, hunks] of sections) {
        for (const [h, hunk] of hunks.entries()) {
          const oldIdx: number[] = [];
          const newIdx: number[] = [];
          hunk.lines.forEach((l, i) => {
            if (l.kind !== "+") oldIdx.push(i);
            if (l.kind !== "-") newIdx.push(i);
          });
          const [oldTokens, newTokens] = await Promise.all([
            tokenize(oldIdx.map((i) => hunk.lines[i].text), lang),
            tokenize(newIdx.map((i) => hunk.lines[i].text), lang),
          ]);
          oldIdx.forEach((i, n) => {
            if (hunk.lines[i].kind === "-" && oldTokens?.[n]) map.set(`${name}:${h}:${i}`, oldTokens[n]);
          });
          newIdx.forEach((i, n) => {
            if (newTokens?.[n]) map.set(`${name}:${h}:${i}`, newTokens[n]);
          });
        }
      }
    } catch {
      return; // Highlighting is cosmetic; plain text stays.
    }
    if (token()) tokens.value = map;
  }

  const sections = computed(() => {
    const d = diff.value;
    if (!d) return [];
    const list: DiffSectionView[] = [];
    if (readonly.value) {
      const title = firstParent.value ? t("diff.mergeTitle", { hash: firstParent.value.slice(0, 7) }) : "";
      if (d.unstaged.hunks.length) list.push({ name: "unstaged", title, hunks: d.unstaged.hunks });
      return list;
    }
    if (d.unstaged.hunks.length) list.push({ name: "unstaged", title: t("diff.notStaged"), hunks: d.unstaged.hunks });
    if (d.staged.hunks.length) list.push({ name: "staged", title: t("diff.staged"), hunks: d.staged.hunks });
    return list;
  });

  const emptyMessage = computed(() => {
    const d = diff.value;
    if (!d && loading.value) return t("diff.loading");
    if (!d) return notDownloaded.value ? t("diff.empty.notDownloaded") : "";
    if (readonly.value) {
      if (d.tooLarge) return t("diff.empty.tooLargeCommit", { ide: settings.ideName });
      if (d.unstaged.binary) return t("diff.empty.binaryCommit");
      if (notText.value) return t("diff.empty.notUtf8Commit");
      if (!sections.value.length) return t("diff.empty.noContentCommit");
      return "";
    }
    if (d.tooLarge) return t("diff.empty.tooLarge");
    if (d.staged.binary || d.unstaged.binary) return t("diff.empty.binary");
    if (!d.lineStaging) return t("diff.empty.notUtf8");
    if (!sections.value.length) return t("diff.empty.noContent");
    return "";
  });

  const lineStaging = computed(() => !!diff.value?.lineStaging);

  /** The changed words of lines that were changed rather than added or removed, by
   * `section:hunk:line`. */
  const words = computed(() => {
    const map = new Map<string, Ranges>();
    for (const s of sections.value)
      s.hunks.forEach((hunk, h) => {
        for (const [i, r] of changedWords(hunk.lines)) map.set(`${s.name}:${h}:${i}`, r);
      });
    return map;
  });

  function section(name: SectionName) {
    return sections.value.find((s) => s.name === name) ?? null;
  }

  // ----- Line selection: press on a changed line's gutter, or drag across several, to move them -----

  const drag = ref<{ start: Pos; end: Pos } | null>(null);

  function picking(section: SectionName, hunk: number, line: number): boolean {
    const d = drag.value;
    return !!d && d.start.section === section && inRange(d, hunk, line);
  }

  function gutterDown(e: MouseEvent, section: SectionName, hunk: number, line: number) {
    if (busy.value || !lineStaging.value || e.button !== 0) return;
    e.preventDefault();
    const p = { section, hunk, line };
    drag.value = { start: p, end: p };
  }

  function gutterEnter(section: SectionName, hunk: number, line: number) {
    if (drag.value && drag.value.start.section === section) drag.value = { ...drag.value, end: { section, hunk, line } };
  }

  async function onMouseUp() {
    const d = drag.value;
    drag.value = null;
    if (!d || !diff.value) return;
    const hunks = d.start.section === "staged" ? diff.value.staged.hunks : diff.value.unstaged.hunks;
    const selections: Selection[] = [];
    hunks.forEach((hunk, h) => {
      const lines = hunk.lines.map((l, i) => (l.kind !== " " && inRange(d, h, i) ? i : -1)).filter((i) => i >= 0);
      if (lines.length) selections.push({ hunk: h, id: hunk.id, lines });
    });
    await apply(d.start.section, selections);
  }

  async function toggleHunk(section: SectionName, h: number) {
    const hunk = sectionHunks(section)[h];
    if (busy.value || !lineStaging.value || !hunk) return;
    const lines = hunk.lines.map((l, i) => (l.kind !== " " ? i : -1)).filter((i) => i >= 0);
    await apply(section, [{ hunk: h, id: hunk.id, lines }]);
  }

  const sectionHunks = (name: SectionName) => section(name)?.hunks ?? [];

  async function apply(section: SectionName, selections: Selection[]) {
    const repoPath = repos.current?.path;
    if (!selections.length || !diff.value || !repoPath) return;
    busy.value = true;
    try {
      // Once part of an untracked file is staged it is no longer untracked.
      const untracked = section === "unstaged" && diff.value.untracked;
      await useChangesVM().applyLines(repoPath, path.value, untracked, section, selections);
      void repo.refresh();
    } catch (e) {
      notices.fail(e);
      await load();
    } finally {
      busy.value = false;
    }
  }

  onMounted(() => window.addEventListener("mouseup", onMouseUp));
  onBeforeUnmount(() => window.removeEventListener("mouseup", onMouseUp));

  // First changed line, so "Open" lands where the changes are.
  const firstLine = computed(() => {
    const h = sections.value[0]?.hunks[0];
    return h ? Math.max(1, h.lines.find((l) => l.kind !== " ")?.newNo ?? h.newStart) : undefined;
  });

  /** Opens the file in the IDE, at a line. Not for a deleted file. */
  /** Fetches the file's contents (one batch for both sides), then shows the diff. */
  function downloadContents() {
    download = true;
    void load();
  }

  function open(line?: number) {
    if (!deleted.value) void operations.openInIde(path.value, line);
  }

  return reactive({
    source: computed(source),
    readonly,
    path,
    deleted,
    conflicted,
    firstParent,
    diff,
    busy,
    tokens,
    words,
    sections,
    emptyMessage,
    notDownloaded,
    downloadContents,
    lineStaging,
    firstLine,
    section,
    picking,
    gutterDown,
    gutterEnter,
    toggleHunk,
    open,
  });
}

export type DiffContext = ReturnType<typeof createDiff>;

const DIFF: InjectionKey<DiffContext> = Symbol("diff");

/** Creates the diff of a file for a DiffView and everything inside it. */
export function provideDiff(source: () => DiffSource): DiffContext {
  const diff = createDiff(source);
  provide(DIFF, diff);
  return diff;
}

/** The diff the component sits in. */
export function useDiff(): DiffContext {
  const diff = inject(DIFF);
  if (!diff) throw new Error("useDiff outside a DiffView");
  return diff;
}
