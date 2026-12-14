<script setup lang="ts">
// Element: who commits here and with which GitHub account; opens Settings, Accounts.
import { computed } from "vue";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useUiStore } from "@/stores/ui";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import ToolbarButton from "../ToolbarButton.vue";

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
  <ToolbarButton
    v-if="github.identity"
    :label="label"
    data-settings-toggle
    :title="title"
    @click="ui.openSettings('accounts')"
  >
    <template #lead>
      <AvatarImg :login="github.identity.login.value" :host="github.identity.host" :label="label" :size="1.125" />
    </template>
    {{ label }}<span v-if="github.identity.login.value" class="login">@{{ github.identity.login.value }}</span>
  </ToolbarButton>
</template>

<style scoped>
.login {
  font-size: var(--fs-xs);
  font-weight: 400;
  color: var(--text-muted);
}

@container toolbar (max-width: 80rem) {
  .login {
    display: none;
  }
}
</style>
