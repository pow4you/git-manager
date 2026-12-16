<script setup lang="ts">
// Element: what merge and what rebase would do, each with its git command.
import { t } from "@/i18n";
import { useSync } from "./sync";

const s = useSync();
</script>

<template>
  <dl class="choices">
    <dt>{{ t("dialogs.sync.merge") }}</dt>
    <dd>
      {{ t("dialogs.sync.mergeExplained", { other: s.d.other }) }}
      <span class="command">git merge {{ s.mode === "update" ? "--no-ff " : "" }}{{ s.d.other }}</span>
    </dd>
    <dt>{{ t("dialogs.sync.rebase") }}</dt>
    <dd>
      {{ t("dialogs.sync.rebaseExplained", { branch: s.d.branch, other: s.d.other }, s.d.ahead) }}
      <span class="command">git rebase {{ s.d.other }}</span>
    </dd>
  </dl>
</template>

<style scoped>
.choices {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: var(--s8) var(--s13);
  margin: var(--s8) 0 0;
}

dt {
  font-weight: 600;
}

dd {
  display: grid;
  gap: var(--s2);
  margin: 0;
}

.command {
  margin: var(--s8) 0 0;
  font-family: var(--mono);
  font-size: var(--fs-sm);
  color: var(--text-muted);
  overflow-wrap: anywhere;
}
</style>
