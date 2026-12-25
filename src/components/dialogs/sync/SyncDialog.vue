<script setup lang="ts">
// Box: merge or rebase, for a pull whose branch and upstream have diverged, and for "Update from
// main" (with the branch to update from; another one compares again). What merge and what rebase
// would do, each with its git command and the conflicts expected before anything runs; for the
// rebase also what keeps the old commits. Above them the commits of both sides, next to each other.
// A pull also says what a force push would do, which opens the push dialog.
import { ArrowUpFromLineIcon, GitMergeIcon, GitPullRequestArrowIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CancelButton from "../shared/CancelButton.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import RebaseReceipt from "../shared/RebaseReceipt.vue";
import { provideSync } from "./sync";
import SyncSides from "./SyncSides.vue";
import { useAppVM } from "@/viewmodels/app";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"sync"> }>();
const s = provideSync(props.request);
const settings = useAppVM();
const COMMAND = "mt-8 font-mono text-12 text-muted [overflow-wrap:anywhere]";
</script>

<template>
  <DialogShell :title="s.title" :error="s.error" :width="45" @close="s.close">
    <DialogField v-if="s.mode === 'update' && s.bases.length" :label="t('dialogs.sync.from')">
      <DialogSelect v-model="s.base" :disabled="s.loading">
        <SelectOption v-for="b in s.bases" :key="b" :value="b">{{ b }}</SelectOption>
      </DialogSelect>
    </DialogField>
    <Skeleton v-if="s.loading" :label="t('dialogs.sync.comparing')" :n="4" />
    <p v-else>{{ s.summary }}</p>
    <SyncSides v-if="!s.loading && s.d.ahead && s.d.behind" />
    <dl v-if="!s.loading && s.d.behind" class="grid grid-cols-[auto_1fr] gap-y-8 gap-x-13 mt-8 mx-0 mb-0">
      <template v-if="!s.rebaseOnly">
        <dt class="font-semibold">{{ t("dialogs.sync.merge") }}</dt>
        <dd class="grid gap-2 m-0">
          {{ t("dialogs.sync.mergeExplained", { other: s.d.other }) }}
          <ConflictFiles
            v-if="s.d.conflicts.length"
            class="mb-0"
            :message="t('dialogs.sync.conflicts', { ide: settings.ideName }, s.d.conflicts.length)"
            :files="s.d.conflicts"
          />
          <span :class="COMMAND">git merge {{ s.mode === "update" ? "--no-ff " : "" }}{{ s.d.other }}</span>
        </dd>
      </template>
      <dt class="font-semibold">{{ t("dialogs.sync.rebase") }}</dt>
      <dd class="grid gap-2 m-0 min-w-0">
        {{
          s.d.ahead
            ? t("dialogs.sync.rebaseExplained", { branch: s.d.branch, other: s.d.other }, s.d.ahead)
            : t("dialogs.sync.rebaseForward", { branch: s.d.branch, other: s.d.other })
        }}
        <RebaseReceipt v-if="s.receipt" class="mt-5" :receipt="s.receipt" bare />
        <p v-if="s.receiptError" class="m-0 text-danger">{{ s.receiptError }}</p>
        <Skeleton v-else-if="s.d.ahead && (!s.receipt || s.checking)" :label="t(s.receipt ? 'dialogs.sync.checking' : 'dialogs.sync.reading')" :n="2" />
        <ConflictFiles
          v-if="s.stop"
          class="mb-0"
          :message="t('dialogs.sync.stops', { subject: s.stop.subject, ide: settings.ideName }, s.stop.files.length)"
          :files="s.stop.files"
        />
        <span :class="COMMAND">git rebase {{ s.d.other }}</span>
      </dd>
      <template v-if="s.canForce">
        <dt class="font-semibold">{{ t("dialogs.sync.force") }}</dt>
        <dd class="grid gap-2 m-0 min-w-0">
          {{ t("dialogs.sync.forceExplained", { branch: s.d.branch, other: s.d.other }, s.d.behind) }}
          <span :class="COMMAND">git push --force-with-lease</span>
        </dd>
      </template>
    </dl>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <CancelButton @click="s.close" />
      <Button v-if="s.canForce" :title="t('dialogs.sync.forceTitle')" @click="s.forcePush"><ArrowUpFromLineIcon :size="14" aria-hidden="true" />{{ t("dialogs.sync.force") }}</Button>
      <Button :variant="s.rebaseOnly ? 'primary' : 'default'" :disabled="s.loading || !s.d.behind" @click="s.choose('rebase')"><GitPullRequestArrowIcon :size="14" aria-hidden="true" />{{ t("dialogs.sync.rebase") }}</Button>
      <Button v-if="!s.rebaseOnly" variant="primary" :disabled="s.loading || !s.d.behind" @click="s.choose('merge')"><GitMergeIcon :size="14" aria-hidden="true" />{{ t("dialogs.sync.merge") }}</Button>
    </template>
  </DialogShell>
</template>
