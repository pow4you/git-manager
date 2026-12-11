<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { OperationState, Plan, PlanCommit, Step, StepAction } from "@/api";
import { useEscapeLayer } from "@/layers";
import { api, errorText, relativeTime } from "@/api";
import { startDrag, type DropDetail } from "@/drag";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";

// `preset` comes from the commit menu's shortcuts (Reword, Squash into previous, Drop) or from
// dragging a commit in the graph (a new order, oldest first).
const { request } = defineProps<{ request: DialogRequest<"reshape"> }>();
const props = { repo: useReposStore().current?.path ?? "", base: request.base, preset: request.preset };
const dialogs = useDialogsStore();
const close = () => dialogs.close(request);
/** A split stops the rebase so the commit can be redone in parts in Changes. */
async function applied(state: OperationState) {
  close();
  useOperationsStore().afterOperation(state);
  await useRepoStore().refresh();
}

interface Row extends PlanCommit {
  action: StepAction;
  /** Message as edited in the dialog. */
  draft: string;
  /** The user typed in the message box; stop filling it automatically. */
  touched: boolean;
}

const plan = ref<Plan | null>(null);
const rows = ref<Row[]>([]);
const loading = ref(true);
const busy = ref(false);
useEscapeLayer(() => !busy.value && close());
const error = ref<string | null>(null);

onMounted(async () => {
  try {
    const p = await api.reshapeLoad(props.repo, props.base);
    plan.value = p;
    rows.value = p.commits.map((c) => ({
      ...c,
      action: (c.hash === props.preset?.hash && props.preset.action) || "pick",
      draft: c.message,
      touched: false,
    }));
    const order = props.preset?.order;
    if (order) {
      const at = (h: string) => (order.includes(h) ? order.indexOf(h) : order.length);
      rows.value.sort((a, b) => at(a.hash) - at(b.hash));
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
});

const ACTIONS: { value: StepAction; label: string }[] = [
  { value: "pick", label: "Keep" },
  { value: "reword", label: "Reword" },
  { value: "squash", label: "Squash into previous" },
  { value: "split", label: "Split" },
  { value: "drop", label: "Drop" },
];

/** Index of the commit each row would be squashed into, or null. */
function leaderOf(i: number): number | null {
  for (let j = i - 1; j >= 0; j--) {
    const a = rows.value[j].action;
    if (a === "drop") continue;
    if (a === "squash") continue;
    return j;
  }
  return null;
}

/** Rows squashed into row i. */
function squashedInto(i: number): Row[] {
  const out: Row[] = [];
  for (let j = i + 1; j < rows.value.length; j++) {
    const a = rows.value[j].action;
    if (a === "drop") continue;
    if (a !== "squash") break;
    out.push(rows.value[j]);
  }
  return out;
}

const problems = computed(() => {
  const list: string[] = [];
  rows.value.forEach((r, i) => {
    if (r.action !== "squash") return;
    const lead = leaderOf(i);
    if (lead === null) list.push(`"${r.subject}" has no earlier commit to be squashed into.`);
    else if (rows.value[lead].action === "split")
      list.push(`"${r.subject}" cannot be squashed into a commit that is being split.`);
  });
  if (rows.value.length && rows.value.every((r) => r.action === "drop"))
    list.push("Dropping every commit is not supported here.");
  return list;
});

function showsMessage(i: number): boolean {
  const r = rows.value[i];
  if (r.action === "reword") return true;
  return (r.action === "pick") && squashedInto(i).length > 0;
}

// Fill the message of a squash group with all its messages until the user edits it.
watch(
  () => rows.value.map((r) => r.action + r.hash).join(),
  () => {
    rows.value.forEach((r, i) => {
      if (r.touched) return;
      const extra = r.action === "pick" || r.action === "reword" ? squashedInto(i) : [];
      r.draft = [r.message, ...extra.map((x) => x.message)].join("\n\n");
    });
  },
);

const changed = computed(
  () =>
    rows.value.some((r, i) => r.hash !== plan.value?.commits[i]?.hash || r.action !== "pick") ||
    rows.value.some((r) => r.touched && r.draft.trim() !== r.message.trim()),
);

const summary = computed(() => {
  const parts: string[] = [];
  const count = (a: StepAction) => rows.value.filter((r) => r.action === a).length;
  if (rows.value.some((r, i) => r.hash !== plan.value?.commits[i]?.hash)) parts.push("reordered");
  if (count("reword")) parts.push(`${count("reword")} reworded`);
  if (count("squash")) parts.push(`${count("squash")} squashed`);
  if (count("split")) parts.push(`${count("split")} split`);
  if (count("drop")) parts.push(`${count("drop")} dropped`);
  if (rows.value.some((r) => r.touched && r.draft.trim() !== r.message.trim()) && !count("reword"))
    parts.push("message edited");
  return parts.length ? `Changes: ${parts.join(", ")}.` : "No changes yet.";
});

function move(from: number, to: number) {
  if (to < 0 || to >= rows.value.length || from === to) return;
  const list = [...rows.value];
  const [r] = list.splice(from, 1);
  list.splice(to, 0, r);
  rows.value = list;
}

/** A row dropped on another takes its place. */
function onDrop(e: Event, i: number) {
  const from = rows.value.findIndex((r) => r.hash === (e as CustomEvent<DropDetail>).detail.payload.id);
  if (from >= 0) move(from, i);
}

function steps(): Step[] {
  return rows.value.map((r, i) => {
    let message: string | null = null;
    if ((r.action === "pick" || r.action === "reword") && (showsMessage(i) || r.touched)) {
      if (r.draft.trim() !== r.message.trim() || squashedInto(i).length) message = r.draft;
    }
    return { hash: r.hash, action: r.action, message };
  });
}

async function apply() {
  if (!plan.value) return;
  busy.value = true;
  error.value = null;
  try {
    const state = await api.reshapeApply(
      props.repo,
      plan.value.branch,
      plan.value.base,
      steps(),
      `Reshape ${plan.value.branch}`,
    );
    await applied(state);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && close()">
    <div class="dialog" role="dialog" aria-label="Reshape branch">
      <header>
        <h2>Reshape {{ plan?.branch ?? "branch" }}</h2>
        <p v-if="plan" class="muted">
          Oldest first, on top of
          <span class="mono">{{ plan.base.slice(0, 8) }}</span> {{ plan.baseSubject }}. Drag rows to reorder.
        </p>
      </header>

      <div class="body">
        <div v-if="loading" class="muted">Loading commits...</div>
        <ol v-else class="rows">
          <li
            v-for="(r, i) in rows"
            :key="r.hash"
            :class="r.action"
            data-accept="reshape-row"
            :data-drop-id="r.hash"
            :data-hint-reshape-row="`Move to position ${i + 1}`"
            @pointerdown="!busy && startDrag($event, { tags: ['reshape-row'], id: r.hash, label: `${r.hash.slice(0, 7)} ${r.subject}` })"
            @gm-drop="onDrop($event, i)"
          >
            <div class="row">
              <span class="handle muted" title="Drag to reorder">::</span>
              <select v-model="r.action" :disabled="busy">
                <option v-for="a in ACTIONS" :key="a.value" :value="a.value">{{ a.label }}</option>
              </select>
              <span class="mono muted">{{ r.hash.slice(0, 7) }}</span>
              <span class="subject" :title="r.message">{{ r.subject }}</span>
              <span class="muted when">{{ relativeTime(r.time) }}</span>
              <span class="moves">
                <button class="mini" :disabled="busy || i === 0" title="Move up" @click="move(i, i - 1)">&uarr;</button>
                <button class="mini" :disabled="busy || i === rows.length - 1" title="Move down" @click="move(i, i + 1)">
                  &darr;
                </button>
              </span>
            </div>
            <textarea
              v-if="showsMessage(i)"
              v-model="r.draft"
              class="message"
              rows="3"
              :disabled="busy"
              :placeholder="r.action === 'reword' ? 'New message' : 'Message for the combined commit'"
              @input="r.touched = true"
            />
            <p v-if="r.action === 'split'" class="note muted">
              The rebase stops here. Commit the changes in parts from Changes, then press Continue.
            </p>
          </li>
        </ol>
        <ul v-if="problems.length" class="problems">
          <li v-for="p in problems" :key="p">{{ p }}</li>
        </ul>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <span class="muted small">{{ plan ? summary : "" }} Undo is available afterwards.</span>
        <button :disabled="busy" @click="close">Cancel</button>
        <button class="primary" :disabled="busy || !plan || !changed || problems.length > 0" @click="apply">
          {{ busy ? "Applying..." : "Apply" }}
        </button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: var(--backdrop);
}

.dialog {
  display: flex;
  flex-direction: column;
  width: min(47.5rem, 94vw);
  max-height: 88vh;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: 0.625rem;
  box-shadow: var(--shadow-dialog);
}

header {
  padding: 1rem 1.25rem 0.5rem;
}

h2 {
  margin: 0 0 0.25rem;
  font-size: 1rem;
}

header p {
  margin: 0;
}

.body {
  flex: 1;
  overflow: auto;
  padding: 0.25rem 1.25rem 0.75rem;
}

.rows {
  list-style: none;
  margin: 0;
  padding: 0;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.rows > li {
  display: grid;
  padding: 0.375rem 0.625rem;
  background: var(--bg);
}

.rows > li + li {
  border-top: 0.0625rem solid var(--border);
}

.rows > li.drop .subject {
  text-decoration: line-through;
  color: var(--text-muted);
}

.rows > li.squash {
  padding-left: 1.75rem;
}

.row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.handle {
  cursor: grab;
  font-family: var(--mono);
  user-select: none;
}

select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.125rem 0.25rem;
  width: 10.5rem;
}

.subject {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  font-size: 0.75rem;
  white-space: nowrap;
}

.moves {
  display: flex;
  gap: 0.125rem;
}

.mini {
  padding: 0 0.375rem;
  font-size: 0.75rem;
}

.message {
  width: calc(100% - 2.25rem);
  margin: 0.375rem 0 0.125rem 2.25rem;
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  resize: vertical;
  user-select: text;
}

.note {
  margin: 0.25rem 0 0 2.25rem;
  font-size: 0.75rem;
}

.problems {
  margin: 0.625rem 0 0;
  padding-left: 1.125rem;
  color: var(--danger);
}

.error {
  color: var(--danger);
  margin: 0;
  padding: 0 1.25rem 0.5rem;
  white-space: pre-wrap;
  user-select: text;
}

.small {
  font-size: 0.75rem;
  flex: 1;
}

footer {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}
</style>
