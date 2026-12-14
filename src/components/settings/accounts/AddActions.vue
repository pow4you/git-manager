<script setup lang="ts">
// Box: Add GitHub account, and Add profile without signing in while no profile is open.
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";

const profiles = useProfilesStore();
</script>

<template>
  <div class="add-actions">
    <button
      :disabled="profiles.busy || profiles.signingIn"
      :title="t('settings.accounts.addAccountTitle')"
      @click="profiles.showSignIn = true"
    >
      {{ t("settings.accounts.addAccount") }}
    </button>
    <button v-if="!profiles.editing" :disabled="profiles.busy || profiles.signingIn" @click="profiles.startNew">
      {{ t("settings.accounts.addProfile") }}
    </button>
  </div>
</template>

<style scoped>
.add-actions {
  display: flex;
  gap: var(--s5);
}
</style>
