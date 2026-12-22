<script setup lang="ts">
// Box: publish a local repository: create it on GitHub or GitLab, add it as a remote, push the
// current branch. The form first (the account, with its avatar; owner, name, description, visibility),
// then the confirmation: what will be created, visibility first (in red when public), and what
// happens after. Submit continues to the confirmation, then creates the repository.
import { ArrowLeftIcon, GlobeIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import FieldHint from "../shared/FieldHint.vue";
import WarningNote from "../shared/WarningNote.vue";
import { providePublish } from "./publish";

const props = defineProps<{ request: DialogRequest<"publish"> }>();
const p = providePublish(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.publish.title')" :busy="p.busy" :error="p.error" :width="32.5" @close="p.close">
    <form id="publish-form" @submit.prevent="p.submit">
      <template v-if="!p.confirming">
        <DialogField :label="t('dialogs.publish.account')">
          <span class="flex items-center gap-8">
            <AvatarImg :login="p.account?.login" :host="p.account?.host" :size="1.25" />
            <DialogSelect v-model="p.key" class="flex-1" :disabled="p.busy || !p.accounts.length">
              <SelectOption v-for="a in p.accounts" :key="a.key" :value="a.key">{{ t("dialogs.publish.accountOn", { ...a }) }}</SelectOption>
            </DialogSelect>
          </span>
        </DialogField>
        <DialogField :label="t('dialogs.publish.owner')">
          <DialogSelect v-model="p.owner" :disabled="p.busy || !p.info">
            <SelectOption v-for="o in p.info?.owners ?? []" :key="o" :value="o">
              {{ o === p.account?.login ? t("dialogs.publish.you", { owner: o }) : o }}
            </SelectOption>
          </DialogSelect>
        </DialogField>
        <DialogField :label="t('dialogs.publish.name')">
          <DialogInput v-model="p.name" spellcheck="false" :disabled="p.busy || !p.info" />
          <FieldHint v-if="p.nameProblem" problem>{{ p.nameProblem }}</FieldHint>
        </DialogField>
        <DialogField :label="t('dialogs.publish.description')">
          <DialogInput v-model="p.description" :disabled="p.busy || !p.info" />
        </DialogField>
        <DialogCheck v-model="p.isPrivate" :disabled="p.busy || !p.info">{{ t("dialogs.publish.private") }}</DialogCheck>
      </template>
      <template v-else>
        <i18n-t v-if="p.isPrivate" keypath="dialogs.publish.confirmPrivate" tag="p">
          <template #visibility><strong>{{ t("dialogs.publish.visibilityPrivate") }}</strong></template>
          <template #name><strong>{{ p.full }}</strong></template>
        </i18n-t>
        <WarningNote v-else>
          <i18n-t keypath="dialogs.publish.confirmPublic" tag="p">
            <template #visibility><strong>{{ t("dialogs.publish.visibilityPublic") }}</strong></template>
            <template #name><strong>{{ p.full }}</strong></template>
          </i18n-t>
        </WarningNote>
        <p>{{ t("dialogs.publish.then", { remote: p.info?.remote ?? "", branch: p.info?.branch ?? "" }) }}</p>
      </template>
      <CommandLine v-if="p.info && p.account">
        {{ p.apiCall }}, git remote add {{ p.info.remote }}, git config --local credential.https://{{ p.account.host }}.username
        {{ p.account.login }}, git push --set-upstream {{ p.info.remote }}
        {{ p.info.branch }}
      </CommandLine>
    </form>
    <template #footer>
      <Button v-if="p.confirming" type="button" :disabled="p.busy" @click="p.confirming = false">
        <ArrowLeftIcon :size="14" aria-hidden="true" />
        {{ t("dialogs.publish.back") }}
      </Button>
      <CancelButton v-else :busy="p.busy" @click="p.close" />
      <Button variant="primary" type="submit" form="publish-form" :disabled="!p.ready || p.busy">
        <GlobeIcon :size="14" aria-hidden="true" />
        {{
          p.busy
            ? t("dialogs.publish.publishing")
            : p.confirming
              ? t(p.isPrivate ? "dialogs.publish.createPrivate" : "dialogs.publish.createPublic")
              : t("dialogs.publish.continue")
        }}
      </Button>
    </template>
  </DialogShell>
</template>
