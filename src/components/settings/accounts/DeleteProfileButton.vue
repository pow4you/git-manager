<script setup lang="ts">
// Element: deletes the profile.
import type { Profile } from "@/api";
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";

const props = defineProps<{ profile: Profile }>();
const profiles = useProfilesStore();
</script>

<template>
  <button :disabled="profiles.busy" @click="profiles.remove(props.profile)">{{ t("settings.accounts.delete") }}</button>
</template>
