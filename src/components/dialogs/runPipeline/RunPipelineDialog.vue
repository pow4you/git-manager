<script setup lang="ts">
// Box: start a pipeline on one of the forge's branches: on GitHub a workflow that can be started
// by hand (workflow_dispatch), on GitLab the project's pipeline. It runs on the branch as the
// forge has it.
import { PlayIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import Button from "@/components/ui/Button.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import FieldHint from "../shared/FieldHint.vue";
import { provideRunPipeline } from "./runPipeline";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"runPipeline"> }>();
const p = provideRunPipeline(props.request);
const forge = useForgeVM();
</script>

<template>
  <DialogShell :title="t('dialogs.runPipeline.title')" :busy="p.busy" :error="p.error" @close="p.close">
    <form id="run-pipeline-form" @submit.prevent="p.submit">
      <p class="text-muted">{{ t("dialogs.runPipeline.explained", { forge: forge.words.forge }) }}</p>
      <Skeleton v-if="!p.choices && !p.error" :label="t('dialogs.runPipeline.loading')" shape="fields" :n="p.gitlab ? 1 : 2" class="mb-13" />
      <template v-else>
        <DialogField v-if="!p.gitlab" :label="t('dialogs.runPipeline.workflow')">
          <DialogSelect v-if="p.choices?.workflows.length" v-model="p.workflow">
            <SelectOption v-for="w in p.choices.workflows" :key="w.file" :value="w.file">{{ w.name }}</SelectOption>
          </DialogSelect>
          <FieldHint v-if="p.noWorkflows" problem>{{ t("dialogs.runPipeline.noWorkflows") }}</FieldHint>
        </DialogField>
        <DialogField :label="t('dialogs.runPipeline.branch')">
          <DialogSelect v-if="p.choices?.branches.length" v-model="p.branch">
            <SelectOption v-for="b in p.choices.branches" :key="b" :value="b">{{ b }}</SelectOption>
          </DialogSelect>
          <FieldHint v-if="p.noBranches" problem>{{ t("dialogs.runPipeline.noBranches") }}</FieldHint>
        </DialogField>
      </template>
      <CommandLine>{{ p.command }}</CommandLine>
    </form>
    <template #footer>
      <CancelButton :busy="p.busy" @click="p.close" />
      <Button variant="primary" type="submit" form="run-pipeline-form" :disabled="p.busy || p.blocked"><PlayIcon :size="14" aria-hidden="true" />{{ t("dialogs.runPipeline.submit") }}</Button>
    </template>
  </DialogShell>
</template>
