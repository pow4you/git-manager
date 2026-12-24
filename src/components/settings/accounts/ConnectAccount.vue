<script setup lang="ts">
// Box: Connect an account: a button per platform that signs in in the browser, the sign-in under
// way, why the last one failed, and the form for another server or an access token.
import { computed } from "vue";
import { t } from "@/i18n";
import { useAccountsVM } from "@/viewmodels/accounts";
import Button from "@/components/ui/Button.vue";
import AccountsHeading from "./AccountsHeading.vue";
import LoginProblem from "./LoginProblem.vue";
import OtherServer from "./OtherServer.vue";
import PlatformIcon from "./PlatformIcon.vue";
import WaitingLogin from "./WaitingLogin.vue";

const accounts = useAccountsVM();
/** At least one platform signs in in the browser in this build. */
const inBrowser = computed(() => accounts.platforms.some((p) => p.ready));
</script>

<template>
  <section>
    <AccountsHeading :title="t('settings.accounts.connect')" :text="t(inBrowser ? 'settings.accounts.connectIntro' : 'settings.accounts.connectToken')" />
    <WaitingLogin v-if="accounts.pending" />
    <div v-else class="grid grid-cols-2 gap-8">
      <Button
        v-for="p in accounts.platforms"
        :key="p.id"
        class="justify-start gap-8 p-13"
        :disabled="accounts.signingIn"
        :title="p.ready ? undefined : t('settings.accounts.tokenOnly')"
        @click="accounts.signInOn(p.host)"
      >
        <PlatformIcon :id="p.id" />
        {{ p.label }}
      </Button>
    </div>
    <LoginProblem />
    <OtherServer v-if="!accounts.pending" />
  </section>
</template>
