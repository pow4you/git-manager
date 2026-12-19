<script setup lang="ts">
// Box: signing in to a GitHub or GitLab account through Git Credential Manager, to make a profile
// for it.
import { LogInIcon, XIcon } from "@lucide/vue";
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
  <EditCard @submit.prevent="profiles.addAccount">
    <SubTitle>{{ t("settings.accounts.addTitle") }}</SubTitle>
    <p class="m-0 text-muted">{{ t("settings.accounts.addIntro") }}</p>
    <CardField
      v-model="profiles.hostHint"
      :label="t('settings.accounts.hostField')"
      list="account-hosts"
      spellcheck="false"
      :disabled="profiles.signingIn"
    />
    <datalist id="account-hosts">
      <option v-for="h in hosts" :key="h" :value="h" />
    </datalist>
    <CardField
      v-model="profiles.loginHint"
      :label="t('settings.accounts.loginField')"
      :placeholder="t('settings.accounts.optional')"
      spellcheck="false"
      :disabled="profiles.signingIn"
    />
    <p v-if="profiles.signingIn" class="m-0 text-muted">{{ t("settings.accounts.waiting") }}</p>
    <CardActions>
      <Button type="button" :disabled="profiles.signingIn" @click="profiles.showSignIn = false">
        <XIcon :size="14" aria-hidden="true" />
        {{ t("settings.accounts.cancel") }}
      </Button>
      <Button type="submit" variant="primary" :disabled="profiles.signingIn"><LogInIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.signIn") }}</Button>
    </CardActions>
  </EditCard>
</template>
