<script setup lang="ts">
// Box: Clean: one line for each kind of thing the repository no longer needs, with what is sure to
// be done with picked already; the commands, folded away; one button. Afterwards what happened to each,
// with Restore for branches. The days after which something is old are in Settings.
import { BrushCleaningIcon, CheckIcon, Undo2Icon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import Skeleton from "@/components/ui/Skeleton.vue";
import CancelButton from "../shared/CancelButton.vue";
import CleanGroup from "./CleanGroup.vue";
import CleanList from "./CleanList.vue";
import { provideCleanup } from "./cleanup";

const props = defineProps<{ request: DialogRequest<"cleanup"> }>();
const c = provideCleanup(props.request);
</script>

<template>
  <DialogShell :title="t(c.outcomes ? 'dialogs.cleanup.result' : 'dialogs.cleanup.title')" :label="t('dialogs.cleanup.title')" :busy="c.busy" :error="c.error" :width="34" @close="c.close">
    <template v-if="c.outcomes">
      <CleanList>
        <li v-for="o in c.outcomes" :key="o.key">
          <span class="flex-1 min-w-0 truncate" :title="o.name">{{ o.name }}</span>
          <span class="text-12 max-w-[55%]" :class="o.ok && !o.restoreError ? 'truncate text-muted' : 'overflow-hidden whitespace-pre-wrap text-danger'">{{ o.restored ?? o.restoreError ?? o.message }}</span>
          <Button v-if="o.ok && o.target && !o.restored" :disabled="c.busy" @click="c.restore(o)">
            <Undo2Icon :size="14" aria-hidden="true" />{{ t("dialogs.cleanup.restore") }}
          </Button>
        </li>
      </CleanList>
      <p class="mt-8 mb-0 text-12 text-muted">{{ t("dialogs.cleanup.restoreExplained") }}</p>
    </template>
    <Skeleton v-else-if="c.loading" :label="t('dialogs.cleanup.looking')" shape="list" :n="4" />
    <p v-else-if="!c.groups.length" class="text-muted">{{ t("dialogs.cleanup.nothing") }}</p>
    <template v-else>
      <p class="text-muted">{{ t("dialogs.cleanup.explained") }}</p>
      <ul class="list-none m-0 p-0 border border-border rounded-8 overflow-hidden"><CleanGroup v-for="g in c.groups" :key="g.id" :group="g" /></ul>
      <p v-if="c.remoteCount" class="mt-8 mb-0 text-12 text-muted">{{ t("dialogs.cleanup.remoteWarning") }}</p>
      <details v-if="c.commands.length" class="mt-8">
        <summary class="text-12 text-muted">{{ t("dialogs.cleanup.commands") }}</summary>
        <pre class="mt-5 mb-0 p-8 max-h-[13rem] overflow-auto bg-bg-subtle border border-border rounded-8 font-mono text-12 whitespace-pre-wrap select-text">{{ c.commands.join("\n") }}</pre>
      </details>
    </template>
    <template #note>
      <Button v-if="!c.outcomes" variant="link" class="text-12" :disabled="c.busy" :title="t('dialogs.cleanup.daysTitle')" @click="c.openSettings">{{ t("dialogs.cleanup.days", { days: c.staleDays }) }}</Button>
    </template>
    <template #footer>
      <Button v-if="c.outcomes" variant="primary" :disabled="c.busy" @click="c.close"><CheckIcon :size="14" aria-hidden="true" />{{ t("common.done") }}</Button>
      <template v-else>
        <CancelButton :busy="c.busy" @click="c.close" />
        <Button variant="primary" :disabled="c.busy || !c.chosen.length" @click="c.run">
          <BrushCleaningIcon :size="14" aria-hidden="true" />{{ t(c.busy ? "dialogs.cleanup.cleaning" : "dialogs.cleanup.clean") }}
        </Button>
      </template>
    </template>
  </DialogShell>
</template>
