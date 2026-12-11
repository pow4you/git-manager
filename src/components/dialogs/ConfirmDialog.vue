<script setup lang="ts">
// A yes-or-no question before an action: what happens, an optional warning, the git command.
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/DialogShell.vue";

defineProps<{ request: DialogRequest<"confirm"> }>();
const t = useT();
</script>

<template>
  <DialogShell :title="request.title" @close="request.resolve(false)">
    <p>{{ request.message }}</p>
    <p v-if="request.warning" class="warning">{{ request.warning }}</p>
    <p v-if="request.command" class="command">{{ request.command }}</p>
    <template #note>{{ request.note }}</template>
    <template #footer>
      <button @click="request.resolve(false)">{{ t("common.cancel") }}</button>
      <button class="primary" :class="{ danger: request.danger }" autofocus @click="request.resolve(true)">
        {{ request.confirmLabel }}
      </button>
    </template>
  </DialogShell>
</template>
