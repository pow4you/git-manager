<script setup lang="ts">
// Box: one git command: when, how long, how it ended and the command; a click unfolds what it
// wrote. A failure is red; the command a failure link pointed to is marked and scrolled to.
import { computed, nextTick, ref, watch } from "vue";
import type { GitCall } from "@/api";
import { t } from "@/i18n";
import { callKey, samePath } from "@/stores/gitLog";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import Button from "@/components/ui/Button.vue";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import { useAppVM } from "@/viewmodels/app";

const props = defineProps<{ call: GitCall }>();
const log = useAppVM().gitLog;
const repos = useRepositoriesVM();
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
  <li ref="el" class="border-b border-border" :class="log.focused === key && 'shadow-[var(--selected-mark)] bg-bg-selected'">
    <Button
      variant="quiet"
      class="grid grid-cols-[var(--fold)_4.25rem_4.25rem_3.5rem_minmax(0,1fr)_auto] items-center gap-8 w-full h-row py-0 px-21 border-0 rounded-none bg-transparent text-left hover:enabled:bg-bg-hover"
      :aria-expanded="open"
      @click="log.toggle(call)"
    >
      <FoldChevron :open="open" />
      <span class="font-mono text-12">{{ time }}</span>
      <span :class="failed ? 'text-danger' : 'text-ok'">{{ status }}</span>
      <span class="text-right text-muted">{{ duration }}</span>
      <span class="font-mono text-12 truncate" :class="failed && 'text-danger'" :title="`git ${call.args}`">git {{ call.args }}</span>
      <span v-if="elsewhere" class="text-muted">{{ t("gitLog.in", { repo: elsewhere }) }}</span>
    </Button>
    <pre
      v-if="open"
      class="m-0 pt-5 pr-21 pb-8 pl-[calc(var(--s21)+var(--fold)+var(--s8))] whitespace-pre-wrap [word-break:break-word] font-mono text-12 select-text"
      >{{ call.output || t("gitLog.noOutput") }}</pre
    >
  </li>
</template>
