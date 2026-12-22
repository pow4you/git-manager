<script setup lang="ts">
// Box: the receipt before a rebase: how many commits it rewrites and how many stay (left out when
// `bare`, where the dialog lists them), how many are on a remote already, and the refs that keep
// the old commits.
import { computed } from "vue";
import type { Receipt } from "@/api";
import { t } from "@/i18n";
import WarningNote from "./WarningNote.vue";

const props = defineProps<{ receipt: Receipt; bare?: boolean }>();

/** More names than this are counted instead. */
const NAMES = 4;
const rewritten = computed(() => props.receipt.commits.filter((c) => c.fate !== "dropped" && c.fate !== "present" && c.fate !== "merge").length);
const names = computed(() => {
  const all = props.receipt.leftBehind;
  const shown = all.slice(0, NAMES).join(", ");
  return all.length > NAMES ? t("dialogs.receipt.andMore", { names: shown, n: all.length - NAMES }) : shown;
});
</script>

<template>
  <div class="receipt grid gap-5">
    <p v-if="!bare" class="m-0 text-muted">
      {{ t("dialogs.receipt.rewrites", rewritten) }}
      <template v-if="receipt.kept">{{ t("dialogs.receipt.keeps", receipt.kept) }}</template>
    </p>
    <p v-if="receipt.leftBehind.length" class="m-0 text-muted [overflow-wrap:anywhere]">
      {{ t("dialogs.receipt.leftBehind", { branch: receipt.branch, names }, receipt.leftBehind.length) }}
    </p>
    <WarningNote v-if="receipt.pushed" class="mb-0">{{ t("dialogs.receipt.pushed", { branch: receipt.branch }, receipt.pushed) }}</WarningNote>
  </div>
</template>
