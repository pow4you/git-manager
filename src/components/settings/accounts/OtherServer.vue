<script setup lang="ts">
// Box: Use another server or an access token, closed until asked for: the server, what runs there
// unless the app knows, and the token with a link to the page that makes one.
import { ChevronRightIcon, LogInIcon, SquareArrowOutUpRightIcon } from "@lucide/vue";
import { computed } from "vue";
import { readyChime } from "@/chime";
import type { HostKind } from "@/gateway/app";
import { t } from "@/i18n";
import { useAccountsVM } from "@/viewmodels/accounts";
import { useAppVM } from "@/viewmodels/app";
import Button from "@/components/ui/Button.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import CardActions from "./CardActions.vue";
import CardField from "./CardField.vue";
import EditCard from "./EditCard.vue";

const accounts = useAccountsVM();
const app = useAppVM();
const helperCan = computed(() => accounts.helper && (accounts.otherKnown ? /^git(hub|lab)\.com$/.test(accounts.otherHost) : accounts.otherKind !== "gitea"));
const canSignIn = computed(() => !!accounts.otherHost.trim() && (!!accounts.token.trim() || helperCan.value));

function signIn() {
  readyChime();
  void accounts.signInOther();
}
</script>

<template>
  <div class="mt-8">
    <Button
      variant="quiet"
      class="px-5"
      :aria-expanded="accounts.otherOpen"
      :disabled="accounts.signingIn"
      @click="accounts.otherOpen = !accounts.otherOpen"
    >
      <ChevronRightIcon :size="14" class="transition-transform" :class="{ 'rotate-90': accounts.otherOpen }" aria-hidden="true" />
      {{ t("settings.accounts.other") }}
    </Button>
    <EditCard v-if="accounts.otherOpen" class="mt-5" @submit.prevent="signIn">
      <p class="mt-5 mx-0 mb-5 text-muted">{{ t("settings.accounts.otherIntro") }}</p>
      <CardField
        v-model="accounts.otherHost"
        :label="t('settings.accounts.serverField')"
        :placeholder="t('settings.accounts.serverPlaceholder')"
        list="account-hosts"
        spellcheck="false"
        autocapitalize="off"
        :disabled="accounts.signingIn"
      />
      <datalist id="account-hosts">
        <option v-for="h in accounts.hosts" :key="h" :value="h" />
      </datalist>
      <div v-if="!accounts.otherKnown" class="grid grid-cols-[8.75rem_1fr] items-center gap-8">
        {{ t("settings.accounts.runsField") }}
        <SettingSelect :model-value="accounts.otherKind" @update:model-value="accounts.otherKind = $event as HostKind">
          <SelectOption value="gitea">{{ t("settings.accounts.giteaLabel") }}</SelectOption>
          <SelectOption value="gitlab">GitLab</SelectOption>
          <SelectOption value="github">GitHub Enterprise</SelectOption>
        </SettingSelect>
      </div>
      <CardField
        v-model="accounts.token"
        type="password"
        autocomplete="off"
        :label="t('settings.accounts.tokenField')"
        :placeholder="helperCan ? t('settings.accounts.tokenOptional') : t('settings.accounts.tokenPlaceholder')"
        :disabled="accounts.signingIn"
      />
      <CardActions>
        <Button type="button" :disabled="!accounts.tokenPage" @click="app.openPage(accounts.tokenPage!)">
          <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.makeToken") }}
        </Button>
        <Button type="submit" variant="primary" :disabled="accounts.signingIn || !canSignIn">
          <LogInIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.signIn") }}
        </Button>
      </CardActions>
    </EditCard>
  </div>
</template>
