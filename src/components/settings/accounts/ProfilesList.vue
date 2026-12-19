<script setup lang="ts">
// Box: the profiles, then adding one: Add GitHub account (signing in), or Add profile without
// signing in while no profile is open.
import { PlusIcon, UserPlusIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useProfilesStore } from "@/stores/profiles";
import Button from "@/components/ui/Button.vue";
import SubTitle from "../fields/SubTitle.vue";
import AddAccountForm from "./AddAccountForm.vue";
import ProfileItem from "./ProfileItem.vue";

const profiles = useProfilesStore();
</script>

<template>
  <section>
    <SubTitle>{{ t("settings.accounts.profiles") }}</SubTitle>
    <ul class="list-none mt-0 mx-0 mb-8 p-0 border border-border rounded-8">
      <ProfileItem v-for="p in profiles.profiles" :key="p.id" :profile="p" />
      <li v-if="!profiles.profiles.length" class="p-8 text-muted">{{ t("settings.accounts.none") }}</li>
    </ul>
    <div v-if="!profiles.showSignIn" class="flex gap-5">
      <Button
        :disabled="profiles.busy || profiles.signingIn"
        :title="t('settings.accounts.addAccountTitle')"
        @click="profiles.showSignIn = true"
      >
        <UserPlusIcon :size="14" aria-hidden="true" />
        {{ t("settings.accounts.addAccount") }}
      </Button>
      <Button v-if="!profiles.editing" :disabled="profiles.busy || profiles.signingIn" @click="profiles.startNew">
        <PlusIcon :size="14" aria-hidden="true" />
        {{ t("settings.accounts.addProfile") }}
      </Button>
    </div>
    <AddAccountForm v-else />
  </section>
</template>
