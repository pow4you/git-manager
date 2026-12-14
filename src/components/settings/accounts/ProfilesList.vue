<script setup lang="ts">
// Box: the profiles, then adding one: from a GitHub account or without.
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";
import CardTitle from "./CardTitle.vue";
import AddAccountForm from "./AddAccountForm.vue";
import AddActions from "./AddActions.vue";
import ProfileItem from "./ProfileItem.vue";

const profiles = useProfilesStore();
</script>

<template>
  <section>
    <CardTitle>{{ t("settings.accounts.profiles") }}</CardTitle>
    <ul class="profiles">
      <ProfileItem v-for="p in profiles.profiles" :key="p.id" :profile="p" />
      <li v-if="!profiles.profiles.length" class="none muted">{{ t("settings.accounts.none") }}</li>
    </ul>
    <AddActions v-if="!profiles.showSignIn" />
    <AddAccountForm v-else />
  </section>
</template>

<style scoped>
.profiles {
  list-style: none;
  margin: 0 0 var(--s8);
  padding: 0;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.none {
  padding: var(--s8) var(--s8);
}
</style>
