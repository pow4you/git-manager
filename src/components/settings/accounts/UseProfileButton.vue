<script setup lang="ts">
// Element: makes the repository commit as this profile and push with its GitHub account.
import type { Profile } from "@/api";
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";
import { useSettingsFormStore } from "@/stores/settingsForm";

const props = defineProps<{ profile: Profile }>();
const form = useSettingsFormStore();
const profiles = useProfilesStore();
</script>

<template>
  <button
    class="primary"
    :disabled="profiles.busy"
    :title="t('settings.accounts.useTitle')"
    @click="profiles.use(props.profile)"
  >
    {{ t("settings.accounts.useFor", { repo: form.repoName }) }}
  </button>
</template>
