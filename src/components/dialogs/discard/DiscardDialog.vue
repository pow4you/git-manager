<script setup lang="ts">
// Box: what discarding would do, file by file, before it does: tracked files that go back to the
// last commit, untracked files that are deleted (called out, since git has no copy of them), and
// folders that stay. The Archive keeps what is discarded.
import { Trash2Icon } from "@lucide/vue";
import { computed, onMounted, ref } from "vue";
import type { DiscardPreview, FileStatus } from "@/api";
import { errorText } from "@/format";
import { statusTitle, workTreeLetter } from "@/fileStatus";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useAppVM } from "@/viewmodels/app";
import { useChangesVM } from "@/viewmodels/changes";
import LineCounts from "@/components/files/row/LineCounts.vue";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import WarningNote from "../shared/WarningNote.vue";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"discard"> }>();
const found = ref<DiscardPreview | null>(null);
const error = ref<string | null>(null);
onMounted(async () => {
  try {
    found.value = await useChangesVM().discardPreview(props.request.paths);
  } catch (e) {
    error.value = errorText(e);
  }
});
/** What goes is exactly what is listed, also when files change while the dialog is open. */
const paths = computed(() => [...(found.value?.tracked ?? []), ...(found.value?.untracked ?? [])].map((f) => f.path));
const days = computed(() => useAppVM().values.archiveDays);
const name = (f: FileStatus) => (f.oldPath ? `${f.oldPath} -> ${f.path}` : f.path);

const close = () => useDialogsStore().close(props.request);
function discard() {
  close();
  useChangesVM().discard([...new Set(paths.value)]);
}
const LIST = "list-none m-0 mb-13 py-3 px-8 max-h-[11rem] overflow-auto border border-border rounded-8";
</script>

<template>
  <DialogShell :title="t('dialogs.discard.title')" :error="error" :width="35" @close="close">
    <Skeleton v-if="!found && !error" :label="t('dialogs.discard.reading')" shape="list" :n="4" />
    <template v-else-if="found">
      <p v-if="!paths.length">{{ t("dialogs.discard.nothing") }}</p>
      <template v-if="found.tracked.length">
        <p>{{ t("dialogs.discard.tracked", found.tracked.length) }}</p>
        <ul :class="LIST">
          <li v-for="f in found.tracked" :key="f.path" class="flex gap-8 min-w-0">
            <span class="w-13 font-mono text-12 text-muted" :title="statusTitle(workTreeLetter(f))">{{ workTreeLetter(f) }}</span>
            <span class="flex-1 min-w-0 truncate font-mono text-12" :title="name(f)">{{ name(f) }}</span>
            <LineCounts :lines="f.lines" />
          </li>
        </ul>
      </template>
      <template v-if="found.untracked.length">
        <WarningNote>{{ t("dialogs.discard.untracked", found.untracked.length) }}</WarningNote>
        <ul :class="LIST">
          <li v-for="f in found.untracked" :key="f.path" class="flex gap-8 min-w-0">
            <span class="flex-1 min-w-0 truncate font-mono text-12" :title="f.path">{{ f.path }}</span>
            <LineCounts :lines="f.lines" />
          </li>
        </ul>
      </template>
      <p v-if="found.kept.length" class="text-muted">{{ t("dialogs.discard.kept", { names: found.kept.join(", ") }, found.kept.length) }}</p>
      <CommandLine v-if="paths.length">git stash push{{ found.untracked.length ? " --include-untracked" : "" }} -- {{ t("dialogs.discard.files") }}</CommandLine>
    </template>
    <template #note>{{ days ? t("dialogs.discard.note", days) : t("dialogs.discard.noteForever") }}</template>
    <template #footer>
      <CancelButton @click="close" />
      <Button variant="danger" :disabled="!paths.length" @click="discard"><Trash2Icon :size="14" aria-hidden="true" />{{ t("dialogs.discard.discard", paths.length) }}</Button>
    </template>
  </DialogShell>
</template>
