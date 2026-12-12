<script setup lang="ts">
// Element: what the pull request would bring: checking, no commits, or how many and what is not
// pushed yet.
import { t } from "@/i18n";
import { useCreatePr } from "./createPr";

const pr = useCreatePr();
</script>

<template>
  <p v-if="pr.loading" class="status muted">{{ t("dialogs.createPr.checking") }}</p>
  <template v-else-if="pr.draft">
    <p v-if="pr.draft.commits === 0" class="status warn">{{ t("dialogs.createPr.noCommits", { base: pr.base, branch: pr.branch }) }}</p>
    <p v-else class="status muted">
      {{ t("dialogs.createPr.commits", pr.draft.commits) }}
      <i18n-t v-if="!pr.draft.onRemote" keypath="dialogs.createPr.notOnRemote" tag="span">
        <template #branch>{{ pr.branch }}</template>
        <template #remote>{{ pr.draft.remote }}</template>
        <template #command><span class="mono">git push --set-upstream {{ pr.draft.remote }} {{ pr.branch }}</span></template>
      </i18n-t>
      <template v-else-if="pr.draft.unpushed">
        {{ t("dialogs.createPr.unpushed", { remote: pr.draft.remote }, pr.draft.unpushed) }}
      </template>
    </p>
  </template>
</template>

<style scoped>
.status {
  margin: 1em 0;
}

.warn {
  color: var(--danger);
}
</style>
