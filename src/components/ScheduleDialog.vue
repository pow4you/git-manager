<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import type { DripSource, QueueState } from "../api";
import { api, errorText } from "../api";
import { useEscapeLayer } from "../layers";
import { formatWhen, fromLocalInput, nextHour, nowSecs, toLocalInput } from "../when";

// push: the whole branch at one time. drip: its unpushed commits one at a time.
// commit: what is staged now, committed later with `message`.
const props = defineProps<{
  repo: string;
  mode: "push" | "drip" | "commit";
  branch: string;
  message?: string;
}>();
const emit = defineEmits<{ close: []; queued: [state: QueueState, text: string] }>();

const busy = ref(false);
const error = ref<string | null>(null);
useEscapeLayer(() => !busy.value && emit("close"));

const start = ref(toLocalInput(nextHour()));
const startSecs = computed(() => fromLocalInput(start.value));

// Drip-feed spacing.
const source = ref<DripSource | null>(null);
const loading = ref(props.mode === "drip");
const spacing = ref<"interval" | "daily">("interval");
const every = ref(2);
const unit = ref<"minutes" | "hours">("hours");
const dailyAt = ref("10:00");
const skipWeekends = ref(true);

onMounted(async () => {
  if (props.mode !== "drip") return;
  try {
    source.value = await api.dripSource(props.repo, props.branch);
    if (!source.value.commits.length) error.value = `${source.value.remote} already has every commit of ${props.branch}.`;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
});

const isWeekend = (d: Date) => d.getDay() === 0 || d.getDay() === 6;

/** One push time per commit, in order. */
const dues = computed<number[]>(() => {
  const n = source.value?.commits.length ?? 0;
  const s = startSecs.value;
  if (!n || s === null) return [];
  if (spacing.value === "interval") {
    const step = Math.max(1, every.value || 1) * (unit.value === "hours" ? 3600 : 60);
    return Array.from({ length: n }, (_, i) => s + i * step);
  }
  const [h, m] = dailyAt.value.split(":").map(Number);
  const d = new Date(s * 1000);
  d.setHours(h || 0, m || 0, 0, 0);
  if (d.getTime() / 1000 < s) d.setDate(d.getDate() + 1);
  const out: number[] = [];
  while (out.length < n) {
    if (!(skipWeekends.value && isWeekend(d))) out.push(Math.floor(d.getTime() / 1000));
    d.setDate(d.getDate() + 1);
  }
  return out;
});

const tooEarly = computed(() => startSecs.value !== null && startSecs.value < nowSecs() - 60);

const title = computed(
  () =>
    ({
      push: `Push ${props.branch} later`,
      drip: `Drip-feed ${props.branch}`,
      commit: `Commit on ${props.branch} later`,
    })[props.mode],
);

const canQueue = computed(
  () =>
    !busy.value &&
    startSecs.value !== null &&
    !tooEarly.value &&
    (props.mode !== "drip" || dues.value.length > 0) &&
    (props.mode !== "commit" || !!props.message?.trim()),
);

async function queue() {
  if (!canQueue.value || startSecs.value === null) return;
  busy.value = true;
  error.value = null;
  try {
    let state: QueueState;
    let text: string;
    if (props.mode === "push") {
      state = await api.queuePush(props.repo, props.branch, startSecs.value);
      text = `Queued: push ${props.branch} at ${formatWhen(startSecs.value)}.`;
    } else if (props.mode === "drip") {
      state = await api.queueDrip(props.repo, props.branch, dues.value);
      text = `Queued ${dues.value.length} pushes of ${props.branch}, the first at ${formatWhen(dues.value[0])}.`;
    } else {
      state = await api.queueCommit(props.repo, props.message ?? "", startSecs.value);
      text = `Queued: commit on ${props.branch} at ${formatWhen(startSecs.value)}.`;
    }
    emit("queued", state, text);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <form class="dialog" :class="mode" role="dialog" :aria-label="title" @submit.prevent="queue">
      <h2>{{ title }}</h2>

      <p v-if="mode === 'push'" class="muted">
        Pushes {{ branch }} to its remote at the chosen time. It only runs if {{ branch }} still points at the same commit
        then; nothing is forced.
      </p>
      <p v-else-if="mode === 'drip'" class="muted">
        Pushes the commits the remote does not have one at a time, oldest first
        (<span class="mono">git push &lt;remote&gt; &lt;commit&gt;:{{ branch }}</span>). Commits keep their dates. A step
        only runs if {{ branch }} is unchanged; if one fails, the later ones wait.
      </p>
      <template v-else>
        <p class="muted">
          What is staged now is committed on {{ branch }} at the chosen time, even if you keep working; changes staged
          later are not part of it. It only runs if {{ branch }} has not moved by then. Git hooks do not run.
        </p>
        <blockquote class="message">{{ message }}</blockquote>
      </template>

      <label class="row">
        <span>{{ mode === "drip" ? "Start" : "At" }}</span>
        <input v-model="start" type="datetime-local" :disabled="busy" required />
      </label>
      <p v-if="tooEarly" class="error">Pick a time from now on.</p>

      <template v-if="mode === 'drip'">
        <div class="row">
          <label class="choice"><input v-model="spacing" type="radio" value="interval" /> Every</label>
          <input v-model.number="every" type="number" min="1" class="num" :disabled="spacing !== 'interval'" />
          <select v-model="unit" :disabled="spacing !== 'interval'">
            <option value="minutes">minutes</option>
            <option value="hours">hours</option>
          </select>
        </div>
        <div class="row">
          <label class="choice"><input v-model="spacing" type="radio" value="daily" /> Once a day at</label>
          <input v-model="dailyAt" type="time" :disabled="spacing !== 'daily'" />
          <label class="choice"><input v-model="skipWeekends" type="checkbox" :disabled="spacing !== 'daily'" /> Skip weekends</label>
        </div>

        <p v-if="loading" class="muted">Reading the commits...</p>
        <div v-else-if="source?.commits.length" class="plan">
          <table>
            <thead>
              <tr><th>#</th><th>Commit</th><th>Push at</th></tr>
            </thead>
            <tbody>
              <tr v-for="(c, i) in source.commits" :key="c.hash">
                <td class="muted">{{ i + 1 }}</td>
                <td class="subject"><span class="mono muted">{{ c.hash.slice(0, 7) }}</span> {{ c.subject }}</td>
                <td class="when">{{ dues[i] ? formatWhen(dues[i]) : "" }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <button type="button" :disabled="busy" @click="emit('close')">Cancel</button>
        <button class="primary" type="submit" :disabled="!canQueue">
          {{
            busy
              ? "Queuing..."
              : mode === "drip"
                ? `Queue ${dues.length} ${dues.length === 1 ? "push" : "pushes"}`
                : "Queue"
          }}
        </button>
      </footer>
    </form>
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
  gap: 0.625rem;
  width: min(30rem, 94vw);
  max-height: 90vh;
  padding: 1.125rem 1.25rem 0.875rem;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: 0.625rem;
  box-shadow: var(--shadow-dialog);
}

.dialog.drip {
  width: min(40rem, 94vw);
}

h2 {
  margin: 0;
  font-size: 1rem;
}

p {
  margin: 0;
}

.message {
  margin: 0;
  padding: 0.375rem 0.625rem;
  white-space: pre-wrap;
  border-left: 0.1875rem solid var(--border);
  background: var(--bg-subtle);
  max-height: 7.5rem;
  overflow: auto;
}

.row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.row > span {
  min-width: 2.5rem;
}

.choice {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

input,
select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.1875rem 0.375rem;
}

.num {
  width: 4rem;
}

.plan {
  min-height: 0;
  overflow: auto;
  max-height: 17.5rem;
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

.subject {
  max-width: 20rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  white-space: nowrap;
}

.error {
  color: var(--danger);
  white-space: pre-wrap;
}

footer {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
  margin-top: 0.25rem;
}
</style>
