<script setup lang="ts">
// Box: From your accounts (GitHub and GitLab) or URL. The first needs a signed-in account.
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
  gap: var(--s5);
  margin-bottom: var(--s8);
}
</style>
