<script setup lang="ts">
// Box: fetch what this clone lacks, one part at a time: more history, every file's contents, other
// folders, or every branch; with the git commands, progress and Stop. More history is a year
// further back, 1,000 more commits, or all of it.
import { DownloadIcon, FoldersIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import FolderPicker from "../shared/FolderPicker.vue";
import StopButton from "../shared/StopButton.vue";
import CloneProgressBar from "../clone/CloneProgressBar.vue";
import { provideCompleteClone } from "./completeClone";

const props = defineProps<{ request: DialogRequest<"completeClone"> }>();
const c = provideCompleteClone(props.request);
</script>

<template>
  <DialogShell :title="t(`dialogs.completeClone.${c.action}.title`)" :busy="c.busy" :error="c.error" :width="34" @close="c.close">
    <p>{{ t(`dialogs.completeClone.${c.action}.explained`, { remote: c.remote, date: c.state?.shallowSince ?? "", branch: c.state?.singleBranch ?? "" }) }}</p>
    <div v-if="c.action === 'history'" class="flex flex-col gap-5 mb-8">
      <ChoiceLabel v-if="c.yearDate">
        <input v-model="c.more" type="radio" name="more" value="year" :disabled="c.busy" />{{ t("dialogs.completeClone.history.year", { date: c.yearDate }) }}
      </ChoiceLabel>
      <ChoiceLabel><input v-model="c.more" type="radio" name="more" value="commits" :disabled="c.busy" />{{ t("dialogs.completeClone.history.commits") }}</ChoiceLabel>
      <ChoiceLabel><input v-model="c.more" type="radio" name="more" value="all" :disabled="c.busy" />{{ t("dialogs.completeClone.history.all") }}</ChoiceLabel>
    </div>
    <p v-else-if="c.action === 'files'" class="text-muted">{{ c.sizeText }}</p>
    <template v-else-if="c.action === 'folders'">
      <FolderPicker v-if="c.folders" v-model="c.picked" :folders="c.folders" :disabled="c.busy" />
      <p v-else class="text-muted">{{ t("dialogs.clone.folders.loading") }}</p>
    </template>
    <CloneProgressBar
      v-if="c.progress"
      :progress="c.progress"
      :phases="c.action === 'folders' ? ['receive', 'checkout'] : ['connect', 'receive', 'resolve']"
    />
    <CommandLine v-else>
      <span v-for="cmd in c.commands" :key="cmd" class="block">{{ cmd }}</span>
    </CommandLine>
    <template #footer>
      <StopButton v-if="c.busy" @click="c.stop" />
      <CancelButton v-else @click="c.close" />
      <Button v-if="c.action === 'folders'" type="button" :disabled="c.busy || !c.folders" @click="c.run(null)">
        <FoldersIcon :size="14" aria-hidden="true" />
        {{ t("dialogs.clone.folders.every") }}
      </Button>
      <Button variant="primary" type="button" :disabled="c.busy || (c.action === 'folders' && !c.folders)" @click="c.run()">
        <DownloadIcon :size="14" aria-hidden="true" />
        {{ t(`dialogs.completeClone.${c.action}.submit`) }}
      </Button>
    </template>
  </DialogShell>
</template>
