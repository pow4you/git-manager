<script setup lang="ts">
// Box: the recorded conflict resolutions of the repository, newest first: the file, when it was
// recorded, and Delete; a row unfolds to the conflict and what it was resolved to.
import { Trash2Icon } from "@lucide/vue";
import { onMounted, ref } from "vue";
import type { Recording } from "@/api";
import { formatDate, relativeTime } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useRewriteVM } from "@/viewmodels/rewrite";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import { dialogTask } from "../shared/dialogContext";

const props = defineProps<{ request: DialogRequest<"recordings"> }>();
const repo = useRepositoriesVM().current?.path ?? "";
const rewrite = useRewriteVM();
const found = ref<Recording[] | null>(null);
const open = ref<string | null>(null);
const { busy, error, run } = dialogTask();
const load = async () => {
  found.value = await rewrite.recordings.list(repo);
};
onMounted(() => run(load));

/** Asks first: a deleted recording cannot be brought back. */
async function forget(list: Recording[]) {
  const ok = await useDialogsStore().confirm({
    title: t("dialogs.recordings.deleteTitle", list.length),
    message: t("dialogs.recordings.deleteMessage"),
    confirmLabel: t("dialogs.recordings.delete"),
    danger: true,
  });
  if (!ok) return;
  await run(async () => {
    await rewrite.recordings.forget(repo, list.map((r) => r.id));
    await load();
  });
}

const close = () => useDialogsStore().close(props.request);
const lineColor = (l: string) => (l.startsWith("+") ? "bg-diff-add" : l.startsWith("-") ? "bg-diff-del" : "text-muted");
</script>

<template>
  <DialogShell :title="t('dialogs.recordings.title')" :error="error" :busy="busy" :width="47.5" @close="close">
    <p class="text-muted">{{ t("dialogs.recordings.intro") }}</p>
    <p v-if="found && !found.length">{{ t("dialogs.recordings.none") }}</p>
    <ol v-else-if="found" class="list-none m-0 p-0 border border-border rounded-8 overflow-hidden">
      <li v-for="r in found" :key="r.id" class="[&+&]:border-t border-border">
        <div class="flex items-center gap-8 pr-8">
          <Button
            variant="quiet"
            type="button"
            class="flex flex-1 items-center justify-start gap-8 min-w-0 h-auto py-5 px-8 text-left font-normal rounded-none"
            :aria-expanded="open === r.id"
            @click="open = open === r.id ? null : r.id"
          >
            <FoldChevron :open="open === r.id" />
            <span class="flex-1 min-w-0 truncate" :class="{ 'text-muted': !r.path }" :title="r.path ?? undefined">{{ r.path ?? t("dialogs.recordings.unknown") }}</span>
            <span class="text-12 text-muted whitespace-nowrap" :title="formatDate(r.recorded)">{{ relativeTime(r.recorded) }}</span>
          </Button>
          <Button variant="quiet" icon :disabled="busy" :title="t('dialogs.recordings.delete')" :aria-label="t('dialogs.recordings.deleteOne', { file: r.path ?? t('dialogs.recordings.unknown') })" @click="forget([r])">
            <Trash2Icon :size="14" aria-hidden="true" />
          </Button>
        </div>
        <div v-if="open === r.id" class="max-h-[18rem] overflow-auto py-5 border-t border-border font-mono text-12 select-text">
          <div class="w-max min-w-full">
            <div v-for="(l, i) in r.diff" :key="i" class="px-8 whitespace-pre" :class="lineColor(l)">{{ l || " " }}</div>
          </div>
          <p v-if="r.more" class="m-0 px-8 text-muted">{{ t("dialogs.recordings.more", r.more) }}</p>
        </div>
      </li>
    </ol>
    <template #note>{{ t("dialogs.recordings.note") }}</template>
    <template #footer>
      <Button v-if="found?.length" variant="danger" :disabled="busy" @click="forget(found)">{{ t("dialogs.recordings.deleteAll") }}</Button>
      <Button variant="primary" autofocus :disabled="busy" @click="close">{{ t("common.done") }}</Button>
    </template>
  </DialogShell>
</template>
