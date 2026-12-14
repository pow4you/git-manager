<script setup lang="ts">
// Element: a profile's label, commit name and email, and its account and host.
import type { Profile } from "@/api";
import { t } from "@/i18n";

defineProps<{ profile: Profile }>();
</script>

<template>
  <div class="who">
    <strong>{{ profile.label }}</strong>
    <span class="muted">{{ profile.name }} &lt;{{ profile.email }}&gt;</span>
    <span class="muted">{{
      profile.login ? t("settings.accounts.github", { login: profile.login, host: profile.host }) : t("settings.accounts.noGithub")
    }}</span>
  </div>
</template>

<style scoped>
.who {
  display: flex;
  flex-direction: column;
}

span {
  font-size: var(--fs-sm);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
