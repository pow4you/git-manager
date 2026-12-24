<script setup lang="ts">
// Box: a sign-in the browser is open for: the code to enter there, if there is one, with Copy;
// Open browser again, and Cancel.
import { CopyIcon, SquareArrowOutUpRightIcon, XIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useAccountsVM } from "@/viewmodels/accounts";
import { useAppVM } from "@/viewmodels/app";
import Button from "@/components/ui/Button.vue";

const accounts = useAccountsVM();
const app = useAppVM();
</script>

<template>
  <div v-if="accounts.pending" role="status" class="flex flex-col items-start gap-8 p-13 border border-border rounded-8">
    <strong>{{
      t(accounts.pending.code ? "settings.accounts.waitCode" : "settings.accounts.waitBrowser", { platform: accounts.pending.label })
    }}</strong>
    <div v-if="accounts.pending.code" class="flex items-center gap-8">
      <code class="text-16 font-semibold select-text">{{ accounts.pending.code }}</code>
      <Button @click="app.copyText(accounts.pending.code, t('settings.accounts.code'))">
        <CopyIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.copyCode") }}
      </Button>
    </div>
    <p class="m-0 text-muted">{{ t("settings.accounts.waitHint") }}</p>
    <div class="flex gap-5">
      <Button @click="app.openPage(accounts.pending.url)">
        <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.openAgain") }}
      </Button>
      <Button @click="accounts.cancelSignIn"><XIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.cancel") }}</Button>
    </div>
  </div>
</template>
