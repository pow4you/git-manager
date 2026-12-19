<script setup lang="ts">
// Box: the name, email and GitHub account the repository uses now, and Sign in again, which drops
// the stored sign-in of that account and signs in again.
import { LogInIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useForgeStore } from "@/stores/forge";
import { useProfilesStore } from "@/stores/profiles";
import { useSettingsFormStore } from "@/stores/settingsForm";
import Button from "@/components/ui/Button.vue";
import SubTitle from "../fields/SubTitle.vue";
import IdentityList from "./IdentityList.vue";

const form = useSettingsFormStore();
const forge = useForgeStore();
const profiles = useProfilesStore();
</script>

<template>
  <section v-if="forge.identity">
    <SubTitle>{{ t("settings.accounts.uses", { repo: form.repoName }) }}</SubTitle>
    <IdentityList />
    <Button
      v-if="forge.identity.login.value"
      :disabled="profiles.busy"
      :title="t('settings.accounts.signInAgainTitle')"
      @click="profiles.signIn"
    >
      <LogInIcon :size="14" aria-hidden="true" />
      {{ t("settings.accounts.signInAgain") }}
    </Button>
  </section>
</template>
