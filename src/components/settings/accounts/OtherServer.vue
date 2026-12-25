<script setup lang="ts">
// Box: Use another server or an access token, closed until asked for: the server, what runs there
// unless the app knows, and the token with how to make one and a link to the page that does.
import { ChevronRightIcon, LogInIcon, SquareArrowOutUpRightIcon } from "@lucide/vue";
import { computed, ref, watch } from "vue";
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
import { formCheck } from "@/components/dialogs/shared/formCheck";

const accounts = useAccountsVM();
const app = useAppVM();
const helperCan = computed(() => accounts.helper && (accounts.otherKnown ? /^git(hub|lab)\.com$/.test(accounts.otherHost) : accounts.otherKind !== "gitea"));
const azure = computed(() => accounts.otherRuns === "azure");
const { wrong, passes } = formCheck((asked) => ({
  host: asked && !accounts.otherHost.trim() && t("common.needed"),
  organization: asked && azure.value && !accounts.organization.trim() && t("common.needed"),
  token: asked && !accounts.token.trim() && !helperCan.value && t("common.needed"),
}));

/** Opened from a card further down, it may be out of sight. */
const box = ref<HTMLElement>();
watch(
  () => [accounts.otherOpen, accounts.otherHost.length && accounts.otherKnown] as const,
  ([open]) => open && box.value?.scrollIntoView({ block: "nearest", behavior: "smooth" }),
  { flush: "post" },
);

function signIn() {
  if (!passes()) return;
  readyChime();
  void accounts.signInOther();
}
</script>

<template>
  <div ref="box" class="mt-8">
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
    <EditCard v-if="accounts.otherOpen" class="mt-5" novalidate @submit.prevent="signIn">
      <p class="mt-5 mx-0 mb-5 text-muted">{{ t(accounts.otherKnown ? `settings.accounts.steps.${accounts.otherRuns}` : "settings.accounts.otherIntro") }}</p>
      <CardField
        v-model="accounts.otherHost"
        :label="t('settings.accounts.serverField')"
        :problem="wrong.host"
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
        v-if="azure"
        v-model="accounts.organization"
        :label="t('settings.accounts.organization')"
        :problem="wrong.organization"
        :placeholder="t('settings.accounts.organizationPlaceholder')"
        spellcheck="false"
        autocapitalize="off"
        :disabled="accounts.signingIn"
      />
      <CardField
        v-model="accounts.token"
        type="password"
        autocomplete="off"
        :label="t('settings.accounts.tokenField')"
        :problem="wrong.token"
        :placeholder="helperCan ? t('settings.accounts.tokenOptional') : t('settings.accounts.tokenPlaceholder')"
        :disabled="accounts.signingIn"
      />
      <CardActions>
        <Button type="button" :disabled="!accounts.tokenPage" @click="app.openPage(accounts.tokenPage!)">
          <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.makeToken") }}
        </Button>
        <Button type="submit" variant="primary" :disabled="accounts.signingIn">
          <LogInIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.signIn") }}
        </Button>
      </CardActions>
    </EditCard>
  </div>
</template>
