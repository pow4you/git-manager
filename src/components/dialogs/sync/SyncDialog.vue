<script setup lang="ts">
// Box: merge or rebase, for a pull whose branch and upstream have diverged, and for "Update from
// main" (with the branch to update from; another one compares again). Expected conflicts come
// from `git merge-tree` before anything runs; then what merge and what rebase would do, each with
// its git command.
import { GitMergeIcon, GitPullRequestArrowIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useSettingsStore } from "@/stores/settings";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CancelButton from "../shared/CancelButton.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { provideSync } from "./sync";

const props = defineProps<{ request: DialogRequest<"sync"> }>();
const s = provideSync(props.request);
const settings = useSettingsStore();
const COMMAND = "mt-8 font-mono text-12 text-muted [overflow-wrap:anywhere]";
</script>

<template>
  <DialogShell :title="s.title" :error="s.error" :width="32.5" @close="s.close">
    <DialogField v-if="s.mode === 'update' && s.bases.length" :label="t('dialogs.sync.from')">
      <DialogSelect v-model="s.base" :disabled="s.loading">
        <SelectOption v-for="b in s.bases" :key="b" :value="b">{{ b }}</SelectOption>
      </DialogSelect>
    </DialogField>
    <p>{{ s.loading ? t("dialogs.sync.comparing") : s.summary }}</p>
    <ConflictFiles
      v-if="!s.loading && s.d.conflicts.length"
      :message="t('dialogs.sync.conflicts', { ide: settings.ideName }, s.d.conflicts.length)"
      :files="s.d.conflicts"
    />
    <dl v-if="!s.loading && s.d.behind" class="grid grid-cols-[auto_1fr] gap-y-8 gap-x-13 mt-8 mx-0 mb-0">
      <dt class="font-semibold">{{ t("dialogs.sync.merge") }}</dt>
      <dd class="grid gap-2 m-0">
        {{ t("dialogs.sync.mergeExplained", { other: s.d.other }) }}
        <span :class="COMMAND">git merge {{ s.mode === "update" ? "--no-ff " : "" }}{{ s.d.other }}</span>
      </dd>
      <dt class="font-semibold">{{ t("dialogs.sync.rebase") }}</dt>
      <dd class="grid gap-2 m-0">
        {{ t("dialogs.sync.rebaseExplained", { branch: s.d.branch, other: s.d.other }, s.d.ahead) }}
        <span :class="COMMAND">git rebase {{ s.d.other }}</span>
      </dd>
    </dl>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <CancelButton @click="s.close" />
      <Button :disabled="s.loading || !s.d.behind" @click="s.choose('rebase')"><GitPullRequestArrowIcon :size="14" aria-hidden="true" />{{ t("dialogs.sync.rebase") }}</Button>
      <Button variant="primary" :disabled="s.loading || !s.d.behind" @click="s.choose('merge')"><GitMergeIcon :size="14" aria-hidden="true" />{{ t("dialogs.sync.merge") }}</Button>
    </template>
  </DialogShell>
</template>
