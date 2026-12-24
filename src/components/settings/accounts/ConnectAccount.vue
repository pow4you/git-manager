<script setup lang="ts">
// Box: Connect an account: a button per platform that signs in in the browser, the sign-in under
// way, why the last one failed, and the form for another server or an access token.
import { computed } from "vue";
import { readyChime } from "@/chime";
import { t } from "@/i18n";
import { useAccountsVM } from "@/viewmodels/accounts";
import Button from "@/components/ui/Button.vue";
import AccountsHeading from "./AccountsHeading.vue";
import LoginProblem from "./LoginProblem.vue";
import LoginProgress from "./LoginProgress.vue";
import OtherServer from "./OtherServer.vue";
import PlatformIcon from "./PlatformIcon.vue";

const accounts = useAccountsVM();
/** At least one platform signs in in the browser in this build. */
const inBrowser = computed(() => accounts.platforms.some((p) => p.ready));

function signIn(host: string) {
  // Sound needs a click first, and the chime comes long after this one.
  readyChime();
  void accounts.signInOn(host);
}
</script>

<template>
  <section>
    <AccountsHeading :title="t('settings.accounts.connect')" :text="t(inBrowser ? 'settings.accounts.connectIntro' : 'settings.accounts.connectToken')" />
    <LoginProgress v-if="accounts.pending || accounts.arrived" />
    <div v-else class="grid grid-cols-2 gap-8">
      <Button
        v-for="p in accounts.platforms"
        :key="p.id"
        class="justify-start gap-8 p-13"
        :disabled="accounts.signingIn"
        :title="p.ready ? undefined : t('settings.accounts.tokenOnly')"
        @click="signIn(p.host)"
      >
        <PlatformIcon :id="p.id" />
        {{ p.label }}
      </Button>
    </div>
    <LoginProblem />
    <OtherServer v-if="!accounts.pending && !accounts.arrived" />
  </section>
</template>
