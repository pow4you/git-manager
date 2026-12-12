<script setup lang="ts">
// Box: put a branch under a parent branch (or back at the top). No commits move.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import ParentField from "./ParentField.vue";
import { provideParent } from "./parent";

const props = defineProps<{ request: DialogRequest<"parent"> }>();
const p = provideParent(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.parent.title', { branch: p.branch })" :busy="p.busy" :error="p.error" @close="p.close">
    <ParentField />
    <p class="muted">{{ t("dialogs.parent.explained", { branch: p.branch }) }}</p>
    <CommandLine>git config branch.{{ p.branch }}.gm-parent {{ p.parent || "--unset" }}</CommandLine>
    <template #footer>
      <CancelButton :busy="p.busy" @click="p.close" />
      <button class="primary" :disabled="p.busy || p.parent === p.current" @click="p.submit">{{ t("common.save") }}</button>
    </template>
  </DialogShell>
</template>
