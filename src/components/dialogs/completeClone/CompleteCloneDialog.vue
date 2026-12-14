<script setup lang="ts">
// Box: fetch what this clone lacks, one part at a time: more history, every file's contents, other
// folders, or every branch; with the git commands, progress and Stop.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import FolderPicker from "../shared/FolderPicker.vue";
import StopButton from "../shared/StopButton.vue";
import CloneProgressBar from "../clone/CloneProgressBar.vue";
import { provideCompleteClone } from "./completeClone";
import MoreHistoryChoices from "./MoreHistoryChoices.vue";

const props = defineProps<{ request: DialogRequest<"completeClone"> }>();
const c = provideCompleteClone(props.request);
</script>

<template>
  <DialogShell :title="t(`dialogs.completeClone.${c.action}.title`)" :busy="c.busy" :error="c.error" :width="34" @close="c.close">
    <p>{{ t(`dialogs.completeClone.${c.action}.explained`, { remote: c.remote, date: c.state?.shallowSince ?? "", branch: c.state?.singleBranch ?? "" }) }}</p>
    <MoreHistoryChoices v-if="c.action === 'history'" />
    <p v-else-if="c.action === 'files'" class="muted">{{ c.sizeText }}</p>
    <template v-else-if="c.action === 'folders'">
      <FolderPicker v-if="c.folders" v-model="c.picked" :folders="c.folders" :disabled="c.busy" />
      <p v-else class="muted">{{ t("dialogs.clone.folders.loading") }}</p>
    </template>
    <CloneProgressBar
      v-if="c.progress"
      :progress="c.progress"
      :phases="c.action === 'folders' ? ['receive', 'checkout'] : ['connect', 'receive', 'resolve']"
    />
    <CommandLine v-else>
      <span v-for="cmd in c.commands" :key="cmd" class="cmd">{{ cmd }}</span>
    </CommandLine>
    <template #footer>
      <StopButton v-if="c.busy" @click="c.stop" />
      <CancelButton v-else @click="c.close" />
      <button v-if="c.action === 'folders'" type="button" :disabled="c.busy || !c.folders" @click="c.run(null)">
        {{ t("dialogs.clone.folders.every") }}
      </button>
      <button type="button" class="primary" :disabled="c.busy || (c.action === 'folders' && !c.folders)" @click="c.run()">
        {{ t(`dialogs.completeClone.${c.action}.submit`) }}
      </button>
    </template>
  </DialogShell>
</template>

<style scoped>
.cmd {
  display: block;
}
</style>
