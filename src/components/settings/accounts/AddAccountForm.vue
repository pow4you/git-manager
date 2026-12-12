<script setup lang="ts">
// Box: signing in to a GitHub account through Git Credential Manager, to make a profile for it.
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";
import CardTitle from "./CardTitle.vue";
import CardActions from "./CardActions.vue";
import CardField from "./CardField.vue";
import EditCard from "./EditCard.vue";

const profiles = useProfilesStore();
</script>

<template>
  <EditCard @submit.prevent="profiles.addAccount">
    <CardTitle>{{ t("settings.accounts.addTitle") }}</CardTitle>
    <p class="muted">{{ t("settings.accounts.addIntro") }}</p>
    <CardField
      v-model="profiles.loginHint"
      :label="t('settings.accounts.loginField')"
      :placeholder="t('settings.accounts.optional')"
      spellcheck="false"
      :disabled="profiles.signingIn"
    />
    <p v-if="profiles.signingIn" class="muted">{{ t("settings.accounts.waiting") }}</p>
    <CardActions>
      <button type="button" :disabled="profiles.signingIn" @click="profiles.showSignIn = false">
        {{ t("settings.accounts.cancel") }}
      </button>
      <button type="submit" class="primary" :disabled="profiles.signingIn">{{ t("settings.accounts.signIn") }}</button>
    </CardActions>
  </EditCard>
</template>
