<script setup lang="ts">
// Box: Accounts, in three parts: connecting an account, the connected ones, and who commits. The
// profile of an account just signed in to is checked right below its sign-in, any other at the end.
import { PlusIcon } from "@lucide/vue";
import { computed, onMounted } from "vue";
import { t } from "@/i18n";
import { useAccountsVM } from "@/viewmodels/accounts";
import Button from "@/components/ui/Button.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import AccountsHeading from "./AccountsHeading.vue";
import ConnectAccount from "./ConnectAccount.vue";
import CurrentIdentity from "./CurrentIdentity.vue";
import ProfileForm from "./ProfileForm.vue";
import ProfilesList from "./ProfilesList.vue";

const accounts = useAccountsVM();
onMounted(accounts.start);
const justSignedIn = computed(() => !!accounts.editing && !accounts.editing.id && accounts.fromSignIn);
</script>

<template>
  <section class="flex flex-col gap-21 pb-13">
    <div>
      <SectionTitle>{{ t("settings.sections.accounts") }}</SectionTitle>
      <p class="m-0 text-muted">{{ t("settings.accounts.intro") }}</p>
    </div>
    <ConnectAccount />
    <div v-if="accounts.info || accounts.error" role="status" class="whitespace-pre-wrap select-text">
      <p v-if="accounts.info" class="m-0">{{ accounts.info }}</p>
      <p v-if="accounts.error" class="m-0 text-danger">{{ accounts.error }}</p>
    </div>
    <ProfileForm v-if="justSignedIn" />
    <section>
      <AccountsHeading :title="t('settings.accounts.connected')" :text="t('settings.accounts.connectedIntro')" />
      <ProfilesList :profiles="accounts.connected">{{ t("settings.accounts.noneConnected") }}</ProfilesList>
    </section>
    <section data-springs>
      <AccountsHeading :title="t('settings.accounts.identity')" :text="t('settings.accounts.identityIntro')" />
      <CurrentIdentity />
      <ProfilesList v-if="accounts.identities.length" :profiles="accounts.identities" />
      <ProfileForm v-if="!justSignedIn && accounts.editing" />
      <Button v-else-if="!justSignedIn" data-springs :disabled="accounts.busy || accounts.signingIn" @click="accounts.startNew">
        <PlusIcon :size="14" aria-hidden="true" />
        {{ t("settings.accounts.addIdentity") }}
      </Button>
    </section>
  </section>
</template>
