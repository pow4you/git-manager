<script setup lang="ts">
// Box: where the new branches start (to choose), the commit that is, how the board works, and
// whether your files change.
import { t } from "@/i18n";
import BaseSelect from "./BaseSelect.vue";
import { useResplit } from "./resplit";

const r = useResplit();
</script>

<template>
  <p class="muted">
    {{ t("dialogs.resplit.startFrom") }}
    <BaseSelect />
    <template v-if="r.source">
      <i18n-t keypath="dialogs.resplit.baseInfo" tag="span">
        <template #hash><span class="mono">{{ r.source.base.slice(0, 8) }}</span></template>
        <template #subject>{{ r.source.baseSubject }}</template>
      </i18n-t>
      {{
        r.moveOffSource && r.canMoveOff && r.source.checkedOut
          ? t("dialogs.resplit.filesMove", { branch: r.branch })
          : t("dialogs.resplit.filesKept")
      }}
    </template>
  </p>
</template>
