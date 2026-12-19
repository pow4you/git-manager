<script setup lang="ts">
// Box: the profile being made or edited: label, commit name and email (with the new account's
// addresses offered), login and its host (github.com, gitlab.com or a named host); Cancel and Save.
import { CheckIcon, XIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useProfilesStore } from "@/stores/profiles";
import Button from "@/components/ui/Button.vue";
import SubTitle from "../fields/SubTitle.vue";
import CardActions from "./CardActions.vue";
import CardField from "./CardField.vue";
import EditCard from "./EditCard.vue";

const profiles = useProfilesStore();
const settings = useSettingsStore();
/** github.com, gitlab.com and the hosts named in Settings. */
const hosts = computed(() => ["github.com", "gitlab.com", ...Object.keys(settings.values.forgeHosts)]);
</script>

<template>
  <EditCard v-if="profiles.editing" @submit.prevent="profiles.save">
    <SubTitle>{{ profiles.editing.id ? t("settings.accounts.editTitle") : t("settings.accounts.newTitle") }}</SubTitle>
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
    <CardField
      v-if="profiles.editing.login"
      v-model="profiles.editing.host"
      :label="t('settings.accounts.hostField')"
      list="profile-hosts"
      spellcheck="false"
    />
    <datalist id="profile-hosts">
      <option v-for="h in hosts" :key="h" :value="h" />
    </datalist>
    <CardActions>
      <Button type="button" :disabled="profiles.busy" @click="profiles.edit(null)"><XIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.cancel") }}</Button>
      <Button type="submit" variant="primary" :disabled="profiles.busy"><CheckIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.saveProfile") }}</Button>
    </CardActions>
  </EditCard>
</template>
