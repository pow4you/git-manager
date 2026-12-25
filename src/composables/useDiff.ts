import type { InjectionKey } from "vue";
import { computed, inject, onBeforeUnmount, onMounted, provide, reactive, ref, shallowRef, watch } from "vue";
import type { FileDiff, FileStatus, Hunk, Selection } from "@/api";
import { NOT_DOWNLOADED } from "@/viewmodels/history";
import type { GrammarState, Token } from "@/highlight";
import { languageFor, tokenize } from "@/highlight";
import { formatSize } from "@/cloneOptions";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import type { Ranges } from "@/inlineDiff";
import { changedWords } from "@/inlineDiff";
import { useNoticesStore } from "@/stores/notices";
import { useReposStore } from "@/stores/repos";
import { hasLines, mediaKind } from "@/media/kinds";
import { newest } from "@/newest";
import { pathIn } from "@/paths";
import { useHistoryVM } from "@/viewmodels/history";
import { useChangesVM } from "@/viewmodels/changes";
import { useSyncVM } from "@/viewmodels/sync";
import { useAppVM } from "@/viewmodels/app";

/** A file of a commit, shown read-only against the commit's first parent. */
export interface CommitFileRef {
  hash: string;
  path: string;
  oldPath: string | null;
  status: string;
}

/** Lines that Show more adds to a long diff. */
export const MORE_LINES = 1000;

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
  /** Lines left out at the end. */
  more: number;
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

/** Puts the lines of `old` in the place of the same ones in `next`, a longer part of the same diff, so
 * what is on screen is not drawn again. False when the diff changed in between. */
function keepShown(old: FileDiff, next: FileDiff): boolean {
  const pairs = [
    [old.staged.hunks, next.staged.hunks],
    [old.unstaged.hunks, next.unstaged.hunks],
  ];
  if (!pairs.every(([a, b]) => a.every((h, i) => h.id === b[i]?.id && h.lines.length <= b[i].lines.length))) return false;
  for (const [a, b] of pairs) a.forEach((h, i) => (b[i].lines = [...h.lines, ...b[i].lines.slice(h.lines.length)]));
  return true;
}

/** Loads a file's diff, highlights it, and stages or unstages lines and hunks of it. */
function createDiff(source: () => DiffSource) {
  const notices = useNoticesStore();
  const repos = useReposStore();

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

  // Replaced as a whole, so its thousands of lines need no proxies.
  const diff = shallowRef<FileDiff | null>(null);
  const loading = ref(false);
  const busy = ref(false);
  const tokens = shallowRef(new Map<string, Token[]>());

  /** The file shown, how many of its lines were asked for (the backend's first part when unset),
   * and whether to read it although it is large and new. */
  let shown = "";
  let lines: number | undefined;
  let big = false;

  const loadToken = newest();
  /** Loads the diff; `more`: a longer part of the one shown. */
  async function load(more = false) {
    const token = loadToken.begin();
    const repoPath = repos.current?.path;
    const { file, commit } = source();
    if (!repoPath || (!file && !commit)) return;
    const key = JSON.stringify([repoPath, commit?.hash, file?.path ?? commit?.path]);
    if (key !== shown) {
      shown = key;
      lines = undefined;
      big = false;
    }
    loading.value = true;
    notDownloaded.value = false;
    const fetchContents = download;
    download = false;
    try {
      let d: FileDiff;
      if (commit) {
        const c = await useHistoryVM().commitFileDiff(repoPath, commit.hash, commit.path, commit.oldPath, fetchContents, lines);
        if (!token()) return;
        firstParent.value = c.firstParent;
        notText.value = !c.text;
        // Shown as one section; the staged side stays empty.
        d = {
          path: c.path,
          staged: { hunks: [], binary: false, moreLines: 0 },
          unstaged: c.section,
          untracked: false,
          askFirst: null,
          lineStaging: false,
        };
      } else {
        d = await useChangesVM().fileDiff(repoPath, file!.path, file!.untracked, lines, big);
        if (!token()) return;
      }
      const same = more && !!diff.value && keepShown(diff.value, d);
      diff.value = d;
      void highlight(d, token, same);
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
    () => [repos.current?.path, path.value, source().file ? useSyncVM().version : 0, source().commit?.hash],
    () => load(),
    { immediate: true },
  );

  /** How far one side of a hunk is highlighted: its lines so far, and the grammar after them. */
  interface Side {
    lines: number;
    state?: GrammarState;
  }
  let sides = new Map<string, Side>();

  // Highlight each side of each hunk separately so the grammar sees real source order. With
  // `more`, only the lines that joined a diff already highlighted: those shown stay as they are.
  async function highlight(d: FileDiff, token: () => boolean, more: boolean) {
    const lang = languageFor(d.path);
    if (!lang) {
      tokens.value = new Map();
      return;
    }
    const map = new Map(more ? tokens.value : []);
    const done = new Map(more ? sides : []);
    const sections: [SectionName, Hunk[]][] = [
      ["staged", d.staged.hunks],
      ["unstaged", d.unstaged.hunks],
    ];
    try {
      for (const [name, hunks] of sections) {
        for (const [h, hunk] of hunks.entries()) {
          for (const [side, other] of [["-", "+"], ["+", "-"]] as const) {
            const key = `${name}:${h}:${side}`;
            const before = done.get(key) ?? { lines: 0 };
            const all = hunk.lines.flatMap((l, i) => (l.kind !== other ? [i] : []));
            const fresh = all.slice(before.lines);
            const found = await tokenize(fresh.map((i) => hunk.lines[i].text), lang, before.state);
            if (!found) continue;
            // Unchanged lines take the new side's colours.
            fresh.forEach((i, n) => {
              if ((side === "+" || hunk.lines[i].kind === "-") && found.lines[n]) map.set(`${name}:${h}:${i}`, found.lines[n]);
            });
            done.set(key, { lines: all.length, state: found.state });
          }
        }
      }
    } catch {
      return; // Highlighting is cosmetic; plain text stays.
    }
    if (!token()) return;
    tokens.value = map;
    sides = done;
  }

  const sections = computed(() => {
    const d = diff.value;
    if (!d) return [];
    const list: DiffSectionView[] = [];
    if (readonly.value) {
      const title = firstParent.value ? t("diff.mergeTitle", { hash: shortSha(firstParent.value) }) : "";
      if (d.unstaged.hunks.length) list.push({ name: "unstaged", title, hunks: d.unstaged.hunks, more: d.unstaged.moreLines });
      return list;
    }
    if (d.unstaged.hunks.length)
      list.push({ name: "unstaged", title: t("diff.notStaged"), hunks: d.unstaged.hunks, more: d.unstaged.moreLines });
    if (d.staged.hunks.length) list.push({ name: "staged", title: t("diff.staged"), hunks: d.staged.hunks, more: d.staged.moreLines });
    return list;
  });

  // ----- Pictures, sounds, videos, PDFs and documents -----

  /** The file whose preview was asked for with the switch; the next file starts with its lines. */
  const asked = ref("");
  const kind = computed(() => (conflicted.value || notDownloaded.value ? null : mediaKind(path.value)));
  /** A preview on a switch: a document, or a picture that is text. */
  const canPreview = computed(() => !!kind.value && (kind.value === "document" || hasLines(path.value)));
  /** Shows how the file looks instead of its lines. */
  const previewing = computed(() => !!kind.value && (!canPreview.value || asked.value === path.value));
  function showPreview(on: boolean) {
    asked.value = on ? path.value : "";
  }

  /** Nothing to show yet. */
  const waiting = computed(() => !diff.value && loading.value);
  const emptyMessage = computed(() => {
    const d = diff.value;
    if (!d) return notDownloaded.value && !loading.value ? t("diff.empty.notDownloaded") : "";
    if (readonly.value) {
      if (d.unstaged.binary) return t("diff.empty.binaryCommit");
      if (notText.value) return t("diff.empty.notUtf8Commit");
      if (!sections.value.length) return t("diff.empty.noContentCommit");
      return "";
    }
    if (d.askFirst !== null) return t("diff.empty.askFirst", { size: formatSize(d.askFirst) });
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
    // The end of a long hunk may not be shown yet; it goes along.
    await apply(section, [{ hunk: h, id: hunk.id, lines: [], whole: true }]);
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
      notices.clearError();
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

  /** Shows the next part of a long diff, and what was shown stays. */
  function showMore() {
    const count = (s: DiffSectionView) => s.hunks.reduce((n, h) => n + h.lines.length, 0);
    lines = Math.max(...sections.value.map(count)) + MORE_LINES;
    void load(true);
  }

  /** Reads a large new file after all. */
  function readBig() {
    big = true;
    void load();
  }

  /** Fetches the file's contents (one batch for both sides), then shows the diff. */
  function downloadContents() {
    download = true;
    void load();
  }

  /** Not text: it opens in its own application instead of the IDE. */
  const binary = computed(() => (!!mediaKind(path.value) && !hasLines(path.value)) || !!diff.value?.staged.binary || !!diff.value?.unstaged.binary);
  function openInApplication() {
    const repo = useReposStore().current?.path;
    if (repo && !deleted.value) void useAppVM().openFile(pathIn(repo, path.value));
  }

  /** Opens the file in the IDE, at a line. Not for a deleted file. */
  function open(line?: number) {
    if (!deleted.value) void useAppVM().openRepoInIde(path.value, line);
  }

  return reactive({
    source: computed(source),
    readonly,
    path,
    deleted,
    binary,
    openInApplication,
    conflicted,
    firstParent,
    diff,
    busy,
    loading,
    tokens,
    words,
    sections,
    waiting,
    emptyMessage,
    notDownloaded,
    canPreview,
    previewing,
    showPreview,
    downloadContents,
    showMore,
    readBig,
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
