<script setup lang="ts">
// Element: who commits here and with which GitHub account; opens Settings, Accounts. Narrower
// toolbars drop the @login, then the name, leaving the picture. Always
// there: without a repository it shows the first signed-in account, and with none it reads
// "Sign in", which opens Accounts too.
import { computed, onMounted } from "vue";
import { UserRoundIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useForgeStore } from "@/stores/forge";
import { useProfilesStore } from "@/stores/profiles";
import { useUiStore } from "@/stores/ui";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import ToolbarButton from "../ToolbarButton.vue";

const forge = useForgeStore();
const profiles = useProfilesStore();
const ui = useUiStore();
onMounted(() => {
  if (!profiles.profiles.length) void profiles.load();
});

/** Without a repository: the first profile with an account. */
const account = computed(() => profiles.profiles.find((p) => p.login) ?? null);

const who = computed(() => {
  const id = forge.identity;
  if (id) return { name: id.name.value ?? t("toolbar.noName"), login: id.login.value, host: id.host };
  const a = account.value;
  if (a) return { name: a.name || a.login, login: a.login, host: a.host };
  return null;
});

const title = computed(() => {
  const id = forge.identity;
  if (!id) return who.value ? "" : t("toolbar.signInTitle");
  return t("toolbar.accountTitle", {
    name: id.name.value ?? "?",
    email: id.email.value ?? "?",
    login: id.login.value ?? t("toolbar.accountNone"),
  });
});
</script>

<template>
  <ToolbarButton
    v-if="who"
    :label="who.name"
    collapse="late"
    data-settings-toggle
    :title="title"
    @click="ui.openSettings('accounts')"
  >
    <template #lead>
      <AvatarImg :login="who.login" :host="who.host" :label="who.name" :size="1.125" />
    </template>
    {{ who.name }}<span v-if="who.login" class="text-10 font-normal text-muted @max-[80rem]/toolbar:hidden">@{{ who.login }}</span>
  </ToolbarButton>
  <ToolbarButton
    v-else
    :icon="UserRoundIcon"
    :label="t('toolbar.signIn')"
    data-settings-toggle
    :title="title"
    @click="ui.openSettings('accounts')"
  />
</template>
