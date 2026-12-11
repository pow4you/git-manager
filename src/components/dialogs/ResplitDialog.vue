<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from "vue";
import type { GroupPreview, PlanCommit, ResplitSource } from "@/api";
import { useEscapeLayer } from "@/layers";
import { api, errorText } from "@/api";
import { startDrag, type DropDetail } from "@/drag";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";

const { request } = defineProps<{ request: DialogRequest<"resplit"> }>();
const repoStore = useRepoStore();
const props = reactive({
  repo: useReposStore().current?.path ?? "",
  branch: request.branch,
  // The host only opens this dialog while the branches are loaded.
  info: computed(() => repoStore.branchInfo!),
  /** Where the new branches start; the default branch when not given. */
  base: request.base,
  /** Start with "Move the commits off" ticked (commits that landed on a protected branch). */
  moveOff: request.moveOff,
  /** Where "Merge each new branch" merges: the layout's start branch, else the default branch. */
  mergeInto: computed(() => repoStore.roles?.startFrom ?? null),
  /** The branch is protected by its layout, so moving the commits off it is offered. */
  protectedBranch: computed(() => !!repoStore.roles?.protected.has(request.branch)),
  /** Start with "Make them child branches" ticked. */
  intoChildren: request.intoChildren,
});
const branch = request.branch;
const dialogs = useDialogsStore();
const close = () => dialogs.close(request);
async function created(message: string) {
  close();
  useNoticesStore().say(message);
  await repoStore.refresh();
}

interface Column {
  id: number;
  name: string;
  commits: string[];
}

const source = ref<ResplitSource | null>(null);
const baseRef = ref<string | null>(null);
const columns = ref<Column[]>([]);
const previews = ref<Map<number, GroupPreview>>(new Map());
const checking = ref(false);
const loading = ref(true);
const busy = ref(false);
useEscapeLayer(() => !busy.value && close());
const error = ref<string | null>(null);
const deleteSource = ref(false);
/** Move the commits off the source branch: it goes back to where it left the base. */
const moveOffSource = ref(!!props.moveOff);
/** Merge each new branch into the default branch afterwards. */
const mergeAfter = ref(false);
/** The new branches become child branches of this one, which is rebuilt as a merge of each. */
const asChildren = ref(!!props.intoChildren);
const mergeTarget = computed(() => {
  const d = props.mergeInto ?? props.info.defaultBranch;
  return d && d !== props.branch ? d : null;
});
const mergeTitle = computed(() =>
  mergeTarget.value
    ? `After creating the branches, merge each into ${mergeTarget.value} with a merge commit (git merge --no-ff), in board order. ${
        props.info.head === mergeTarget.value
          ? `${mergeTarget.value} is checked out, so its files are updated; uncommitted changes must be stashed first.`
          : `${mergeTarget.value} is not checked out, so this runs in memory.`
      } The merges stop at the first conflict; Undo reverts the branches and the merges together.`
    : "There is no default branch to merge into.",
);
let nextId = 1;

const baseOptions = computed(() => {
  const list = [props.info.defaultRemoteBranch, props.info.defaultBranch].filter((b): b is string => !!b);
  if (source.value && !list.includes(source.value.baseRef)) list.unshift(source.value.baseRef);
  return [...new Set(list)];
});

/** A commit given as the base (HEAD before the splitter ran) reads as that, not as a hash. */
function baseLabel(ref: string): string {
  return /^[0-9a-f]{40}$/.test(ref) ? `where ${props.branch} was before` : ref;
}

const existing = computed(() => new Set(props.info.branches.filter((b) => b.kind === "local").map((b) => b.branch)));

/** The naming rule's name for a commit (computed by the backend when the board loads). */
function nameOf(hash: string): string {
  const s = source.value;
  const i = s?.commits.findIndex((c) => c.hash === hash) ?? -1;
  return (s && i >= 0 ? s.names[i] : null) ?? "branch";
}

function uniqueName(wanted: string, taken: Set<string>): string {
  let name = wanted;
  for (let i = 2; existing.value.has(name) || taken.has(name); i++) name = `${wanted}-${i}`;
  taken.add(name);
  return name;
}

async function load(base: string | null) {
  loading.value = true;
  error.value = null;
  try {
    const s = await api.resplitLoad(props.repo, props.branch, base);
    source.value = s;
    baseRef.value = s.baseRef;
    onePerCommit();
    // The board opens with the suggested grouping; "One branch per commit" undoes it.
    if (s.commits.length > 1) await suggestBranches();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
}

function onePerCommit() {
  const s = source.value;
  if (!s) return;
  const taken = new Set<string>();
  columns.value = s.commits.map((c) => ({ id: nextId++, name: uniqueName(nameOf(c.hash), taken), commits: [c.hash] }));
}

onMounted(() => load(props.base ?? null));

const byHash = computed(() => new Map((source.value?.commits ?? []).map((c, i) => [c.hash, { ...c, index: i }])));

function commitsOf(col: Column): (PlanCommit & { index: number })[] {
  return col.commits
    .map((h) => byHash.value.get(h))
    .filter((c): c is PlanCommit & { index: number } => !!c)
    .sort((a, b) => a.index - b.index);
}

const unassigned = computed(() => {
  const used = new Set(columns.value.flatMap((c) => c.commits));
  return (source.value?.commits ?? []).filter((c) => !used.has(c.hash));
});

function moveTo(hash: string, target: number | "out" | "new") {
  for (const col of columns.value) col.commits = col.commits.filter((h) => h !== hash);
  if (target === "out") return;
  if (target === "new") {
    const taken = new Set(columns.value.map((x) => x.name));
    columns.value.push({ id: nextId++, name: uniqueName(nameOf(hash), taken), commits: [hash] });
    return;
  }
  columns.value.find((c) => c.id === target)?.commits.push(hash);
}

/** Changes with the branch names, so the Move to... selects are rebuilt: a select keeps the
 * width of its longest option even after that option is renamed to something shorter. */
const moveKey = computed(() => columns.value.map((c) => `${c.id}:${c.name}`).join("|"));

function onMove(hash: string, e: Event) {
  const v = (e.target as HTMLSelectElement).value;
  moveTo(hash, v === "out" || v === "new" ? v : Number(v));
}

function addColumn() {
  const taken = new Set(columns.value.map((x) => x.name));
  columns.value.push({ id: nextId++, name: uniqueName("new-branch", taken), commits: [] });
}

const suggesting = ref(false);

/** Fill the board from the commits' dependencies; nothing is created until Create. */
async function suggestBranches() {
  if (!source.value) return;
  suggesting.value = true;
  error.value = null;
  try {
    const groups = await api.suggestBranches(props.repo, source.value.commits.map((c) => c.hash));
    const taken = new Set<string>();
    columns.value = groups.map((g) => ({ id: nextId++, name: uniqueName(g.name, taken), commits: g.commits }));
  } catch (e) {
    error.value = errorText(e);
  } finally {
    suggesting.value = false;
  }
}

function removeColumn(id: number) {
  columns.value = columns.value.filter((c) => c.id !== id);
}

function onDrop(e: Event, target: number | "out") {
  moveTo((e as CustomEvent<DropDetail>).detail.payload.id, target);
}

function dragCard(e: PointerEvent, c: { hash: string; subject: string }) {
  if (!busy.value) startDrag(e, { tags: ["resplit-card"], id: c.hash, label: `${c.hash.slice(0, 7)} ${c.subject}` });
}

const filled = computed(() => columns.value.filter((c) => c.commits.length > 0));

// Re-check the board shortly after every change.
let timer: ReturnType<typeof setTimeout> | undefined;
let token = 0;
watch(
  () => [baseRef.value, JSON.stringify(columns.value.map((c) => [c.name, c.commits]))],
  () => {
    clearTimeout(timer);
    if (!source.value || !baseRef.value) return;
    checking.value = true;
    timer = setTimeout(async () => {
      const mine = ++token;
      const cols = filled.value;
      try {
        const res = await api.resplitPreview(
          props.repo,
          props.branch,
          baseRef.value!,
          cols.map((c) => ({ name: c.name, commits: c.commits })),
        );
        if (mine !== token) return;
        previews.value = new Map(cols.map((c, i) => [c.id, res[i]]));
        error.value = null;
      } catch (e) {
        if (mine === token) error.value = errorText(e);
      } finally {
        if (mine === token) checking.value = false;
      }
    }, 250);
  },
);

const problems = computed(() => filled.value.some((c) => previews.value.get(c.id)?.problem || previews.value.get(c.id)?.conflict));

const canDelete = computed(
  () => !!source.value && !source.value.checkedOut && unassigned.value.length === 0 && !moveOffSource.value && !asChildren.value,
);
const canChildren = computed(() => !!source.value && unassigned.value.length === 0);
watch(canChildren, (ok) => {
  if (!ok) asChildren.value = false;
});
watch(asChildren, (on) => {
  if (on) {
    moveOffSource.value = false;
    mergeAfter.value = false;
  }
});
const childrenTitle = computed(() =>
  unassigned.value.length
    ? `Some commits are left out; rebuilding ${props.branch} from its children would drop them.`
    : `Each column becomes a branch under ${props.branch}, and ${props.branch} is rebuilt from where it left ${
        baseRef.value ?? "the base"
      } as one merge commit per child, in board order. Its files stay exactly the same, so nothing in the work tree changes. Refused for commits that are already pushed. Undo puts it back.`,
);
watch(canDelete, (ok) => {
  if (!ok) deleteSource.value = false;
});

const offerMoveOff = computed(() => !!props.protectedBranch || !!props.moveOff);
const canMoveOff = computed(() => !!source.value && unassigned.value.length === 0 && !deleteSource.value && !asChildren.value);
const moveOffTitle = computed(() => {
  if (unassigned.value.length) return `Some commits are left out; moving them off ${props.branch} would drop them.`;
  const back = source.value ? ` (${source.value.base.slice(0, 8)}, ${source.value.baseSubject})` : "";
  return `${props.branch} goes back to where it left ${baseRef.value ?? "the base"}${back}; the commits live on the new branches.${
    source.value?.checkedOut ? " Its files change with it; uncommitted changes in other files stay." : ""
  } Refused for commits that are already pushed. Undo puts them back.`;
});
// Merging the branches back into the branch they are moved off would undo the move.
const canMerge = computed(
  () => !!mergeTarget.value && !asChildren.value && !(moveOffSource.value && mergeTarget.value === props.branch),
);
watch(canMerge, (ok) => {
  if (!ok) mergeAfter.value = false;
});

const deleteTitle = computed(() => {
  if (source.value?.checkedOut) return `${props.branch} is checked out; switch to another branch to delete it.`;
  if (unassigned.value.length) return "Some commits are left out; deleting the branch would drop them.";
  return `Delete ${props.branch} once the new branches exist (git update-ref -d). Undo brings it back.`;
});

function changeBase(e: Event) {
  void load((e.target as HTMLSelectElement).value);
}

async function create() {
  if (!source.value || !baseRef.value) return;
  busy.value = true;
  error.value = null;
  try {
    const msg = await api.resplitCreate(
      props.repo,
      props.branch,
      baseRef.value,
      source.value.base,
      filled.value.map((c) => ({ name: c.name.trim(), commits: c.commits })),
      deleteSource.value && !asChildren.value,
      mergeAfter.value && canMerge.value ? mergeTarget.value : null,
      moveOffSource.value && canMoveOff.value,
      asChildren.value && canChildren.value,
    );
    await created(msg);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && close()">
    <div class="dialog" role="dialog" aria-label="Resplit branch">
      <header>
        <h2>Resplit {{ branch }} into new branches</h2>
        <p class="muted">
          New branches start from
          <select :value="baseRef ?? ''" :disabled="busy || loading" @change="changeBase">
            <option v-for="b in baseOptions" :key="b" :value="b">{{ baseLabel(b) }}</option>
          </select>
          <template v-if="source">
            (<span class="mono">{{ source.base.slice(0, 8) }}</span> {{ source.baseSubject }}). Drag commits between
            columns; each column becomes a branch.
            {{
              moveOffSource && canMoveOff && source?.checkedOut
                ? `Moving the commits off ${branch} changes your files with it.`
                : "Your files are not touched."
            }}
          </template>
        </p>
      </header>

      <div v-if="loading" class="body muted">Loading commits...</div>
      <div v-else-if="source" class="board">
        <section
          class="column out"
          data-accept="resplit-card"
          data-hint-resplit-card="Leave out"
          @gm-drop="onDrop($event, 'out')"
        >
          <h3>Left out</h3>
          <p v-if="!unassigned.length" class="muted hint">Drop commits here to leave them off every new branch.</p>
          <article
            v-for="c in unassigned"
            :key="c.hash"
            class="card"
            @pointerdown="dragCard($event, c)"
          >
            <div class="card-line">
              <span class="mono muted">{{ c.hash.slice(0, 7) }}</span>
              <span class="subject" :title="c.message">{{ c.subject }}</span>
            </div>
            <select :key="moveKey" class="move" :value="''" @change="onMove(c.hash, $event)">
              <option value="" disabled>Move to...</option>
              <option v-for="col in columns" :key="col.id" :value="col.id">{{ col.name || "(unnamed)" }}</option>
              <option value="new">New branch</option>
            </select>
          </article>
        </section>

        <section
          v-for="col in columns"
          :key="col.id"
          class="column"
          :class="{ bad: previews.get(col.id)?.problem || previews.get(col.id)?.conflict }"
          data-accept="resplit-card"
          :data-hint-resplit-card="`Move to ${col.name.trim() || 'this branch'}`"
          @gm-drop="onDrop($event, col.id)"
        >
          <div class="col-head">
            <input v-model="col.name" class="name mono" spellcheck="false" :disabled="busy" aria-label="Branch name" />
            <button v-if="!col.commits.length" class="mini" title="Remove this column" @click="removeColumn(col.id)">
              Remove
            </button>
          </div>
          <p v-if="!col.commits.length" class="muted hint">Empty; it is skipped.</p>
          <article
            v-for="c in commitsOf(col)"
            :key="c.hash"
            class="card"
            :class="{ conflict: previews.get(col.id)?.conflict?.hash === c.hash }"
            @pointerdown="dragCard($event, c)"
          >
            <div class="card-line">
              <span class="mono muted">{{ c.hash.slice(0, 7) }}</span>
              <span class="subject" :title="c.message">{{ c.subject }}</span>
            </div>
            <select :key="moveKey" class="move" :value="''" @change="onMove(c.hash, $event)">
              <option value="" disabled>Move to...</option>
              <option v-for="other in columns.filter((x) => x.id !== col.id)" :key="other.id" :value="other.id">
                {{ other.name || "(unnamed)" }}
              </option>
              <option value="new">New branch</option>
              <option value="out">Leave out</option>
            </select>
          </article>
          <p v-if="previews.get(col.id)?.problem" class="status bad-text">{{ previews.get(col.id)?.problem }}</p>
          <p v-else-if="previews.get(col.id)?.conflict" class="status bad-text">
            "{{ previews.get(col.id)?.conflict?.subject }}" does not apply without the commits it builds on
            ({{ previews.get(col.id)?.conflict?.files.join(", ") }}). Put it on the same branch as those, after them.
          </p>
          <p v-else-if="col.commits.length && previews.get(col.id) && !checking" class="status muted">Applies cleanly.</p>
        </section>

        <div class="side">
          <button class="add" :disabled="busy" @click="addColumn">Add branch</button>
          <button
            class="add"
            :disabled="busy || suggesting"
            title="Group the commits into branches: a commit that uses or edits what another one added goes on its branch, after it; commits with separate files and names get their own branch. Only fills the board."
            @click="suggestBranches"
          >
            {{ suggesting ? "Suggesting..." : "Suggest branches" }}
          </button>
          <button class="add" :disabled="busy" title="Start over with one branch per commit" @click="onePerCommit">
            One branch per commit
          </button>
        </div>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <label class="delete" :title="childrenTitle">
          <input v-model="asChildren" type="checkbox" :disabled="!canChildren || busy" />
          Make them child branches of {{ branch }}
        </label>
        <label v-if="offerMoveOff" class="delete" :title="moveOffTitle">
          <input v-model="moveOffSource" type="checkbox" :disabled="!canMoveOff || busy" />
          Move the commits off {{ branch }}
        </label>
        <label v-else class="delete" :title="deleteTitle">
          <input v-model="deleteSource" type="checkbox" :disabled="!canDelete || busy" />
          Delete {{ branch }} afterwards
        </label>
        <label class="delete" :title="mergeTitle">
          <input v-model="mergeAfter" type="checkbox" :disabled="!canMerge || busy" />
          Merge each new branch into {{ mergeTarget ?? "main" }} with a merge commit
        </label>
        <span class="spacer muted small">{{ checking ? "Checking..." : "Undo is available afterwards." }}</span>
        <button :disabled="busy" @click="close">Cancel</button>
        <button
          class="primary"
          :disabled="busy || loading || checking || !filled.length || problems"
          :title="`git update-ref: create ${filled.map((c) => c.name).join(', ')}`"
          @click="create"
        >
          {{
            busy
              ? "Creating..."
              : asChildren && canChildren
                ? `Create ${filled.length} ${filled.length === 1 ? "branch" : "branches"} under ${branch}`
                : `Create ${filled.length} ${filled.length === 1 ? "branch" : "branches"}${
                  moveOffSource && canMoveOff ? ` and move them off ${branch}` : mergeAfter && canMerge ? ` and merge into ${mergeTarget}` : ""
                }`
          }}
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
  width: min(68.75rem, 96vw);
  height: min(40rem, 90vh);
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

select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.0625rem 0.25rem;
}

.body {
  padding: 0.75rem 1.25rem;
}

.board {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 0.625rem;
  align-items: stretch;
  overflow-x: auto;
  padding: 0.5rem 1.25rem 0.75rem;
}

.column {
  flex: 0 0 15rem;
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 0.5rem;
  overflow-y: auto;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-subtle);
}

.column.out {
  border-style: dashed;
}

.column.bad {
  border-color: var(--danger);
}

h3 {
  margin: 0.125rem 0.125rem 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--text-muted);
}

.col-head {
  display: flex;
  gap: 0.25rem;
}

.name {
  flex: 1;
  min-width: 0;
  font-size: 0.75rem;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.1875rem 0.375rem;
  user-select: text;
}

.mini {
  padding: 0 0.375rem;
  font-size: 0.6875rem;
}

.hint {
  margin: 0.125rem;
  font-size: 0.75rem;
}

.card {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  padding: 0.375rem 0.5rem;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  cursor: grab;
}

.card.conflict {
  border-color: var(--danger);
  background: var(--diff-del);
}

.card-line {
  display: flex;
  gap: 0.375rem;
  min-width: 0;
}

.subject {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.move {
  align-self: flex-start;
  max-width: 100%;
  font-size: 0.6875rem;
}

.status {
  margin: 0.125rem;
  font-size: 0.75rem;
}

.bad-text {
  color: var(--danger);
}

.side {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  align-items: stretch;
}

.error {
  color: var(--danger);
  margin: 0;
  padding: 0 1.25rem 0.5rem;
  white-space: pre-wrap;
  user-select: text;
}

footer {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}

.delete {
  display: flex;
  align-items: center;
  gap: 0.375rem;
}

.spacer {
  flex: 1;
}

.small {
  font-size: 0.75rem;
}
</style>
