<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import type { RedateSource } from "../api";
import { api, errorText } from "../api";
import { useEscapeLayer } from "../layers";
import { formatWhen, fromLocalInput, nowSecs, offsetAt, toDateInput } from "../when";

const props = defineProps<{ repo: string; branch: string }>();
const emit = defineEmits<{ close: []; done: [message: string] }>();

const source = ref<RedateSource | null>(null);
const loading = ref(true);
const busy = ref(false);
const error = ref<string | null>(null);
useEscapeLayer(() => !busy.value && emit("close"));

/** Index of the oldest commit that gets a new date; every later one does too. */
const startIndex = ref(0);
const fromDate = ref(toDateInput(nowSecs()));
const toDate = ref(toDateInput(nowSecs()));
// Indexed like Date.getDay(): Sunday first.
const weekdays = ref([false, true, true, true, true, true, false]);
const hourFrom = ref(9);
const hourTo = ref(18);
const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const dayOrder = [1, 2, 3, 4, 5, 6, 0];

onMounted(async () => {
  try {
    const s = await api.redateLoad(props.repo, props.branch);
    source.value = s;
    const first = s.baseTime ?? s.commits[0]?.authorTime;
    if (first) fromDate.value = toDateInput(first);
    if (!s.commits.length) error.value = `Every commit of ${props.branch} is on a remote already; pushed commits keep their dates.`;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
});

const range = computed(() => source.value?.commits.slice(startIndex.value) ?? []);
const hasMerge = computed(() => range.value.some((c) => c.merge));

/** The earliest allowed new date: after the commit the range builds on. */
const minTime = computed(() => {
  const s = source.value;
  if (!s) return 0;
  const prev = startIndex.value === 0 ? s.baseTime : s.commits[startIndex.value - 1].commitTime;
  return (prev ?? 0) + 60;
});

/** Allowed stretches of time: chosen weekdays and hours between the two dates, not before
 * the base commit and not in the future. */
const segments = computed<[number, number][]>(() => {
  const from = fromLocalInput(fromDate.value);
  const to = fromLocalInput(toDate.value);
  if (from === null || to === null || hourTo.value <= hourFrom.value) return [];
  const out: [number, number][] = [];
  const d = new Date(from * 1000);
  const last = new Date(to * 1000);
  for (let guard = 0; d <= last && guard < 4000; guard++) {
    if (weekdays.value[d.getDay()]) {
      const a = new Date(d);
      a.setHours(hourFrom.value, 0, 0, 0);
      const b = new Date(d);
      b.setHours(hourTo.value, 0, 0, 0);
      const lo = Math.max(a.getTime() / 1000, minTime.value);
      const hi = Math.min(b.getTime() / 1000, nowSecs());
      if (hi > lo) out.push([lo, hi]);
    }
    d.setDate(d.getDate() + 1);
  }
  return out;
});

/** A stable value in [-1, 1] per commit, so the spacing looks uneven but does not change on
 * every redraw. */
function jitter(hash: string) {
  return (parseInt(hash.slice(0, 8), 16) / 0xffffffff) * 2 - 1;
}

const plan = computed<number[] | string>(() => {
  const n = range.value.length;
  if (!n) return [];
  const total = segments.value.reduce((s, [a, b]) => s + (b - a), 0);
  if (total < n * 60) return "The window leaves too little time: widen the dates, days or hours.";
  const spacing = total / n;
  const out: number[] = [];
  range.value.forEach((c, i) => {
    let pos = spacing * (i + 0.5 + 0.35 * jitter(c.hash));
    let t = 0;
    for (const [a, b] of segments.value) {
      if (pos <= b - a) {
        t = Math.round(a + pos);
        break;
      }
      pos -= b - a;
    }
    if (!t) t = Math.round(segments.value[segments.value.length - 1][1]);
    if (out.length && t <= out[out.length - 1]) t = out[out.length - 1] + 1;
    out.push(t);
  });
  return out;
});

const planError = computed(() => (typeof plan.value === "string" ? plan.value : null));
const times = computed(() => (typeof plan.value === "string" ? [] : plan.value));

const canApply = computed(() => !busy.value && !loading.value && range.value.length > 0 && !hasMerge.value && times.value.length === range.value.length);

async function apply() {
  if (!canApply.value) return;
  busy.value = true;
  error.value = null;
  try {
    const msg = await api.redateApply(
      props.repo,
      props.branch,
      range.value.map((c, i) => ({ hash: c.hash, time: times.value[i], offset: offsetAt(times.value[i]) })),
    );
    emit("done", msg);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div class="dialog" role="dialog" aria-label="Spread commit dates">
      <header>
        <h2>Spread the dates of {{ branch }}</h2>
        <p class="muted">
          Gives the commits no remote has new author and commit dates inside the window, in their order. Files, authors
          and messages stay the same; the commits get new hashes{{ source?.checkedOut ? " (your files are not touched)" : "" }}.
          Undo is available afterwards.
        </p>
      </header>

      <div class="window">
        <label>From <input v-model="fromDate" type="date" :disabled="busy" /></label>
        <label>to <input v-model="toDate" type="date" :disabled="busy" /></label>
        <span class="days">
          <label v-for="d in dayOrder" :key="d" class="day"><input v-model="weekdays[d]" type="checkbox" :disabled="busy" />{{ DAYS[d] }}</label>
        </span>
        <label>between <input v-model.number="hourFrom" type="number" min="0" max="23" class="num" :disabled="busy" />:00</label>
        <label>and <input v-model.number="hourTo" type="number" min="1" max="24" class="num" :disabled="busy" />:00</label>
      </div>

      <div v-if="loading" class="body muted">Reading the commits...</div>
      <div v-else-if="source?.commits.length" class="table">
        <table>
          <thead>
            <tr>
              <th title="The oldest commit to redate; later ones are included">From</th>
              <th>Commit</th>
              <th>Date now</th>
              <th>New date</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(c, i) in source.commits" :key="c.hash" :class="{ kept: i < startIndex }">
              <td><input v-model="startIndex" type="radio" :value="i" :disabled="busy" :aria-label="`Start at ${c.subject}`" /></td>
              <td class="subject"><span class="mono muted">{{ c.hash.slice(0, 7) }}</span> {{ c.subject }}<span v-if="c.merge" class="bad"> (merge)</span></td>
              <td class="when muted">{{ formatWhen(c.authorTime) }}</td>
              <td class="when">{{ i < startIndex ? "unchanged" : times[i - startIndex] ? formatWhen(times[i - startIndex], true) : "" }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <p v-if="hasMerge" class="error">The range contains a merge commit; start after it.</p>
      <p v-else-if="planError" class="error">{{ planError }}</p>
      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <span class="spacer muted small">Commits that are already pushed are not listed and keep their dates.</span>
        <button :disabled="busy" @click="emit('close')">Cancel</button>
        <button class="primary" :disabled="!canApply" @click="apply">
          {{ busy ? "Rewriting..." : `Apply to ${range.length} ${range.length === 1 ? "commit" : "commits"}` }}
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
  width: min(51.25rem, 96vw);
  max-height: 90vh;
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

.window {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem 0.875rem;
  padding: 0.375rem 1.25rem 0.625rem;
}

.window label {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
}

.days {
  display: inline-flex;
  gap: 0.375rem;
}

.day {
  font-size: 0.75rem;
}

input {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.125rem 0.3125rem;
}

.num {
  width: 3.25rem;
}

.body {
  padding: 0.75rem 1.25rem;
}

.table {
  flex: 1;
  min-height: 0;
  overflow: auto;
  margin: 0 1.25rem;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.75rem;
}

th {
  position: sticky;
  top: 0;
  text-align: left;
  font-weight: 600;
  background: var(--bg-subtle);
}

th,
td {
  padding: 0.25rem 0.5rem;
  border-bottom: 0.0625rem solid var(--border);
}

tr.kept td {
  color: var(--text-muted);
}

.subject {
  max-width: 21.25rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  white-space: nowrap;
}

.bad,
.error {
  color: var(--danger);
}

.error {
  margin: 0.5rem 1.25rem 0;
}

footer {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem 1.25rem;
  margin-top: 0.625rem;
  border-top: 0.0625rem solid var(--border);
}

.spacer {
  flex: 1;
}

.small {
  font-size: 0.75rem;
}
</style>
