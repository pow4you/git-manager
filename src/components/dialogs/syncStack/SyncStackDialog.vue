<script setup lang="ts">
// Box: sync a stack: what the default branch gets, and per branch what happens to it (rebased with
// its commits, landed with a tick to archive it, or why it stays), whether the rebased branches are
// pushed and their requests follow, and Sync.
import { RefreshCwIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import CommitList from "../shared/CommitList.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import WarningNote from "../shared/WarningNote.vue";
import { useSyncStack } from "./syncStack";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"syncStack"> }>();
const s = useSyncStack(props.request);
const forge = useForgeVM();

const TONES: Record<string, string> = { conflicts: "text-danger", rebased: "text-fg", landed: "text-ok" };
</script>

<template>
  <DialogShell :title="t('dialogs.syncStack.title', { branch: request.branch })" :busy="s.syncing" :error="s.error" :width="42.5" @close="s.close">
    <Skeleton v-if="s.loading" :label="t('dialogs.syncStack.looking')" shape="list" :n="4" />
    <template v-else-if="s.preview">
      <WarningNote v-if="s.preview.offline">{{ t("dialogs.syncStack.offline", { remote: s.preview.onto }) }}</WarningNote>
      <WarningNote v-if="s.preview.baseDiverged">{{ t("dialogs.syncStack.diverged", { base: s.preview.base, onto: s.preview.onto }) }}</WarningNote>
      <p>{{ s.something ? t("dialogs.syncStack.pulls", { base: s.preview.base, onto: s.preview.onto }, s.preview.pulled) : t("dialogs.syncStack.nothing", { onto: s.preview.onto }) }}</p>
      <ol class="list-none m-0 mb-8 p-0 border border-border rounded-8">
        <li v-for="b in s.branches" :key="b.branch" class="[&+&]:border-t border-border py-5 px-8" :class="b.plan">
          <div class="flex gap-8 min-w-0">
            <span class="flex-1 min-w-0 truncate font-semibold" :title="b.branch">{{ b.branch }}</span>
            <span class="min-w-0 text-12 [overflow-wrap:anywhere]" :class="TONES[b.plan] ?? 'text-muted'">{{ s.says(b) }}</span>
          </div>
          <DialogCheck
            v-if="b.plan === 'landed' && !b.checkedOut"
            :model-value="s.archived.includes(b.branch)"
            :disabled="s.busy"
            @update:model-value="s.archive(b.branch, $event)"
          >
            {{ t("dialogs.syncStack.archive") }}
          </DialogCheck>
          <p v-else-if="b.plan === 'landed'" class="mb-0 text-12 text-muted">{{ t("dialogs.syncStack.checkedOut") }}</p>
          <ul v-if="b.plan === 'conflicts'" class="list-none m-0 p-0 max-h-[7rem] overflow-auto">
            <li v-for="f in b.because" :key="f" class="font-mono text-12 text-muted truncate" :title="f">{{ f }}</li>
          </ul>
          <details v-if="b.receipt?.commits.length" class="text-12">
            <summary class="text-muted">{{ t("dialogs.syncStack.commits") }}</summary>
            <CommitList
              class="mt-3"
              :commits="b.receipt.commits.map((c) => ({ ...c, tag: c.fate === 'rewritten' ? undefined : t(`dialogs.syncStack.fate.${c.fate}`) }))"
            />
            <p v-if="b.receipt.leftBehind.length" class="mt-3 mb-0 text-muted [overflow-wrap:anywhere]">
              {{ t("dialogs.syncStack.leftBehind", { names: b.receipt.leftBehind.join(", ") }, b.receipt.leftBehind.length) }}
            </p>
          </details>
        </li>
      </ol>
      <template v-if="s.canPush">
        <DialogCheck v-model="s.push" :disabled="s.busy">{{ t("dialogs.syncStack.push", { ...forge.words }, s.requests.length) }}</DialogCheck>
        <ul v-if="s.push" class="list-none mt-3 mx-0 mb-0 p-0 text-12 text-muted">
          <li v-for="b in s.pushes" :key="b.branch">{{ t("dialogs.syncStack.replaces", { place: b.push ?? "" }) }}</li>
          <li v-for="b in s.requests" :key="`r${b.branch}`">
            {{ t("dialogs.syncStack.rebases", { sign: forge.words.sign, number: b.request ?? 0, base: b.requestBase ?? "" }) }}
          </li>
        </ul>
        <CommandLine v-if="s.push && s.pushes.length">{{ s.command }}</CommandLine>
      </template>
    </template>
    <template #note>{{ t("dialogs.syncStack.note") }}</template>
    <template #footer>
      <CancelButton :busy="s.syncing" @click="s.close" />
      <Button v-if="s.error" :disabled="s.busy" @click="s.look">{{ t("dialogs.syncStack.again") }}</Button>
      <Button variant="primary" :disabled="!s.canSync" @click="s.sync"><RefreshCwIcon :size="14" aria-hidden="true" />{{ t("dialogs.syncStack.sync") }}</Button>
    </template>
  </DialogShell>
</template>
