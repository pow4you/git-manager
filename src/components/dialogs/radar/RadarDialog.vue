<script setup lang="ts">
// Box: the conflict radar: branches that change the same files as the checked-out one, the ones
// that would conflict first with their files. A prediction; nothing is merged.
import { onMounted, ref } from "vue";
import type { Radar } from "@/api";
import { errorText, relativeTime } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useRewriteVM } from "@/viewmodels/rewrite";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CommandLine from "../shared/CommandLine.vue";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"radar"> }>();
const found = ref<Radar | null>(null);
const error = ref<string | null>(null);
onMounted(async () => {
  try {
    found.value = await useRewriteVM().conflictRadar(useRepositoriesVM().current?.path ?? "");
  } catch (e) {
    error.value = errorText(e);
  }
});
const close = () => useDialogsStore().close(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.radar.title')" :error="error" :width="40" @close="close">
    <Skeleton v-if="!found && !error" :label="t('dialogs.radar.comparing')" shape="list" :n="4" />
    <template v-else-if="found">
      <p>
        {{ t(found.overlaps.length ? "dialogs.radar.summary" : "dialogs.radar.none", { branch: found.branch, compared: found.compared }, found.overlaps.length) }}
        <span v-if="found.leftOut" class="text-muted">{{ t("dialogs.radar.leftOut", found.leftOut) }}</span>
      </p>
      <ol v-if="found.overlaps.length" class="list-none m-0 p-0 border border-border rounded-8 overflow-hidden">
        <li v-for="o in found.overlaps" :key="`${o.remote}-${o.branch}`" class="[&+&]:border-t border-border py-5 px-8">
          <div class="flex gap-8 min-w-0">
            <span class="flex-1 min-w-0 truncate font-semibold" :title="o.branch">{{ o.branch }}</span>
            <span class="text-12 text-muted whitespace-nowrap">{{ t("dialogs.radar.by", { author: o.author, when: relativeTime(o.time) }) }}</span>
            <span class="text-12 whitespace-nowrap" :class="o.conflicts.length ? 'text-danger' : 'text-ok'">
              {{ o.conflicts.length ? t("dialogs.radar.conflicts", o.conflicts.length) : t("dialogs.radar.clean", o.shared) }}
            </span>
          </div>
          <ul v-if="o.conflicts.length" class="list-none m-0 p-0 max-h-[7rem] overflow-auto">
            <li v-for="f in o.conflicts" :key="f" class="font-mono text-12 text-muted truncate" :title="f">{{ f }}</li>
          </ul>
        </li>
      </ol>
      <CommandLine>git merge-tree HEAD &lt;branch&gt;</CommandLine>
    </template>
    <template #note>{{ t("dialogs.radar.note") }}</template>
    <template #footer><Button variant="primary" autofocus @click="close">{{ t("common.done") }}</Button></template>
  </DialogShell>
</template>
