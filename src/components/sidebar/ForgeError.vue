<script setup lang="ts">
// Element: why the forge (GitHub or GitLab) could not be read, cut to three lines; the tooltip
// has all of it. When the requests and checks shown are the last saved ones, says how old they are.
// Without a stored sign-in it offers Sign in: the one place the app opens Git Credential
// Manager's window for pull requests and checks, because the user clicked it.
import { computed, ref } from "vue";
import { errorText, notSignedIn, relativeTime, shownError } from "@/format";
import { explain } from "@/problems";
import { t } from "@/i18n";
import { useUiStore } from "@/stores/ui";
import { useForgeVM } from "@/viewmodels/forge";
import Button from "@/components/ui/Button.vue";

const forge = useForgeVM();
const ui = useUiStore();

const problem = computed(() => (forge.status?.error ? explain(forge.status.error) : null));

const age = computed(() => {
  const st = forge.status;
  return st?.stale && st.fetchedAt ? t("sidebar.forgeAge", { when: relativeTime(st.fetchedAt) }) : "";
});

const signingIn = ref(false);
const signInError = ref<string | null>(null);
async function signIn() {
  if (signingIn.value) return;
  signingIn.value = true;
  signInError.value = null;
  try {
    await forge.signIn();
  } catch (e) {
    // Nothing here can sign in on its own: the Accounts page can.
    if (notSignedIn(errorText(e))) ui.openSettings("accounts");
    else signInError.value = errorText(e);
  } finally {
    signingIn.value = false;
  }
}
</script>

<template>
  <div v-if="forge.status?.error" class="mb-8">
    <p class="m-0 text-10 text-muted line-clamp-3" :title="shownError(forge.status.error)">
      {{ problem?.title }}
    </p>
    <p v-if="age" class="m-0 text-10 text-muted">{{ age }}</p>
    <Button v-if="notSignedIn(forge.status.error)" variant="link" class="text-10" :disabled="signingIn" @click="signIn">
      {{ signingIn ? t("sidebar.signingIn") : t("sidebar.signIn") }}
    </Button>
    <Button v-else-if="problem?.way === 'accounts'" variant="link" class="text-10" @click="ui.openSettings('accounts')">{{ t("problems.openAccounts") }}</Button>
    <p v-if="signInError" class="m-0 text-10 text-danger line-clamp-3 select-text" :title="signInError">{{ signInError }}</p>
  </div>
</template>
