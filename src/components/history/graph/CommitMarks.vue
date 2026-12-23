<script setup lang="ts">
// Element: with "Only this branch", what is known of a commit: an arrow when no remote has it yet,
// and "landed" or "rewritten" when its change is in another commit by now. Always: that its change
// went two ways, and for the commits of a checked stack, whether the command passed, failed, or was
// not run on it.
import { ArrowUpIcon, CheckIcon, CircleDashedIcon, XIcon } from "@lucide/vue";
import { computed } from "vue";
import { relativeTime, shortSha } from "@/format";
import { t } from "@/i18n";
import { useHistoryVM } from "@/viewmodels/history";
import { useStacksVM } from "@/viewmodels/stacks";

const props = defineProps<{ hash: string }>();
const scope = useHistoryVM().scope;
const stacks = useStacksVM();
const changes = useHistoryVM().changes;

const replaced = computed(() => scope.replaced(props.hash));
const title = computed(() => {
  const r = replaced.value;
  if (!r) return undefined;
  return r.by ? t(`history.marks.${r.how}By`, { branch: r.on, sha: shortSha(r.by) }) : t(`history.marks.${r.how}On`, { branch: r.on });
});

const checked = computed(() => {
  const c = stacks.checkOf(props.hash);
  if (c) {
    const passed = c.state === "passed";
    const title = t(`history.marks.${passed ? "passed" : "failed"}`, { command: c.command, when: relativeTime(c.at) });
    return { state: c.state, icon: passed ? CheckIcon : XIcon, tone: passed ? "text-ok" : "text-danger", title };
  }
  return stacks.isUntested(props.hash) ? { state: "untested", icon: CircleDashedIcon, tone: "text-muted", title: t("history.marks.untested") } : null;
});
</script>

<template>
  <span v-if="scope.isUnpushed(hash)" class="unpushed inline-flex flex-none text-accent" role="img" :title="t('history.marks.unpushed')" :aria-label="t('history.marks.unpushed')">
    <ArrowUpIcon :size="12" aria-hidden="true" />
  </span>
  <span v-if="checked" class="commit-check inline-flex flex-none" :class="[checked.state, checked.tone]" role="img" :title="checked.title" :aria-label="checked.title">
    <component :is="checked.icon" :size="12" aria-hidden="true" />
  </span>
  <span
    v-if="replaced"
    class="flex-none px-5 rounded-full text-10 leading-pill whitespace-nowrap"
    :class="[replaced.how, replaced.how === 'landed' ? 'bg-diff-add text-fg' : 'bg-bg-hover text-muted']"
    :title="title"
  >
    {{ t(`history.marks.${replaced.how}`) }}
  </span>
  <span v-if="changes.isDiverged(hash)" class="flex-none px-5 rounded-full text-10 leading-pill whitespace-nowrap bg-diff-del text-fg" :title="t('history.marks.divergedTitle')">
    {{ t("history.marks.diverged") }}
  </span>
</template>
