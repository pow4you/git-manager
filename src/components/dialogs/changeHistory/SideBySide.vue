<script setup lang="ts">
// Box: the versions of a change that went different ways, a column each: the branches that have it,
// its message and its patch. Each can take the place of the one on this branch.
import { HistoryIcon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import PatchText from "./PatchText.vue";
import { useChangeHistory } from "./changeHistory";

const d = useChangeHistory();
</script>

<template>
  <div class="grid grid-flow-col auto-cols-[minmax(21rem,1fr)] gap-13 overflow-x-auto">
    <section v-for="v in d.ends" :key="v.hash" class="flex flex-col min-w-0 min-h-0 gap-8">
      <header class="flex items-center gap-8">
        <div class="flex-1 min-w-0">
          <h3 class="m-0 text-13 font-semibold truncate" :title="v.subject">{{ v.subject }}</h3>
          <span class="block truncate text-12 text-muted">
            {{ t("dialogs.changeHistory.versionOn", { number: v.number, branches: v.on.map((b) => b.replace(/^refs\/(heads|remotes)\//, "")).join(", ") }) }}
          </span>
        </div>
        <span v-if="v.hash === d.here?.hash" class="text-12 text-muted">{{ t("dialogs.changeHistory.isNow") }}</span>
        <Button v-else type="button" :disabled="!!d.blocked || d.checking" :title="d.blocked ?? t('dialogs.changeHistory.useThisTitle')" @click="d.restore(v)">
          <HistoryIcon :size="14" aria-hidden="true" />{{ t("dialogs.changeHistory.useThis") }}
        </Button>
      </header>
      <PatchText class="flex-1 min-h-0" :shown="d.patches[v.hash] ?? null" />
    </section>
  </div>
</template>
