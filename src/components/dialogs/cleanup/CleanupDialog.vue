<script setup lang="ts">
// Box: clean up branches: which are offered (merged into the base or their parent branch, or stale after so many days,
// with a link to change the days in Settings), then the choice, local and remote, and the
// commands for the chosen ones (with a warning when some are remote). After deleting, what
// happened to each branch, what git said, with Restore, and how restoring works.
import { CheckIcon, Trash2Icon, Undo2Icon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import BranchList from "./BranchList.vue";
import CandidateSection from "./CandidateSection.vue";
import { provideCleanup, targetKey, targetLabel } from "./cleanup";
import ListHead from "./ListHead.vue";

const props = defineProps<{ request: DialogRequest<"cleanup"> }>();
const c = provideCleanup(props.request);
</script>

<template>
  <DialogFrame :label="t('dialogs.cleanup.title')" :busy="c.busy" :width="40" :vw="92" :vh="86" @close="c.close">
    <DialogHeader class="pb-8" :title="t('dialogs.cleanup.title')">
      <i18n-t keypath="dialogs.cleanup.explained" tag="p" class="text-muted">
        <template #base><strong>{{ c.mergedInto ?? t("dialogs.cleanup.defaultBranch") }}</strong></template>
        <template #days>{{ c.staleDays }}</template>
        <template #settings>
          <Button variant="link" :disabled="c.busy" @click="c.openSettings">{{ t("dialogs.cleanup.changeInSettings") }}</Button>
        </template>
      </i18n-t>
    </DialogHeader>
    <div class="flex-1 overflow-auto pt-5 px-21 pb-13">
      <template v-if="c.outcomes">
        <ListHead :title="t('dialogs.cleanup.result')" />
        <BranchList>
          <li v-for="o in c.outcomes ?? []" :key="targetKey(o.target)">
            <span class="flex-1 min-w-0 truncate">{{ targetLabel(o.target) }}</span>
            <span
              class="text-12 max-w-[55%]"
              :class="o.ok ? 'truncate text-muted' : 'overflow-hidden text-ellipsis whitespace-pre-wrap text-danger'"
              >{{ o.restored ?? o.restoreError ?? o.message }}</span
            >
            <Button v-if="o.ok && !o.restored" :disabled="c.busy" @click="c.restore(o)">
              <Undo2Icon :size="14" aria-hidden="true" />
              {{ t("dialogs.cleanup.restore") }}
            </Button>
          </li>
        </BranchList>
        <p class="text-12 text-muted">{{ t("dialogs.cleanup.restoreExplained") }}</p>
      </template>
      <div v-else-if="c.loading" class="text-muted">{{ t("dialogs.cleanup.looking") }}</div>
      <template v-else>
        <div v-if="c.candidates.length === 0" class="text-muted">{{ t("dialogs.cleanup.nothing") }}</div>
        <CandidateSection v-if="c.local.length" :title="t('dialogs.cleanup.local')" :list="c.local" />
        <CandidateSection v-if="c.remote.length" :title="t('dialogs.cleanup.remote')" :list="c.remote" />
        <section v-if="c.commands.length">
          <ListHead :title="t('dialogs.cleanup.willRun')" />
          <pre class="m-0 p-8 bg-bg-subtle border border-border rounded-8 font-mono text-12 whitespace-pre-wrap select-text">{{ c.commands.join("\n") }}</pre>
          <p v-if="c.remoteCount" class="text-12 text-muted">{{ t("dialogs.cleanup.remoteWarning") }}</p>
        </section>
      </template>
    </div>
    <DialogError :error="c.error" />
    <DialogFooter>
      <Button v-if="c.outcomes" variant="primary" :disabled="c.busy" @click="c.close"><CheckIcon :size="14" aria-hidden="true" />{{ t("common.done") }}</Button>
      <template v-else>
        <CancelButton :busy="c.busy" @click="c.close" />
        <Button variant="danger" :disabled="c.busy || c.chosen.length === 0" @click="c.run">
          <Trash2Icon :size="14" aria-hidden="true" />
          {{ c.busy ? t("dialogs.cleanup.deleting") : t("dialogs.cleanup.delete", c.chosen.length) }}
        </Button>
      </template>
    </DialogFooter>
  </DialogFrame>
</template>
