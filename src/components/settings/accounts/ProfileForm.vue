<script setup lang="ts">
// Box: the profile being made or edited: label, commit name and email (with the new account's
// addresses offered), GitHub login; Cancel and Save.
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";
import CardTitle from "./CardTitle.vue";
import CardActions from "./CardActions.vue";
import CardField from "./CardField.vue";
import EditCard from "./EditCard.vue";

const profiles = useProfilesStore();
</script>

<template>
  <EditCard v-if="profiles.editing" @submit.prevent="profiles.save">
    <CardTitle>{{ profiles.editing.id ? t("settings.accounts.editTitle") : t("settings.accounts.newTitle") }}</CardTitle>
    <CardField
      v-model="profiles.editing.label"
      :label="t('settings.accounts.labelField')"
      :placeholder="t('settings.accounts.labelPlaceholder')"
    />
    <CardField v-model="profiles.editing.name" :label="t('settings.accounts.nameField')" />
    <CardField
      v-model="profiles.editing.email"
      :label="t('settings.accounts.emailField')"
      type="email"
      list="profile-emails"
    />
    <datalist id="profile-emails">
      <option v-for="e in profiles.emailChoices" :key="e" :value="e" />
    </datalist>
    <CardField
      v-model="profiles.editing.login"
      :label="t('settings.accounts.loginField')"
      :placeholder="t('settings.accounts.loginPlaceholder')"
      spellcheck="false"
    />
    <CardActions>
      <button type="button" :disabled="profiles.busy" @click="profiles.edit(null)">{{ t("settings.accounts.cancel") }}</button>
      <button type="submit" class="primary" :disabled="profiles.busy">{{ t("settings.accounts.saveProfile") }}</button>
    </CardActions>
  </EditCard>
</template>
