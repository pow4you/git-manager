<script setup lang="ts">
// Box: From GitHub or URL. From GitHub needs a signed-in account.
import { t } from "@/i18n";
import { useClone } from "./clone";
import CloneTab from "./CloneTab.vue";

const c = useClone();
</script>

<template>
  <div class="tabs" role="tablist">
    <CloneTab
      :active="c.tab === 'github'"
      :disabled="c.busy || !c.accounts.length"
      :title="c.accounts.length ? '' : t('dialogs.clone.noAccount')"
      @click="c.tab = 'github'"
    >
      {{ t("dialogs.clone.fromGithub") }}
    </CloneTab>
    <CloneTab :active="c.tab === 'url'" :disabled="c.busy" @click="c.tab = 'url'">{{ t("dialogs.clone.url") }}</CloneTab>
  </div>
</template>

<style scoped>
.tabs {
  display: flex;
  gap: 0.25rem;
  margin-bottom: 0.625rem;
}
</style>
