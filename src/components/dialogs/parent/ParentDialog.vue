<script setup lang="ts">
// Box: put a branch under a parent branch (any local branch that is not under this one), or back
// at the top. No commits move.
import { CheckIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { provideParent } from "./parent";

const props = defineProps<{ request: DialogRequest<"parent"> }>();
const p = provideParent(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.parent.title', { branch: p.branch })" :busy="p.busy" :error="p.error" @close="p.close">
    <DialogField :label="t('dialogs.parent.parent')">
      <DialogSelect v-model="p.parent" :disabled="p.busy">
        <SelectOption value="">{{ t("dialogs.parent.none") }}</SelectOption>
        <SelectOption v-for="b in p.options" :key="b" :value="b">{{ b }}</SelectOption>
      </DialogSelect>
    </DialogField>
    <p class="text-muted">{{ t("dialogs.parent.explained", { branch: p.branch }) }}</p>
    <CommandLine>git config branch.{{ p.branch }}.gm-parent {{ p.parent || "--unset" }}</CommandLine>
    <template #footer>
      <CancelButton :busy="p.busy" @click="p.close" />
      <Button variant="primary" :disabled="p.busy || p.parent === p.current" @click="p.submit"><CheckIcon :size="14" aria-hidden="true" />{{ t("common.save") }}</Button>
    </template>
  </DialogShell>
</template>
