<script setup lang="ts">
// Box: a yes-or-no question before an action: what happens, lines in a small scrolling box (such
// as the changes that removing a worktree would throw away), an optional warning, expected
// conflicts, the git command; optionally a second way forward next to the confirm button.
import { CheckIcon } from "@lucide/vue";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import WarningNote from "../shared/WarningNote.vue";

defineProps<{ request: DialogRequest<"confirm"> }>();
</script>

<template>
  <DialogShell :title="request.title" @close="request.resolve(false)">
    <p>{{ request.message }}</p>
    <pre
      v-if="request.lines?.length"
      class="lines max-h-[10rem] overflow-auto mt-0 mx-0 mb-8 py-5 px-8 border border-border rounded-8 font-mono text-10 whitespace-pre"
      >{{ request.lines.join("\n") }}</pre
    >
    <WarningNote v-if="request.warning">{{ request.warning }}</WarningNote>
    <ConflictFiles v-if="request.conflicts?.files.length" v-bind="request.conflicts" />
    <CommandLine v-if="request.command">{{ request.command }}</CommandLine>
    <template #note>{{ request.note }}</template>
    <template #footer>
      <CancelButton @click="request.resolve(false)" />
      <Button v-if="request.other" @click="request.resolve('other')"><component :is="request.otherIcon" v-if="request.otherIcon" :size="14" aria-hidden="true" />{{ request.other }}</Button>
      <Button :variant="request.danger ? 'danger' : 'primary'" autofocus @click="request.resolve(true)">
        <CheckIcon :size="14" aria-hidden="true" />
        {{ request.confirmLabel }}
      </Button>
    </template>
  </DialogShell>
</template>
