<script setup lang="ts">
// Box: one profile: avatar; its label, commit name and email, and its account and host; in use
// (or Use for this repository, which makes the repository commit as it and push with its
// account), Sign out (Sign in, in green, once signed out), Edit (opens it in the form below) and
// Delete, which turns fully red when signed out.
import { CheckIcon, LogInIcon, LogOutIcon, PencilLineIcon, Trash2Icon } from "@lucide/vue";
import { computed } from "vue";
import { readyChime } from "@/chime";
import type { Profile } from "@/gateway/accounts";
import { t } from "@/i18n";
import { useAccountsVM } from "@/viewmodels/accounts";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import Button from "@/components/ui/Button.vue";
import { useAppVM } from "@/viewmodels/app";

const props = defineProps<{ profile: Profile }>();
const form = useAppVM().form;
const profiles = useAccountsVM();
const inUse = computed(() => profiles.inUse(props.profile));
/** One that is only a name and an email has nothing to sign out of. */
const signedIn = computed(() => !props.profile.login || profiles.isSignedIn(props.profile));
const busy = computed(() => profiles.busy || profiles.signingIn);

// The second click of a double-click would land on what the first one put there: Sign in, or the
// next card's Delete.
function signInOrOut(e: MouseEvent) {
  if (e.detail > 1) return;
  if (signedIn.value) return void profiles.signOut(props.profile);
  readyChime();
  void profiles.signInAs(props.profile);
}
function remove(e: MouseEvent) {
  if (e.detail <= 1) void profiles.remove(props.profile);
}
const LEAVE = "hover:enabled:bg-danger hover:enabled:border-danger hover:enabled:text-accent-contrast active:enabled:bg-danger";
const WHO = "text-12 text-muted truncate";
</script>

<template>
  <li data-springs class="flex flex-wrap items-center gap-5 p-8 bg-bg border border-border rounded-8" :class="{ 'bg-bg-subtle': inUse, 'animate-arrive': profiles.landed === profile.id }">
    <div class="flex items-center gap-5 flex-[1_1_14rem] min-w-0">
      <AvatarImg :login="profile.login || null" :host="profile.host" :label="profile.label" :size="1.75" />
      <div class="flex flex-col flex-1 min-w-0">
        <strong>{{ profile.label }}</strong>
        <span :class="WHO">{{ profile.name }} &lt;{{ profile.email }}&gt;</span>
        <span v-if="profile.login" :class="WHO">{{
          t("settings.accounts.github", { login: profile.login, host: profile.host })
        }}</span>
      </div>
    </div>
    <!-- Below the name when the window is narrow. -->
    <div class="flex flex-wrap items-center justify-end gap-5 ml-auto">
      <span v-if="inUse" class="inline-flex items-center px-5 rounded-[calc(var(--h-pill)/2)] text-10 leading-pill whitespace-nowrap align-middle bg-badge-local text-badge-local-text">{{ t("settings.accounts.inUse") }}</span>
      <Button
        v-else-if="form.repoName"
        variant="primary"
        :disabled="profiles.busy"
        :title="t('settings.accounts.useTitle')"
        @click="profiles.use(profile)"
      >
        <CheckIcon :size="14" aria-hidden="true" />
        {{ t("settings.accounts.useFor", { repo: form.repoName }) }}
      </Button>
      <Button v-if="profile.login" :variant="signedIn ? 'default' : 'ok'" :class="signedIn && LEAVE" :disabled="busy" :title="signedIn ? t('settings.accounts.signOutTitle') : undefined" @click="signInOrOut">
        <component :is="signedIn ? LogOutIcon : LogInIcon" :size="14" aria-hidden="true" />{{ t(signedIn ? "settings.accounts.signOut" : "settings.accounts.signIn") }}
      </Button>
      <Button :disabled="busy" @click="profiles.edit(profile)"><PencilLineIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.edit") }}</Button>
      <Button :variant="signedIn ? 'default' : 'danger'" :class="signedIn && 'text-danger'" :disabled="busy" :title="profile.login ? t('settings.accounts.deleteTitle') : undefined" @click="remove">
        <Trash2Icon :size="14" aria-hidden="true" />{{ t("settings.accounts.delete") }}
      </Button>
    </div>
  </li>
</template>
