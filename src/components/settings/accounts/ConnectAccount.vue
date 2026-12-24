<script setup lang="ts">
// Box: Connect an account: the platforms that sign in in the browser, below them the ones that take
// an access token, the sign-in under way, why the last one failed, and the form for another server or an access token.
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
const inBrowser = computed(() => accounts.platforms.filter((p) => p.ready));
const withToken = computed(() => accounts.platforms.filter((p) => !p.ready));

function signIn(host: string) {
  // Sound needs a click first, and the chime comes long after this one.
  readyChime();
  void accounts.signInOn(host);
}
</script>

<template>
  <section>
    <AccountsHeading :title="t('settings.accounts.connect')" :text="t(inBrowser.length ? 'settings.accounts.connectIntro' : 'settings.accounts.connectToken')" />
    <LoginProgress v-if="accounts.pending || accounts.arrived" />
    <template v-else>
      <div v-if="inBrowser.length" class="grid grid-cols-2 gap-8 mb-13">
        <Button v-for="p in inBrowser" :key="p.id" class="justify-start gap-8 p-13" :disabled="accounts.signingIn" @click="signIn(p.host)">
          <PlatformIcon :id="p.id" />{{ p.label }}
        </Button>
      </div>
      <p v-if="inBrowser.length && withToken.length" class="mt-0 mx-0 mb-5 text-muted">{{ t("settings.accounts.withToken") }}</p>
      <!-- One row, or two when the window is narrow. -->
      <div class="grid grid-cols-[repeat(auto-fit,minmax(9.5rem,1fr))] gap-8">
        <Button v-for="p in withToken" :key="p.id" class="justify-start gap-8 p-13" :disabled="accounts.signingIn" @click="signIn(p.host)">
          <PlatformIcon :id="p.id" />{{ p.label }}
        </Button>
      </div>
    </template>
    <LoginProblem />
    <OtherServer v-if="!accounts.pending && !accounts.arrived" />
  </section>
</template>
