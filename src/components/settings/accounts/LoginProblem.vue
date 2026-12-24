<script setup lang="ts">
// Box: why the last sign-in failed, what to do about it with a button that does it, and what the
// platform or git said under Details.
import { computed } from "vue";
import { t } from "@/i18n";
import { useUiStore } from "@/stores/ui";
import { useAccountsVM } from "@/viewmodels/accounts";
import { useAppVM } from "@/viewmodels/app";
import Button from "@/components/ui/Button.vue";

const accounts = useAccountsVM();
const app = useAppVM();
const ui = useUiStore();
const HELPERS = "https://git-scm.com/doc/credential-helpers";

/** With the form open, its own Sign in is the way to try again. */
const again = computed(() => !accounts.otherOpen && accounts.problem?.code !== "no-way");
const token = computed(() => !accounts.otherOpen && ["no-way", "other"].includes(accounts.problem?.code ?? ""));
</script>

<template>
  <div v-if="accounts.problem" role="alert" class="flex flex-col items-start gap-5 mt-8 p-13 border border-danger rounded-8">
    <strong class="text-danger">{{ t(`settings.accounts.problems.${accounts.problem.code}.title`, { host: accounts.problem.host }) }}</strong>
    <p class="m-0">{{ t(`settings.accounts.problems.${accounts.problem.code}.text`, { host: accounts.problem.host }) }}</p>
    <div class="flex flex-wrap gap-5">
      <Button v-if="accounts.problem.code === 'not-kept'" @click="app.openPage(HELPERS)">{{ t("settings.accounts.helperHelp") }}</Button>
      <Button v-if="again" variant="primary" @click="accounts.signInOn(accounts.problem.host)">{{ t("settings.accounts.tryAgain") }}</Button>
      <Button v-if="token" @click="accounts.openOther(accounts.problem.host)">{{ t("settings.accounts.useToken") }}</Button>
      <Button v-if="accounts.problem.code === 'no-way'" @click="ui.openSettings('updates')">{{ t("settings.accounts.installHelper") }}</Button>
    </div>
    <details v-if="accounts.problem.details" class="text-12 text-muted">
      <summary>{{ t("settings.accounts.details") }}</summary>
      <p class="mt-5 mx-0 mb-0 whitespace-pre-wrap select-text">{{ accounts.problem.details }}</p>
    </details>
  </div>
</template>
