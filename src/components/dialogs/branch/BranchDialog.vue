<script setup lang="ts">
// Box: a new branch, or a new name for one: the name (selected on open and when a name is
// suggested, with what git says is wrong with it), and for a new branch where it starts (the
// picked commit, the current branch or another one), its parent (grouped under, or none) and
// whether to switch to it, and what that keeps. Submit renames, or creates (and switches to) it.
import { GitBranchPlusIcon, TextCursorInputIcon } from "@lucide/vue";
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
import { provideBranch } from "./branch";
import { useBranchesVM } from "@/viewmodels/branches";

const props = defineProps<{ request: DialogRequest<"branch"> }>();
const b = provideBranch(props.request);
const branches = useBranchesVM();
</script>

<template>
  <DialogShell
    :title="b.mode === 'rename' ? t('dialogs.branch.titleRename', { branch: b.from }) : t('dialogs.branch.titleNew')"
    :busy="b.busy"
    :error="b.error"
    @close="b.close"
  >
    <form id="branch-form" @submit.prevent="b.submit">
      <DialogField :label="t('dialogs.branch.name')">
        <DialogInput v-model="b.name" autoselect spellcheck="false" autocomplete="off" :disabled="b.busy" />
        <FieldHint v-if="b.problem" problem>{{ b.problem }}</FieldHint>
      </DialogField>
      <template v-if="b.mode === 'create'">
        <DialogField :label="t('dialogs.branch.startFrom')">
          <DialogSelect v-model="b.start" :disabled="b.busy">
            <SelectOption v-if="b.isCommit" :value="b.start">{{ t("dialogs.branch.commit", { label: b.commitLabel }) }}</SelectOption>
            <SelectOption v-for="s in b.startOptions" :key="s" :value="s">
              {{ s === b.current ? t("dialogs.branch.currentBranch", { branch: s }) : s }}
            </SelectOption>
          </DialogSelect>
        </DialogField>
        <DialogField v-if="branches.localBranches.length" :label="t('dialogs.branch.parent')">
          <DialogSelect v-model="b.parent" :disabled="b.busy" :title="t('dialogs.branch.parentTitle')">
            <SelectOption value="">{{ t("dialogs.branch.noParent") }}</SelectOption>
            <SelectOption v-for="p in branches.localBranches" :key="p" :value="p">{{ p }}</SelectOption>
          </DialogSelect>
        </DialogField>
        <DialogCheck v-model="b.switchTo" :disabled="b.busy">
          {{ t("dialogs.branch.switchTo") }}
          <FieldHint>{{ t("dialogs.branch.switchHint") }}</FieldHint>
        </DialogCheck>
      </template>
      <CommandLine>{{ b.command }}</CommandLine>
    </form>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <CancelButton :busy="b.busy" @click="b.close" />
      <Button variant="primary" type="submit" form="branch-form" :disabled="!b.canSubmit">
        <component :is="b.mode === 'rename' ? TextCursorInputIcon : GitBranchPlusIcon" :size="14" aria-hidden="true" />
        {{
          b.mode === "rename"
            ? t("dialogs.branch.rename")
            : b.switchTo
              ? t("dialogs.branch.createAndSwitch")
              : t("dialogs.branch.create")
        }}
      </Button>
    </template>
  </DialogShell>
</template>
