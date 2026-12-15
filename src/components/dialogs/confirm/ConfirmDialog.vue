<script setup lang="ts">
// Box: a yes-or-no question before an action: what happens, an optional warning, expected
// conflicts, the git command.
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import WarningNote from "../shared/WarningNote.vue";
import ConfirmLines from "./ConfirmLines.vue";

defineProps<{ request: DialogRequest<"confirm"> }>();
</script>

<template>
  <DialogShell :title="request.title" @close="request.resolve(false)">
    <p>{{ request.message }}</p>
    <ConfirmLines v-if="request.lines?.length" :lines="request.lines" />
    <WarningNote v-if="request.warning">{{ request.warning }}</WarningNote>
    <ConflictFiles v-if="request.conflicts?.files.length" v-bind="request.conflicts" />
    <CommandLine v-if="request.command">{{ request.command }}</CommandLine>
    <template #note>{{ request.note }}</template>
    <template #footer>
      <CancelButton @click="request.resolve(false)" />
      <button class="primary" :class="{ danger: request.danger }" autofocus @click="request.resolve(true)">
        {{ request.confirmLabel }}
      </button>
    </template>
  </DialogShell>
</template>
