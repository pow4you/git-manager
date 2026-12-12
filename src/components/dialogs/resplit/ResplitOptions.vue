<script setup lang="ts">
// Box: what happens to the branch itself (child branches, moved off or deleted) and merging the
// new branches.
import { t } from "@/i18n";
import OptionCheck from "./OptionCheck.vue";
import { useResplit } from "./resplit";

const r = useResplit();
</script>

<template>
  <OptionCheck v-model="r.asChildren" :title="r.childrenTitle" :disabled="!r.canChildren || r.busy">
    {{ t("dialogs.resplit.children", { branch: r.branch }) }}
  </OptionCheck>
  <OptionCheck v-if="r.offerMoveOff" v-model="r.moveOffSource" :title="r.moveOffTitle" :disabled="!r.canMoveOff || r.busy">
    {{ t("dialogs.resplit.moveOff", { branch: r.branch }) }}
  </OptionCheck>
  <OptionCheck v-else v-model="r.deleteSource" :title="r.deleteTitle" :disabled="!r.canDelete || r.busy">
    {{ t("dialogs.resplit.deleteAfter", { branch: r.branch }) }}
  </OptionCheck>
  <OptionCheck v-model="r.mergeAfter" :title="r.mergeTitle" :disabled="!r.canMerge || r.busy">
    {{ t("dialogs.resplit.mergeEach", { target: r.mergeTarget ?? "main" }) }}
  </OptionCheck>
</template>
