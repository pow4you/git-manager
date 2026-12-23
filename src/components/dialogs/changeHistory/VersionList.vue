<script setup lang="ts">
// Box: the versions of a change, newest first: what made each, when, what it changed, and the
// branches that have it.
import { formatDate, relativeTime } from "@/format";
import type { ChangeVersion } from "@/api";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useChangeHistory } from "./changeHistory";

const d = useChangeHistory();
const MARK = "flex-none max-w-[8rem] truncate text-10 px-5 rounded-8";

/** What is different from the version before, in a word. */
function changed(v: ChangeVersion): string {
  if (v.gone) return t("dialogs.changeHistory.gone");
  if (!v.from) return t("dialogs.changeHistory.first");
  if (v.patchChanged) return t(v.messageChanged ? "dialogs.changeHistory.both" : "dialogs.changeHistory.files");
  return t(v.messageChanged ? "dialogs.changeHistory.message" : "dialogs.changeHistory.moved");
}
const short = (ref: string) => ref.replace(/^refs\/(heads|remotes)\//, "");
</script>

<template>
  <div class="overflow-auto border border-border rounded-8" role="listbox" :aria-label="t('dialogs.changeHistory.versions')">
    <Button
      v-for="v in d.versions"
      :key="v.hash"
      variant="quiet"
      type="button"
      role="option"
      class="flex-col items-stretch gap-2 w-full py-5 px-8 border-0 rounded-none font-normal text-left focus-visible:-outline-offset-2 [&+&]:border-t border-border"
      :class="d.chosen === v.hash && 'bg-bg-selected hover:enabled:bg-bg-selected'"
      :aria-selected="d.chosen === v.hash"
      @click="d.chosen = v.hash"
    >
      <span class="flex items-center gap-8">
        <span class="font-semibold" :class="v.gone && 'text-muted'">{{ t("dialogs.changeHistory.version", { number: v.number }) }}</span>
        <span class="flex-1 min-w-0 truncate text-12 text-muted">{{ changed(v) }}</span>
        <span v-if="v.at" class="flex-none text-12 text-muted" :title="formatDate(v.at)">{{ relativeTime(v.at) }}</span>
      </span>
      <span v-if="v.how" class="truncate text-12 text-muted" :title="v.how">{{ v.how }}</span>
      <span v-if="v.on.length" class="flex flex-wrap gap-3">
        <span v-for="b in v.on.slice(0, 3)" :key="b" :class="[MARK, v.diverged ? 'bg-diff-del text-fg' : 'bg-bg-subtle text-muted']" :title="short(b)">{{ short(b) }}</span>
        <span v-if="v.on.length > 3" :class="MARK" class="text-muted">+{{ v.on.length - 3 }}</span>
      </span>
    </Button>
  </div>
</template>
