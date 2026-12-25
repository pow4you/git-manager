<script setup lang="ts">
// Box: the name, email and GitHub account the repository uses now, and Sign in again, which drops
// the stored sign-in of that account and signs in again.
import { LogInIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { useAccountsVM } from "@/viewmodels/accounts";
import Button from "@/components/ui/Button.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import IdentityList from "./IdentityList.vue";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;
const forge = useForgeVM();
const profiles = useAccountsVM();
</script>

<template>
  <SettingsGroup v-if="forge.identity" :title="t('settings.accounts.uses', { repo: form.repoName })">
    <template #aside>
      <Button v-if="forge.identity.login.value" :disabled="profiles.busy" :title="t('settings.accounts.signInAgainTitle')" @click="profiles.signIn">
        <LogInIcon :size="14" aria-hidden="true" />
        {{ t("settings.accounts.signInAgain") }}
      </Button>
    </template>
    <IdentityList />
  </SettingsGroup>
</template>
