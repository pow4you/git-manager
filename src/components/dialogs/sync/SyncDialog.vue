<script setup lang="ts">
// Box: merge or rebase, for a pull whose branch and upstream have diverged, and for "Update from
// main". Expected conflicts come from `git merge-tree` before anything runs.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import BaseField from "./BaseField.vue";
import ConflictList from "./ConflictList.vue";
import SyncChoices from "./SyncChoices.vue";
import { provideSync } from "./sync";

const props = defineProps<{ request: DialogRequest<"sync"> }>();
const s = provideSync(props.request);
</script>

<template>
  <DialogShell :title="s.title" :error="s.error" :width="32.5" @close="s.close">
    <BaseField v-if="s.mode === 'update' && s.bases.length" />
    <p>{{ s.loading ? t("dialogs.sync.comparing") : s.summary }}</p>
    <ConflictList v-if="!s.loading && s.d.conflicts.length" />
    <SyncChoices v-if="!s.loading && s.d.behind" />
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <CancelButton @click="s.close" />
      <button :disabled="s.loading || !s.d.behind" @click="s.choose('rebase')">{{ t("dialogs.sync.rebase") }}</button>
      <button class="primary" :disabled="s.loading || !s.d.behind" @click="s.choose('merge')">{{ t("dialogs.sync.merge") }}</button>
    </template>
  </DialogShell>
</template>
