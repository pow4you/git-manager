<script setup lang="ts">
// Box: clone a repository: from a GitHub or GitLab account (needs a signed-in account) or a URL
// (with the account to sign in with), into which folder (with its full path), with options for
// big repositories, then progress; for picked folders, then the folders step, which checks out
// every folder or the picked ones.
import { CloudDownloadIcon, FolderCheckIcon, FoldersIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import FieldHint from "../shared/FieldHint.vue";
import FolderField from "../shared/FolderField.vue";
import StopButton from "../shared/StopButton.vue";
import { provideClone } from "./clone";
import CloneOptions from "./CloneOptions.vue";
import CloneProgressBar from "./CloneProgressBar.vue";
import FoldersStep from "./FoldersStep.vue";
import ForgePicker from "./ForgePicker.vue";

const props = defineProps<{ request: DialogRequest<"clone"> }>();
const c = provideClone(props.request);
</script>

<template>
  <DialogShell
    :title="c.step === 'folders' ? t('dialogs.clone.folders.title') : t('dialogs.clone.title')"
    :busy="c.busy"
    :error="c.error"
    :width="37.5"
    @close="c.close"
  >
    <form v-if="c.step === 'source'" id="clone-form" @submit.prevent="c.submit">
      <!-- Without an account there is nothing to pick from: the URL is the only way. -->
      <div v-if="c.accounts.length" class="flex gap-5 mb-8" role="tablist">
        <Button
          variant="tab"
          type="button"
          role="tab"
          :active="c.tab === 'github'"
          :aria-selected="c.tab === 'github'"
          :disabled="c.busy"
          @click="c.tab = 'github'"
        >
          {{ t("dialogs.clone.fromGithub") }}
        </Button>
        <Button
          variant="tab"
          type="button"
          role="tab"
          :active="c.tab === 'url'"
          :aria-selected="c.tab === 'url'"
          :disabled="c.busy"
          @click="c.tab = 'url'"
        >
          {{ t("dialogs.clone.url") }}
        </Button>
      </div>
      <ForgePicker v-if="c.tab === 'github'" />
      <template v-else>
        <DialogField :label="t('dialogs.clone.repoUrl')">
          <DialogInput v-model="c.url" placeholder="https://github.com/owner/name" spellcheck="false" :disabled="c.busy" />
          <FieldHint v-if="c.cloneUrl !== c.url.trim()" class="[overflow-wrap:anywhere]">
            {{ t("dialogs.clone.resolved", { url: c.cloneUrl }) }}
          </FieldHint>
        </DialogField>
        <DialogField v-if="c.accounts.length" :label="t('dialogs.clone.signInAs')">
          <DialogSelect v-model="c.login" :disabled="c.busy">
            <SelectOption value="">{{ t("dialogs.clone.anyAccount") }}</SelectOption>
            <SelectOption v-for="a in c.accounts" :key="a" :value="a">{{ a }}</SelectOption>
          </DialogSelect>
        </DialogField>
      </template>
      <FolderField
        v-model="c.parent"
        :label="t('dialogs.clone.cloneInto')"
        :picker-title="t('dialogs.clone.pickerTitle')"
        :disabled="c.busy"
        :problem="c.parentProblem"
      />
      <DialogField :label="t('dialogs.clone.folderName')">
        <DialogInput v-model="c.folder" spellcheck="false" :disabled="c.busy" />
        <FieldHint v-if="c.folder.trim()" class="font-mono [overflow-wrap:anywhere]">{{ c.target }}</FieldHint>
      </DialogField>
      <CloneOptions />
      <CloneProgressBar v-if="c.progress" :progress="c.progress" />
      <CommandLine v-else-if="c.command">{{ c.command }}</CommandLine>
    </form>
    <FoldersStep v-else />
    <template #note>{{ c.step === "folders" ? t("dialogs.clone.folders.note") : t("dialogs.clone.note") }}</template>
    <template #footer>
      <StopButton v-if="c.busy" @click="c.stop" />
      <CancelButton v-else-if="c.step === 'source'" @click="c.close" />
      <Button v-if="c.step === 'source'" variant="primary" type="submit" form="clone-form" :disabled="c.busy || !c.source || !c.folder.trim()">
        <CloudDownloadIcon :size="14" aria-hidden="true" />
        {{ c.busy ? t("dialogs.clone.cloning") : t("dialogs.clone.clone") }}
      </Button>
      <template v-else>
        <Button type="button" :disabled="c.busy || !c.folders" @click="c.checkOut(null)"><FoldersIcon :size="14" aria-hidden="true" />{{ t("dialogs.clone.folders.every") }}</Button>
        <Button variant="primary" type="button" :disabled="c.busy || !c.folders" @click="c.checkOut(c.picked)">
          <FolderCheckIcon :size="14" aria-hidden="true" />
          {{ c.picked.length ? t("dialogs.clone.folders.checkOut", c.picked.length) : t("dialogs.clone.folders.topOnly") }}
        </Button>
      </template>
    </template>
  </DialogShell>
</template>
