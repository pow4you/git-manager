<script setup lang="ts">
// Box: what the repository was like at the chosen moment: its branches that are different now, its
// uncommitted files, and the graph; with the buttons that bring it back.
import { computed } from "vue";
import { HistoryIcon, FileDiffIcon } from "@lucide/vue";
import { formatWhen, shortSha } from "@/format";
import { t } from "@/i18n";
import { pointTitle } from "@/timeline";
import Button from "@/components/ui/Button.vue";
import BranchThenRow from "./BranchThenRow.vue";
import ThenGraph from "./ThenGraph.vue";
import { useTimeline } from "./timeline";
import Skeleton from "@/components/ui/Skeleton.vue";

const d = useTimeline();
const different = computed(() => d.then?.branches.filter((b) => b.then !== b.now) ?? []);
const place = computed(() => d.then && (d.then.head.branch ?? t("dialogs.timeline.detachedAt", { hash: shortSha(d.then.head.hash) })));
</script>

<template>
  <div class="flex flex-col min-w-0 min-h-0 gap-8">
    <Skeleton v-if="!d.then && d.chosen && !d.error" :label="t('dialogs.timeline.loading')" :n="5" />
    <template v-else-if="d.then && d.point">
      <header class="flex items-center gap-8">
        <div class="flex-1 min-w-0">
          <h3 class="m-0 text-13 font-semibold truncate" :title="pointTitle(d.point)">{{ pointTitle(d.point) }}</h3>
          <span class="text-12 text-muted">{{ t("dialogs.timeline.on", { when: formatWhen(d.point.time), place: place ?? "" }) }}</span>
        </div>
        <span v-if="d.then.same" class="text-12 text-muted">{{ t("dialogs.timeline.same") }}</span>
        <Button v-else type="button" :disabled="!!d.blocked" :title="d.blocked" @click="d.restoreAll">
          <HistoryIcon :size="14" aria-hidden="true" />{{ t("dialogs.timeline.all") }}
        </Button>
      </header>
      <ul v-if="different.length" class="flex-none list-none m-0 p-0 max-h-[9rem] overflow-auto border border-border rounded-8">
        <BranchThenRow v-for="b in different" :key="b.name" :branch="b" />
      </ul>
      <section v-if="d.then.files.length" class="flex-none flex items-start gap-8">
        <ul class="flex-1 min-w-0 list-none m-0 p-0 max-h-[5rem] overflow-auto">
          <li v-for="f in d.then.files" :key="f" class="font-mono text-12 truncate" :title="f">{{ f }}</li>
        </ul>
        <Button type="button" :disabled="!!d.blocked" :title="d.blocked ?? t('dialogs.timeline.workTitle')" @click="d.restoreWork">
          <FileDiffIcon :size="14" aria-hidden="true" />{{ t("dialogs.timeline.work", d.then.files.length) }}
        </Button>
      </section>
      <p v-if="d.then.leftOut.length" class="m-0 text-12 text-muted">{{ t("dialogs.timeline.leftOut", { files: d.then.leftOut.join(", ") }) }}</p>
      <ThenGraph :graph="d.then.graph" />
    </template>
  </div>
</template>
