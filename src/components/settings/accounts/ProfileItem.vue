<script setup lang="ts">
// Box: one profile: avatar; its label, commit name and email, and its account and host; in use
// (or Use for this repository, which makes the repository commit as it and push with its
// account), Edit (opens it in the form below) and Delete.
import { CheckIcon, PencilLineIcon, Trash2Icon } from "@lucide/vue";
import { computed } from "vue";
import type { Profile } from "@/api";
import { t } from "@/i18n";
import { useForgeStore } from "@/stores/forge";
import { useProfilesStore } from "@/stores/profiles";
import { useSettingsFormStore } from "@/stores/settingsForm";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import Button from "@/components/ui/Button.vue";

const props = defineProps<{ profile: Profile }>();
const forge = useForgeStore();
const form = useSettingsFormStore();
const profiles = useProfilesStore();
const inUse = computed(() => forge.identity?.profile === props.profile.id);
const WHO = "text-12 text-muted truncate";
</script>

<template>
  <li class="flex items-center gap-5 p-8 border-border [&+&]:border-t" :class="{ 'bg-bg-subtle': inUse }">
    <AvatarImg :login="profile.login || null" :host="profile.host" :label="profile.label" :size="1.75" />
    <div class="flex flex-col flex-1 min-w-0">
      <strong>{{ profile.label }}</strong>
      <span :class="WHO">{{ profile.name }} &lt;{{ profile.email }}&gt;</span>
      <span :class="WHO">{{
        profile.login ? t("settings.accounts.github", { login: profile.login, host: profile.host }) : t("settings.accounts.noGithub")
      }}</span>
    </div>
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
    <Button :disabled="profiles.busy" @click="profiles.edit(profile)"><PencilLineIcon :size="14" aria-hidden="true" />{{ t("settings.accounts.edit") }}</Button>
    <Button :disabled="profiles.busy" @click="profiles.remove(profile)"><Trash2Icon :size="14" aria-hidden="true" />{{ t("settings.accounts.delete") }}</Button>
  </li>
</template>
