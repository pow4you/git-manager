<script setup lang="ts">
import { ideName } from "../ide";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { FileDiff, FileStatus, Hunk, Selection } from "../api";
import { api, errorText } from "../api";
import type { Token } from "../highlight";
import { languageFor, tokenize } from "../highlight";

type SectionName = "staged" | "unstaged";

const props = defineProps<{ repo: string; file: FileStatus; version: number }>();
const emit = defineEmits<{ changed: []; error: [message: string]; open: [path: string, line?: number] }>();

const diff = ref<FileDiff | null>(null);
const loading = ref(false);
const busy = ref(false);
const tokens = ref(new Map<string, Token[]>());

let loadToken = 0;
async function load() {
  const token = ++loadToken;
  loading.value = true;
  try {
    const d = await api.fileDiff(props.repo, props.file.path, props.file.untracked);
    if (token !== loadToken) return;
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

watch(() => [props.repo, props.file.path, props.version], load, { immediate: true });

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
  if (d.unstaged.hunks.length) list.push({ name: "unstaged", title: "Not staged", hunks: d.unstaged.hunks });
  if (d.staged.hunks.length) list.push({ name: "staged", title: "Staged", hunks: d.staged.hunks });
  return list;
});

const emptyMessage = computed(() => {
  const d = diff.value;
  if (!d) return loading.value ? "Loading..." : "";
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
    await api.applyLines(props.repo, props.file.path, untracked, section, selections);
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
  <section class="diff" :class="{ busy }">
    <header class="bar">
      <span class="path" :title="file.path">{{ file.path }}</span>
      <span v-if="file.conflicted" class="badge stale">conflict</span>
      <button
        :disabled="file.worktree === 'D'"
        title="Double-click a line to open the file at that line"
        @click="emit('open', file.path, firstLine)"
      >
        Open in {{ ideName }}
      </button>
    </header>

    <div class="scroll">
      <p v-if="file.conflicted" class="notice">
        This file has merge conflicts. Resolve them in {{ ideName }}, then tick the file to mark it resolved.
      </p>
      <p v-if="emptyMessage" class="notice muted">{{ emptyMessage }}</p>

      <div v-for="sec in sections" :key="sec.name" class="section">
        <h3>
          {{ sec.title }}
          <span class="muted hint">{{ diff?.lineStaging ? sectionLabel(sec.name) : "" }}</span>
        </h3>
        <div v-for="(hunk, h) in sec.hunks" :key="hunk.id" class="hunk">
          <div class="hunk-head">
            <button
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
            @dblclick="file.worktree !== 'D' && emit('open', file.path, line.newNo ?? line.oldNo ?? undefined)"
          >
            <span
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
  gap: 8px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--border);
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
  padding-bottom: 16px;
}

.notice {
  margin: 12px 16px;
}

.section h3 {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  align-items: baseline;
  gap: 10px;
  margin: 0;
  padding: 6px 12px;
  font-size: 12px;
  font-weight: 600;
  background: var(--bg-subtle);
  border-bottom: 1px solid var(--border);
}

.hint {
  font-weight: normal;
}

.hunk {
  margin: 8px 12px 0;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
}

.hunk-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 3px 6px;
  background: var(--bg-subtle);
  border-bottom: 1px solid var(--border);
}

.hunk-head .mono {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.line {
  display: grid;
  grid-template-columns: 24px 40px 40px 14px 1fr;
  font-family: var(--mono);
  font-size: 12px;
  line-height: 18px;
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
  padding-right: 6px;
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
  padding-right: 12px;
  font-family: inherit;
  user-select: text;
}

.tok {
  color: var(--light);
}

@media (prefers-color-scheme: dark) {
  .tok {
    color: var(--dark);
  }
}

.check {
  width: 14px;
  height: 14px;
  padding: 0;
  border: 1.5px solid var(--text-muted);
  border-radius: 3px;
  background: var(--bg);
  flex: none;
}

.check.small {
  width: 12px;
  height: 12px;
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
  width: 3px;
  height: 6px;
  border: solid #fff;
  border-width: 0 1.5px 1.5px 0;
  transform: translate(-50%, -50%) rotate(45deg);
}

.eof {
  font-style: italic;
}
</style>
