<script setup lang="ts">
// Box: one git command: when, how long, how it ended and the command; a click unfolds what it
// wrote. A failure is red; the command a failure link pointed to is marked and scrolled to.
import { computed, nextTick, ref, watch } from "vue";
import type { GitCall } from "@/api";
import { t } from "@/i18n";
import { callKey, samePath, useGitLogStore } from "@/stores/gitLog";
import { useReposStore } from "@/stores/repos";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";

const props = defineProps<{ call: GitCall }>();
const log = useGitLogStore();
const repos = useReposStore();
const el = ref<HTMLElement | null>(null);

const key = computed(() => callKey(props.call));
const open = computed(() => log.open.has(key.value));
const failed = computed(() => props.call.exitCode !== 0);
const pad = (n: number) => String(n).padStart(2, "0");
const time = computed(() => {
  const d = new Date(props.call.startedMs);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
});
const duration = computed(() => {
  const ms = props.call.durationMs;
  return ms < 1000 ? t("gitLog.ms", { n: ms }) : t("gitLog.s", { n: (ms / 1000).toFixed(1) });
});
const status = computed(() => {
  const code = props.call.exitCode;
  if (code === null) return t("gitLog.notStarted");
  return code === 0 ? t("gitLog.ok") : t("gitLog.exit", { code });
});
/** The folder's name when it is not the open repository. */
const elsewhere = computed(() => {
  const here = repos.current?.path;
  if (here && samePath(here, props.call.repo)) return null;
  const there = props.call.repo.replace(/\\/g, "/");
  return there.split("/").filter(Boolean).pop() ?? there;
});

// Scrolled to when a failure link points here, also while the log is already open.
watch(
  () => log.focused === key.value,
  async (focused) => {
    if (!focused) return;
    await nextTick();
    el.value?.scrollIntoView({ block: "center" });
  },
  { immediate: true },
);
</script>

<template>
  <li ref="el" :class="{ failed, focused: log.focused === key }">
    <button class="line" :aria-expanded="open" @click="log.toggle(call)">
      <FoldChevron :open="open" />
      <span class="time mono">{{ time }}</span>
      <span class="status">{{ status }}</span>
      <span class="duration muted">{{ duration }}</span>
      <span class="args mono" :title="`git ${call.args}`">git {{ call.args }}</span>
      <span v-if="elsewhere" class="repo muted">{{ t("gitLog.in", { repo: elsewhere }) }}</span>
    </button>
    <pre v-if="open" class="output mono">{{ call.output || t("gitLog.noOutput") }}</pre>
  </li>
</template>

<style scoped>
li {
  border-bottom: 0.0625rem solid var(--border);
}

li.focused {
  box-shadow: var(--selected-mark);
  background: var(--bg-selected);
}

.line {
  display: grid;
  grid-template-columns: var(--fold) 4.25rem 4.25rem 3.5rem minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--s8);
  width: 100%;
  height: var(--row-height);
  padding: 0 var(--s21);
  border: 0;
  border-radius: 0;
  background: transparent;
  text-align: left;
}

.line:hover:not(:disabled) {
  background: var(--bg-hover);
}

.status {
  color: var(--ok);
}

.failed .status,
.failed .args {
  color: var(--danger);
}

.duration {
  text-align: right;
}

.args {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.output {
  margin: 0;
  padding: var(--s5) var(--s21) var(--s8) calc(var(--s21) + var(--fold) + var(--s8));
  white-space: pre-wrap;
  word-break: break-word;
  font-size: var(--fs-sm);
  user-select: text;
}
</style>
