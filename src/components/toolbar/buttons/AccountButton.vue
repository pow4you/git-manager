<script setup lang="ts">
// Element: who commits here and with which GitHub account; opens Settings, Accounts.
import { computed } from "vue";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useUiStore } from "@/stores/ui";
import AvatarImg from "@/components/ui/AvatarImg.vue";

const github = useGithubStore();
const ui = useUiStore();

const label = computed(() => github.identity?.name.value ?? t("toolbar.noName"));
const title = computed(() => {
  const id = github.identity;
  if (!id) return "";
  return t("toolbar.accountTitle", {
    name: id.name.value ?? "?",
    email: id.email.value ?? "?",
    login: id.login.value ?? t("toolbar.accountNone"),
  });
});
</script>

<template>
  <button v-if="github.identity" class="account" data-settings-toggle :title="title" @click="ui.openSettings('accounts')">
    <AvatarImg :login="github.identity.login.value" :host="github.identity.host" :label="label" :size="1.125" />
    <strong>{{ label }}</strong>
    <span v-if="github.identity.login.value" class="login muted">@{{ github.identity.login.value }}</span>
  </button>
</template>

<style scoped>
/* At the right end, before Settings, set off from the repository buttons by a rule. */
.account {
  display: flex;
  align-items: center;
  gap: var(--s5);
  margin-left: var(--s5);
  padding-left: var(--s13);
  border-left: 0.0625rem solid var(--border) !important;
  border-radius: 0;
  border-color: transparent;
  background: transparent;
}

.login {
  font-size: var(--fs-xs);
}
</style>
