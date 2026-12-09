<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { ClockIcon, GitCommitHorizontalIcon, UploadIcon } from "lucide-vue-next";
import type { QueueItem, QueueState } from "../api";
import { api, errorText } from "../api";
import { formatWhen, relative } from "../when";

const props = defineProps<{ state: QueueState | null; repos: { path: string; name: string }[] }>();
const emit = defineEmits<{ changed: [state: QueueState]; ran: []; error: [message: string] }>();

const busy = ref<string | null>(null);
// Re-render the relative times every 30 seconds.
const tick = ref(0);
let timer: ReturnType<typeof setInterval> | undefined;
onMounted(() => (timer = setInterval(() => tick.value++, 30_000)));
onUnmounted(() => clearInterval(timer));

const items = computed(() => props.state?.items ?? []);
const waiting = computed(() => items.value.filter((i) => i.state === "pending" || i.state === "running"));
const failed = computed(() => items.value.filter((i) => i.state === "failed"));
const done = computed(() => items.value.filter((i) => i.state === "done"));

function repoName(path: string) {
  return props.repos.find((r) => r.path.replace(/\\/g, "/") === path)?.name ?? path.split("/").pop() ?? path;
}

/** A drip-feed step that waits for an earlier one. */
function heldBy(i: QueueItem): QueueItem | undefined {
  if (!i.group) return undefined;
  return items.value.find((o) => o.group === i.group && (o.step ?? 0) < (i.step ?? 0) && o.state !== "done");
}

function laterSteps(i: QueueItem) {
  return items.value.filter((o) => o.group && o.group === i.group && (o.step ?? 0) > (i.step ?? 0) && o.state !== "done").length;
}

async function run(id: string, f: () => Promise<QueueState | unknown>) {
  busy.value = id;
  try {
    const res = await f();
    if (res && typeof res === "object" && "items" in res) emit("changed", res as QueueState);
    else emit("ran");
  } catch (e) {
    emit("error", errorText(e));
  } finally {
    busy.value = null;
  }
}

const schedulerText = computed(() => {
  const s = props.state?.scheduler;
  if (!s) return "";
  if (!s.supported) return "Queued items run while the app is open.";
  if (s.error) return `Queued items run while the app is open. The scheduled task for when it is closed could not be set up: ${s.error}`;
  if (s.active)
    return 'Queued items run while the app is open. While it is closed, Windows Task Scheduler starts it in the background every 5 minutes (task "Git Manager queue") until the queue is empty.';
  return "Queued items run while the app is open, and through Windows Task Scheduler while it is closed.";
});
</script>

<template>
  <div class="queue">
    <header>
      <h2>Queue</h2>
      <p class="muted">{{ schedulerText }}</p>
    </header>

    <div class="scroll">
      <p v-if="!items.length" class="empty muted">
        Nothing queued. Use "Push later..." or "Drip-feed push..." in a branch's menu, or "Commit later..." under the commit
        box.
      </p>

      <section v-if="failed.length">
        <h3>Needs attention</h3>
        <article v-for="i in failed" :key="i.id" class="item failed">
          <component :is="i.action.type === 'Commit' ? GitCommitHorizontalIcon : UploadIcon" :size="16" class="kind" />
          <div class="main">
            <div class="label">{{ i.label }}</div>
            <div class="meta muted">{{ repoName(i.repo) }} · was due {{ formatWhen(i.due) }}</div>
            <div class="reason">{{ i.message }}</div>
            <div v-if="laterSteps(i)" class="meta muted">{{ laterSteps(i) }} later {{ laterSteps(i) === 1 ? "step waits" : "steps wait" }} for this one.</div>
          </div>
          <div class="actions">
            <button :disabled="busy === i.id" title="Try again now" @click="run(i.id, () => api.queueRunNow(i.id))">Retry</button>
            <button :disabled="busy === i.id" @click="run(i.id, () => api.queueCancel(i.id, false))">Cancel</button>
            <button v-if="laterSteps(i)" :disabled="busy === i.id" title="Cancel this step and the later ones" @click="run(i.id, () => api.queueCancel(i.id, true))">
              Cancel the rest
            </button>
          </div>
        </article>
      </section>

      <section v-if="waiting.length">
        <h3>Scheduled</h3>
        <article v-for="i in waiting" :key="i.id" class="item" :class="{ running: i.state === 'running' }">
          <component :is="i.action.type === 'Commit' ? GitCommitHorizontalIcon : UploadIcon" :size="16" class="kind" />
          <div class="main">
            <div class="label">{{ i.label }}</div>
            <div class="meta muted">
              {{ repoName(i.repo) }} ·
              <template v-if="i.state === 'running'">running now</template>
              <template v-else>
                <ClockIcon :size="12" class="inline" /> {{ formatWhen(i.due) }} ({{ (tick, relative(i.due)) }})
                <template v-if="heldBy(i) && heldBy(i)!.state === 'failed'"> · waits for step {{ heldBy(i)!.step }}</template>
              </template>
            </div>
          </div>
          <div class="actions">
            <button
              :disabled="busy === i.id || i.state === 'running' || !!heldBy(i)"
              :title="heldBy(i) ? `Step ${heldBy(i)!.step} runs first` : 'Run it now instead of at the scheduled time'"
              @click="run(i.id, () => api.queueRunNow(i.id))"
            >
              Run now
            </button>
            <button :disabled="busy === i.id || i.state === 'running'" @click="run(i.id, () => api.queueCancel(i.id, false))">Cancel</button>
            <button
              v-if="i.group && i.step === Math.min(...waiting.filter((o) => o.group === i.group).map((o) => o.step ?? 0)) && laterSteps(i)"
              :disabled="busy === i.id || i.state === 'running'"
              title="Cancel every remaining step of this drip-feed"
              @click="run(i.id, () => api.queueCancel(i.id, true))"
            >
              Cancel all {{ laterSteps(i) + 1 }}
            </button>
          </div>
        </article>
      </section>

      <section v-if="done.length">
        <h3 class="with-action">
          Finished
          <button class="mini" :disabled="!!busy" @click="run('clear', () => api.queueClearFinished())">Clear</button>
        </h3>
        <article v-for="i in done" :key="i.id" class="item done">
          <component :is="i.action.type === 'Commit' ? GitCommitHorizontalIcon : UploadIcon" :size="16" class="kind" />
          <div class="main">
            <div class="label">{{ i.label }}</div>
            <div class="meta muted">{{ repoName(i.repo) }} · {{ i.finished ? formatWhen(i.finished) : "" }} · {{ i.message }}</div>
          </div>
        </article>
      </section>
    </div>
  </div>
</template>

<style scoped>
.queue {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}

header {
  padding: 0.875rem 1.25rem 0.625rem;
  border-bottom: 0.0625rem solid var(--border);
}

h2 {
  margin: 0 0 0.25rem;
  font-size: 1rem;
}

header p {
  margin: 0;
  max-width: 80ch;
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 0.5rem 1.25rem 1.25rem;
}

.empty {
  padding: 1.5rem 0;
}

h3 {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin: 0.875rem 0 0.375rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--text-muted);
}

.mini {
  padding: 0 0.375rem;
  font-size: 0.6875rem;
  font-weight: 400;
}

.item {
  display: flex;
  gap: 0.625rem;
  align-items: flex-start;
  padding: 0.5rem 0.625rem;
  margin-bottom: 0.375rem;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg);
}

.item.failed {
  border-color: var(--danger);
}

.item.running {
  border-color: var(--accent);
}

.item.done {
  background: var(--bg-subtle);
}

.kind {
  flex: none;
  margin-top: 0.125rem;
  color: var(--text-muted);
}

.main {
  flex: 1;
  min-width: 0;
}

.label {
  overflow-wrap: anywhere;
}

.meta {
  font-size: 0.75rem;
}

.inline {
  vertical-align: -0.125rem;
}

.reason {
  margin-top: 0.125rem;
  font-size: 0.75rem;
  color: var(--danger);
  white-space: pre-wrap;
  user-select: text;
}

.actions {
  display: flex;
  gap: 0.375rem;
  flex: none;
}
</style>
