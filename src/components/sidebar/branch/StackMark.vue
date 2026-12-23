<script setup lang="ts">
// Element: how a branch would come out of a rebase onto the branch its stack starts from: applies
// cleanly, conflicts, waits for a branch below it, or has landed. Nothing when it is up to date. A
// click opens the sync of its stack.
import { CircleArrowUpIcon, PauseIcon, TriangleAlertIcon } from "@lucide/vue";
import { computed } from "vue";
import type { Branch } from "@/gateway/branches";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useStacksVM } from "@/viewmodels/stacks";
import Button from "@/components/ui/Button.vue";

const props = defineProps<{ branch: Branch }>();
const stacks = useStacksVM();

const LOOKS = {
  clean: { icon: CircleArrowUpIcon, tone: "text-muted" },
  landed: { icon: CircleArrowUpIcon, tone: "text-ok" },
  conflicts: { icon: TriangleAlertIcon, tone: "text-danger" },
  waits: { icon: PauseIcon, tone: "text-muted" },
};
/** Files named in the tooltip. */
const NAMED = 5;

const fit = computed(() => {
  const f = stacks.fitOf(props.branch.branch);
  if (!f || f.state === "current" || f.state === "untried" || props.branch.merged) return null;
  return { ...f, state: f.state, look: LOOKS[f.state] };
});
const title = computed(() => {
  const f = fit.value;
  if (!f) return "";
  const said = t(`sidebar.stack.${f.state}`, { base: f.base, below: f.below ?? "", subject: f.subject }, f.files.length);
  return [said, ...f.files.slice(0, NAMED)].join("\n");
});
</script>

<template>
  <Button
    v-if="fit"
    variant="quiet"
    class="stack-mark shrink-0 inline-flex p-0"
    :class="[fit.state, fit.look.tone]"
    :title="title"
    :aria-label="title"
    @click.stop="useDialogsStore().open('syncStack', { branch: branch.branch })"
    @pointerdown.stop
  >
    <component :is="fit.look.icon" :size="12" aria-hidden="true" />
  </Button>
</template>
