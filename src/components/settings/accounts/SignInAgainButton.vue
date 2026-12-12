<script setup lang="ts">
// Element: drops the stored sign-in of the repository's GitHub account and signs in again.
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useProfilesStore } from "@/stores/profiles";

const github = useGithubStore();
const profiles = useProfilesStore();
</script>

<template>
  <button
    v-if="github.identity?.login.value"
    :disabled="profiles.busy"
    :title="t('settings.accounts.signInAgainTitle')"
    @click="profiles.signIn"
  >
    {{ t("settings.accounts.signInAgain") }}
  </button>
</template>
