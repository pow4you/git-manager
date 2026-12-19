<script setup lang="ts">
// Box: a new local repository: git init -b main, optional .gitignore (a template from GitHub) and
// README, a first commit with a profile or the global git identity. The name shows the full path
// it gets, or why it cannot be used.
import { FolderPlusIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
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
import FolderField from "../shared/FolderField.vue";
import { provideNewRepo } from "./newRepo";

const props = defineProps<{ request: DialogRequest<"newRepo"> }>();
const r = provideNewRepo(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.newRepo.title')" :busy="r.busy" :error="r.error" :width="32.5" @close="r.close">
    <form id="new-repo-form" @submit.prevent="r.submit">
      <FolderField
        v-model="r.parent"
        :label="t('dialogs.newRepo.createIn')"
        :picker-title="t('dialogs.newRepo.pickerTitle')"
        :disabled="r.busy"
      />
      <DialogField :label="t('dialogs.newRepo.name')">
        <DialogInput v-model="r.name" autofocus spellcheck="false" placeholder="my-project" :disabled="r.busy" />
        <FieldHint v-if="r.nameProblem" problem>{{ r.nameProblem }}</FieldHint>
        <FieldHint v-else-if="r.name.trim()" class="font-mono [overflow-wrap:anywhere]">{{ r.target }}</FieldHint>
      </DialogField>
      <DialogField :label="t('dialogs.newRepo.gitignore')">
        <DialogSelect v-model="r.gitignore" :disabled="r.busy || !r.templates.length">
          <SelectOption value="">{{ t("dialogs.newRepo.none") }}</SelectOption>
          <SelectOption v-for="tpl in r.templates" :key="tpl" :value="tpl">{{ tpl }}</SelectOption>
        </DialogSelect>
        <FieldHint v-if="r.templateError">{{ t("dialogs.newRepo.templatesFailed", { error: r.templateError }) }}</FieldHint>
      </DialogField>
      <DialogCheck v-model="r.readme" :disabled="r.busy">{{ t("dialogs.newRepo.readme") }}</DialogCheck>
      <DialogField class="mt-8" :label="t('dialogs.newRepo.commitAs')">
        <DialogSelect v-model="r.profile" :disabled="r.busy">
          <SelectOption value="">{{ t("dialogs.newRepo.globalIdentity") }}</SelectOption>
          <SelectOption v-for="p in r.profiles" :key="p.id" :value="p.id">{{ p.label }}: {{ p.name }} &lt;{{ p.email }}&gt;</SelectOption>
        </DialogSelect>
      </DialogField>
      <CommandLine>
        git init -b main{{ r.chosen ? `, profile ${r.chosen.label}` : "" }}{{ r.gitignore ? `, .gitignore (${r.gitignore})` : ""
        }}{{ r.readme ? ", README.md" : "" }}, git commit -m "Initial commit"
      </CommandLine>
    </form>
    <template #note>{{ t("dialogs.newRepo.note") }}</template>
    <template #footer>
      <CancelButton :busy="r.busy" @click="r.close" />
      <Button variant="primary" type="submit" form="new-repo-form" :disabled="!r.canSubmit">
        <FolderPlusIcon :size="14" aria-hidden="true" />
        {{ r.busy ? t("dialogs.newRepo.creating") : t("dialogs.newRepo.create") }}
      </Button>
    </template>
  </DialogShell>
</template>
