<script setup lang="ts">
// Element: Merge into the target; or Switch and merge, when conflicts must be resolved there.
import { t } from "@/i18n";
import { useMerge } from "./merge";

const m = useMerge();
</script>

<template>
  <button
    v-if="m.needsSwitch"
    class="primary"
    :disabled="m.busy || m.loading"
    :title="`git switch ${m.target}, then git merge --no-ff ${m.source}`"
    @click="m.merge(true)"
  >
    {{ t("dialogs.merge.switchAndMerge", { target: m.target }) }}
  </button>
  <button
    v-else
    class="primary"
    :disabled="m.busy || m.loading || !m.preview || m.preview.alreadyMerged || !m.message.trim()"
    @click="m.merge()"
  >
    {{ m.busy ? t("dialogs.merge.merging") : t("dialogs.merge.mergeInto", { target: m.target }) }}
  </button>
</template>
