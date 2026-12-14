<script setup lang="ts">
// Element: the commands that delete the chosen branches, and a warning when some are remote.
import { t } from "@/i18n";
import { useCleanup } from "./cleanup";
import ListHead from "./ListHead.vue";

const c = useCleanup();
</script>

<template>
  <section class="commands">
    <ListHead :title="t('dialogs.cleanup.willRun')" />
    <pre class="mono">{{ c.commands.join("\n") }}</pre>
    <p v-if="c.remoteCount" class="muted small">{{ t("dialogs.cleanup.remoteWarning") }}</p>
  </section>
</template>

<style scoped>
pre {
  margin: 0;
  padding: var(--s8) var(--s8);
  background: var(--bg-subtle);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  white-space: pre-wrap;
  user-select: text;
}

.small {
  font-size: var(--fs-sm);
}
</style>
