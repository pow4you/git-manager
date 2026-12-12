<script setup lang="ts">
// Element: opens the profile in the form below.
import type { Profile } from "@/api";
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";

const props = defineProps<{ profile: Profile }>();
const profiles = useProfilesStore();
</script>

<template>
  <button :disabled="profiles.busy" @click="profiles.edit(props.profile)">{{ t("settings.accounts.edit") }}</button>
</template>
