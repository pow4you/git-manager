<script setup lang="ts">
import { XIcon } from "lucide-vue-next";
import { storeToRefs } from "pinia";
import { useSettingsStore } from "../stores/settings";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { FileDiff, FileStatus, Hunk, Selection } from "../api";
import { api, errorText } from "../api";
import type { Token } from "../highlight";
import { languageFor, tokenize } from "../highlight";

const { ideName } = storeToRefs(useSettingsStore());

type SectionName = "staged" | "unstaged";

/** A file of a commit, shown read-only against the commit's first parent. */
export interface CommitFileRef {
  hash: string;
  path: string;
  oldPath: string | null;
  status: string;
}

// Either a work tree file (Changes, with staging) or a file of a commit (read-only preview).
const props = defineProps<{
  repo: string;
  file?: FileStatus;
  commit?: CommitFileRef;
  version?: number;
  closable?: boolean;
}>();
const emit = defineEmits<{
  changed: [];
  error: [message: string];
  open: [path: string, line?: number];
  close: [];
}>();

const readonly = computed(() => !!props.commit);
const path = computed(() => props.file?.path ?? props.commit?.path ?? "");
const deleted = computed(() => (props.file ? props.file.worktree === "D" : props.commit?.status === "D"));
const conflicted = computed(() => !!props.file?.conflicted);
/** For merge commits: the first parent the preview compares with. */
const firstParent = ref<string | null>(null);
const notText = ref(false);

const diff = ref<FileDiff | null>(null);
const loading = ref(false);
const busy = ref(false);
const tokens = ref(new Map<string, Token[]>());

let loadToken = 0;
async function load() {
  const token = ++loadToken;
  loading.value = true;
  try {
    let d: FileDiff;
    if (props.commit) {
      const c = await api.commitFileDiff(props.repo, props.commit.hash, props.commit.path, props.commit.oldPath);
      if (token !== loadToken) return;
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
      d = await api.fileDiff(props.repo, props.file!.path, props.file!.untracked);
      if (token !== loadToken) return;
    }
    diff.value = d;
    void highlight(d, token);
  } catch (e) {
    if (token === loadToken) {
      diff.value = null;
      emit("error", errorText(e));
    }
  } finally {
    if (token === loadToken) loading.value = false;
  }
}

watch(() => [props.repo, path.value, props.version, props.commit?.hash], load, { immediate: true });

// Highlight each side of each hunk separately so the grammar sees real source order.
async function highlight(d: FileDiff, token: number) {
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
  if (token === loadToken) tokens.value = map;
}

const sections = computed(() => {
  const d = diff.value;
  if (!d) return [];
  const list: { name: SectionName; title: string; hunks: Hunk[] }[] = [];
  if (readonly.value) {
    const title = firstParent.value ? `Merge commit, compared with its first parent ${firstParent.value.slice(0, 7)}` : "";
    if (d.unstaged.hunks.length) list.push({ name: "unstaged", title, hunks: d.unstaged.hunks });
    return list;
  }
  if (d.unstaged.hunks.length) list.push({ name: "unstaged", title: "Not staged", hunks: d.unstaged.hunks });
  if (d.staged.hunks.length) list.push({ name: "staged", title: "Staged", hunks: d.staged.hunks });
  return list;
});

const emptyMessage = computed(() => {
  const d = diff.value;
  if (!d) return loading.value ? "Loading..." : "";
  if (readonly.value) {
    if (d.tooLarge) return `This diff is too large to show here. Open the file in ${ideName.value}.`;
    if (d.unstaged.binary) return "Binary file.";
    if (notText.value) return "This file is not UTF-8 text.";
    if (!sections.value.length) return "No content changes (rename, mode change or empty file).";
    return "";
  }
  if (d.tooLarge) return "This diff is too large to show here. Stage the whole file, or open it in your IDE.";
  if (d.staged.binary || d.unstaged.binary) return "Binary file. Stage or unstage it as a whole from the file list.";
  if (!d.lineStaging) return "This file is not UTF-8 text. Stage or unstage it as a whole from the file list.";
  if (!sections.value.length) return "No content changes (mode change or empty file).";
  return "";
});

// --- Line selection: click a line's gutter, or drag across several, to move them. ---

interface Pos {
  section: SectionName;
  hunk: number;
  line: number;
}
const drag = ref<{ start: Pos; end: Pos } | null>(null);

const order = (p: Pos) => p.hunk * 1_000_000 + p.line;

function inDrag(section: SectionName, hunk: number, line: number): boolean {
  const d = drag.value;
  return !!d && d.start.section === section && inDragRange(d, hunk, line);
}

function onGutterDown(e: MouseEvent, section: SectionName, hunk: number, line: number) {
  if (busy.value || !diff.value?.lineStaging || e.button !== 0) return;
  e.preventDefault();
  const p = { section, hunk, line };
  drag.value = { start: p, end: p };
}

function onGutterEnter(section: SectionName, hunk: number, line: number) {
  if (drag.value && drag.value.start.section === section) drag.value = { ...drag.value, end: { section, hunk, line } };
}

async function onMouseUp() {
  const d = drag.value;
  drag.value = null;
  if (!d || !diff.value) return;
  const hunks = d.start.section === "staged" ? diff.value.staged.hunks : diff.value.unstaged.hunks;
  const selections: Selection[] = [];
  hunks.forEach((hunk, h) => {
    const lines = hunk.lines
      .map((l, i) => (l.kind !== " " && inDragRange(d, h, i) ? i : -1))
      .filter((i) => i >= 0);
    if (lines.length) selections.push({ hunk: h, id: hunk.id, lines });
  });
  await apply(d.start.section, selections);
}

function inDragRange(d: { start: Pos; end: Pos }, hunk: number, line: number) {
  const k = hunk * 1_000_000 + line;
  const [a, b] = [order(d.start), order(d.end)].sort((x, y) => x - y);
  return k >= a && k <= b;
}

async function toggleHunk(section: SectionName, h: number, hunk: Hunk) {
  if (busy.value || !diff.value?.lineStaging) return;
  const lines = hunk.lines.map((l, i) => (l.kind !== " " ? i : -1)).filter((i) => i >= 0);
  await apply(section, [{ hunk: h, id: hunk.id, lines }]);
}

async function apply(section: SectionName, selections: Selection[]) {
  if (!selections.length || !diff.value) return;
  busy.value = true;
  try {
    // Once part of an untracked file is staged it is no longer untracked.
    const untracked = section === "unstaged" && diff.value.untracked;
    await api.applyLines(props.repo, path.value, untracked, section, selections);
    emit("changed");
  } catch (e) {
    emit("error", errorText(e));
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

const sectionLabel = (name: SectionName) =>
  name === "staged" ? "Click lines to unstage them" : "Click lines to stage them";
</script>

<template>
  <section class="diff" :class="{ busy, readonly }">
    <header class="bar">
      <span class="path" :title="commit?.oldPath ? `${commit.oldPath} -> ${path}` : path">{{ path }}</span>
      <span v-if="conflicted" class="badge stale">conflict</span>
      <span v-if="readonly && firstParent" class="badge stale" title="Compared with the merge's first parent">merge</span>
      <button
        :disabled="deleted"
        title="Double-click a line to open the file at that line"
        @click="emit('open', path, firstLine)"
      >
        Open in {{ ideName }}
      </button>
      <button v-if="closable" class="close" title="Close the preview (Esc)" aria-label="Close the preview" @click="emit('close')">
        <XIcon :size="14" aria-hidden="true" />
      </button>
    </header>

    <div class="scroll">
      <p v-if="conflicted" class="notice">
        This file has merge conflicts. Resolve them in {{ ideName }}, then tick the file to mark it resolved.
      </p>
      <p v-if="emptyMessage" class="notice muted">{{ emptyMessage }}</p>

      <div v-for="sec in sections" :key="sec.name" class="section">
        <h3 v-if="sec.title || !readonly">
          {{ sec.title }}
          <span class="muted hint">{{ diff?.lineStaging ? sectionLabel(sec.name) : "" }}</span>
        </h3>
        <div v-for="(hunk, h) in sec.hunks" :key="hunk.id" class="hunk">
          <div class="hunk-head">
            <button
              v-if="!readonly"
              class="check"
              :class="{ on: sec.name === 'staged' }"
              :disabled="busy || !diff?.lineStaging"
              :title="sec.name === 'staged' ? 'Unstage this hunk' : 'Stage this hunk'"
              @click="toggleHunk(sec.name, h, hunk)"
            />
            <span class="mono muted">{{ hunk.header }}</span>
          </div>
          <div
            v-for="(line, i) in hunk.lines"
            :key="i"
            class="line"
            :class="[
              line.kind === '+' ? 'add' : line.kind === '-' ? 'del' : 'ctx',
              { picking: inDrag(sec.name, h, i) },
            ]"
            @dblclick="!deleted && emit('open', path, line.newNo ?? line.oldNo ?? undefined)"
          >
            <span
              v-if="!readonly"
              class="gutter"
              :class="{ change: line.kind !== ' ' }"
              @mousedown="line.kind !== ' ' && onGutterDown($event, sec.name, h, i)"
              @mouseenter="onGutterEnter(sec.name, h, i)"
            >
              <span v-if="line.kind !== ' '" class="check small" :class="{ on: sec.name === 'staged' }" />
            </span>
            <span class="no">{{ line.oldNo ?? "" }}</span>
            <span class="no">{{ line.newNo ?? "" }}</span>
            <span class="sign">{{ line.kind === " " ? "" : line.kind }}</span>
            <code class="code"
              ><template v-if="tokens.get(`${sec.name}:${h}:${i}`)"
                ><span
                  v-for="(t, n) in tokens.get(`${sec.name}:${h}:${i}`)"
                  :key="n"
                  class="tok"
                  :style="t.style"
                  >{{ t.content }}</span
                ></template
              ><template v-else>{{ line.text.replace(/\r$/, "") }}</template
              ><span v-if="line.noNewline" class="eof muted" title="No newline at end of file"> (no newline)</span></code
            >
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.diff {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.diff.busy .scroll {
  opacity: 0.7;
  cursor: progress;
}

.bar {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.375rem 0.75rem;
  border-bottom: 0.0625rem solid var(--border);
}

.path {
  flex: 1;
  min-width: 0;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.scroll {
  flex: 1;
  overflow: auto;
  padding-bottom: 1rem;
}

.notice {
  margin: 0.75rem 1rem;
}

.section h3 {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  align-items: baseline;
  gap: 0.625rem;
  margin: 0;
  padding: 0.375rem 0.75rem;
  font-size: 0.75rem;
  font-weight: 600;
  background: var(--bg-subtle);
  border-bottom: 0.0625rem solid var(--border);
}

.hint {
  font-weight: normal;
}

.hunk {
  margin: 0.5rem 0.75rem 0;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
}

.hunk-head {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.1875rem 0.375rem;
  background: var(--bg-subtle);
  border-bottom: 0.0625rem solid var(--border);
}

.hunk-head .mono {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.line {
  display: grid;
  grid-template-columns: 1.5rem 2.5rem 2.5rem 0.875rem 1fr;
  font-family: var(--mono);
  font-size: 0.75rem;
  line-height: 1.125rem;
}

.line.add {
  background: var(--diff-add);
}

.line.del {
  background: var(--diff-del);
}

.line.picking {
  background: var(--bg-selected);
}

.gutter {
  display: flex;
  align-items: center;
  justify-content: center;
}

.gutter.change {
  cursor: pointer;
}

.gutter.change:hover .check {
  border-color: var(--accent);
}

.no {
  padding-right: 0.375rem;
  text-align: right;
  color: var(--text-muted);
  user-select: none;
}

.sign {
  color: var(--text-muted);
  user-select: none;
}

.code {
  white-space: pre;
  padding-right: 0.75rem;
  font-family: inherit;
  user-select: text;
}

.tok {
  color: var(--light);
}

:root[data-theme="dark"] .tok {
  color: var(--dark);
}

.check {
  width: 0.875rem;
  height: 0.875rem;
  padding: 0;
  border: 0.09375rem solid var(--text-muted);
  border-radius: 0.1875rem;
  background: var(--bg);
  flex: none;
}

.check.small {
  width: 0.75rem;
  height: 0.75rem;
}

.check.on {
  background: var(--accent);
  border-color: var(--accent);
  position: relative;
}

.check.on::after {
  content: "";
  position: absolute;
  left: 50%;
  top: 45%;
  width: 0.1875rem;
  height: 0.375rem;
  border: solid var(--accent-contrast);
  border-width: 0 0.09375rem 0.09375rem 0;
  transform: translate(-50%, -50%) rotate(45deg);
}

.eof {
  font-style: italic;
}

.close {
  display: inline-flex;
  align-items: center;
  padding: 0.25rem 0.375rem;
}

.readonly .hunk-head {
  padding-left: 0.625rem;
}
</style>
