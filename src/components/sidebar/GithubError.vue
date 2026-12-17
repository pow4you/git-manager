<script setup lang="ts">
// Element: why the forge (GitHub or GitLab) could not be read, cut to three lines; the tooltip
// has all of it. When the requests and checks shown are the last saved ones, says how old they are.
// Without a stored sign-in it offers Sign in: the one place the app opens Git Credential
// Manager's window for pull requests and checks, because the user clicked it.
import { computed, ref } from "vue";
import { api, errorText, notSignedIn, relativeTime, shownError } from "@/api";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useReposStore } from "@/stores/repos";
import Button from "@/components/ui/Button.vue";

const github = useGithubStore();
const repos = useReposStore();

const age = computed(() => {
  const st = github.status;
  return st?.stale && st.fetchedAt ? t("sidebar.forgeAge", { when: relativeTime(st.fetchedAt) }) : "";
});

const signingIn = ref(false);
const signInError = ref<string | null>(null);
async function signIn() {
  const repo = repos.current?.path;
  if (!repo || signingIn.value) return;
  signingIn.value = true;
  signInError.value = null;
  try {
    await api.forgeSignIn(repo);
    await github.load();
  } catch (e) {
    signInError.value = errorText(e);
  } finally {
    signingIn.value = false;
  }
}
</script>

<template>
  <div v-if="github.status?.error" class="mb-8">
    <p class="m-0 text-10 text-muted line-clamp-3" :title="shownError(github.status.error)">
      {{ shownError(github.status.error) }}<template v-if="age"> {{ age }}</template>
    </p>
    <Button v-if="notSignedIn(github.status.error)" variant="link" class="text-10" :disabled="signingIn" @click="signIn">
      {{ signingIn ? t("sidebar.signingIn") : t("sidebar.signIn") }}
    </Button>
    <p v-if="signInError" class="m-0 text-10 text-danger line-clamp-3 select-text" :title="signInError">{{ signInError }}</p>
  </div>
</template>
