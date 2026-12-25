<script setup lang="ts">
// Box: what changed in the patches after a rebase, reshape or resplit: how many commits are the
// same, then every old commit with the new one it became. Only real changes unfold.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import Button from "@/components/ui/Button.vue";
import CommandLine from "../shared/CommandLine.vue";
import PatchRow from "./PatchRow.vue";
import { providePatches } from "./patches";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"patches"> }>();
const p = providePatches(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.patches.title')" :error="p.error" :width="47.5" @close="p.close">
    <template v-if="p.found" #head><p class="text-muted">{{ p.found.label }}</p></template>
    <Skeleton v-if="p.loading" :label="t('dialogs.patches.loading')" shape="list" :n="4" />
    <template v-else-if="p.found">
      <p>{{ p.summary }}</p>
      <ol class="list-none m-0 p-0 border border-border rounded-8 overflow-hidden">
        <PatchRow v-for="pair in p.pairs" :key="`${pair.old}-${pair.new}`" :pair="pair" />
      </ol>
      <CommandLine>git range-diff</CommandLine>
    </template>
    <template #note>{{ t("dialogs.patches.note") }}</template>
    <template #footer>
      <Button variant="primary" autofocus @click="p.close">{{ t("common.done") }}</Button>
    </template>
  </DialogShell>
</template>
