<script setup lang="ts">
// Box: what will be created, visibility first (in red when public), and what happens after.
import { t } from "@/i18n";
import WarningNote from "../shared/WarningNote.vue";
import { usePublish } from "./publish";

const p = usePublish();
</script>

<template>
  <i18n-t v-if="p.isPrivate" keypath="dialogs.publish.confirmPrivate" tag="p">
    <template #visibility><strong>{{ t("dialogs.publish.visibilityPrivate") }}</strong></template>
    <template #name><strong>{{ p.full }}</strong></template>
  </i18n-t>
  <WarningNote v-else>
    <i18n-t keypath="dialogs.publish.confirmPublic" tag="p">
      <template #visibility><strong>{{ t("dialogs.publish.visibilityPublic") }}</strong></template>
      <template #name><strong>{{ p.full }}</strong></template>
    </i18n-t>
  </WarningNote>
  <p>{{ t("dialogs.publish.then", { remote: p.info?.remote ?? "", branch: p.info?.branch ?? "" }) }}</p>
</template>
