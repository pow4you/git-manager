<script setup lang="ts">
// Box: the profile being made or edited: label, commit name and email (with the new account's
// addresses offered), and, closed, its login and host; Cancel and Save.
import { CheckIcon, XIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useAccountsVM } from "@/viewmodels/accounts";
import Button from "@/components/ui/Button.vue";
import SubTitle from "../fields/SubTitle.vue";
import CardActions from "./CardActions.vue";
import CardField from "./CardField.vue";
import EditCard from "./EditCard.vue";
import { formCheck } from "@/components/dialogs/shared/formCheck";

const profiles = useAccountsVM();
const title = computed(() => {
  if (profiles.editing?.id) return t("settings.accounts.editTitle");
  return t(profiles.fromSignIn ? "settings.accounts.newFromAccount" : "settings.accounts.newTitle");
});

const { wrong, passes } = formCheck((asked) => {
  const p = profiles.editing;
  const needed = (text = "") => asked && !text.trim() && t("common.needed");
  return {
    label: needed(p?.label),
    name: needed(p?.name),
    email: needed(p?.email) || (asked && !/^[^\s@]+@[^\s@]+$/.test(p?.email.trim() ?? "") && t("settings.accounts.badEmail")),
  };
});
const save = () => passes() && void profiles.save();
</script>

<template>
  <EditCard v-if="profiles.editing" novalidate @submit.prevent="save">
    <SubTitle>{{ title }}</SubTitle>
    <CardField
      v-model="profiles.editing.label"
      :label="t('settings.accounts.labelField')"
      :problem="wrong.label"
      :placeholder="t('settings.accounts.labelPlaceholder')"
    />
    <CardField v-model="profiles.editing.name" :label="t('settings.accounts.nameField')" :problem="wrong.name" />
    <CardField
      v-model="profiles.editing.email"
      :label="t('settings.accounts.emailField')"
      :problem="wrong.email"
      type="email"
      list="profile-emails"
    />
    <datalist id="profile-emails">
      <option v-for="e in profiles.emailChoices" :key="e" :value="e" />
    </datalist>
    <details class="py-5">
      <summary class="text-muted">{{ t("settings.accounts.accountDetails") }}</summary>
      <div class="flex flex-col gap-5 pt-5">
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
          <option v-for="h in profiles.hosts" :key="h" :value="h" />
        </datalist>
      </div>
    </details>
    <CardActions>
      <Button type="button" :disabled="profiles.busy" @click="profiles.edit(null)"><XIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.cancel") }}</Button>
      <Button type="submit" variant="primary" :disabled="profiles.busy"><CheckIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.saveProfile") }}</Button>
    </CardActions>
  </EditCard>
</template>
