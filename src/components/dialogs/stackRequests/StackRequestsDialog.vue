<script setup lang="ts">
// Box: a pull request (GitLab: merge request) per branch of a stack, each into the branch below:
// the open ones, a title and description for the missing ones, what is pushed or changed first,
// drafts, linking them as a stack on GitHub, and Open.
import { GitPullRequestIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import WarningNote from "../shared/WarningNote.vue";
import { useStackRequests } from "./stackRequests";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"stackRequests"> }>();
const s = useStackRequests(props.request);
const forge = useForgeVM();
</script>

<template>
  <DialogShell :title="t('dialogs.stackRequests.title', { branch: request.branch, ...forge.words })" :busy="s.opening" :error="s.error" :width="42.5" @close="s.close">
    <template #head><p class="text-muted">{{ t("dialogs.stackRequests.explained", { ...forge.words }) }}</p></template>
    <Skeleton v-if="s.loading" :label="t('dialogs.stackRequests.asking', { ...forge.words })" shape="list" :n="4" />
    <template v-else-if="s.found">
      <WarningNote v-if="s.found.problem">{{ s.found.problem }}</WarningNote>
      <ol class="list-none m-0 mb-8 p-0 border border-border rounded-8">
        <li v-for="r in s.requests" :key="r.branch" class="[&+&]:border-t border-border py-5 px-8">
          <div class="flex gap-8 min-w-0">
            <span class="flex-1 min-w-0 truncate" :title="r.branch"><span class="font-semibold">{{ r.branch }}</span> <span class="text-muted">{{ t("dialogs.stackRequests.into", { base: r.base }) }}</span></span>
            <span class="text-12 text-muted whitespace-nowrap">{{ t("dialogs.stackRequests.commits", r.commits) }}</span>
          </div>
          <p v-if="r.number" class="mb-0 truncate">
            <a v-if="r.url" class="text-accent cursor-pointer hover:underline" @click="forge.open(r.url)">{{ forge.words.sign }}{{ r.number }}</a>
            {{ r.title }}
          </p>
          <template v-else-if="s.texts[r.branch]">
            <DialogField class="mt-3 mb-5" :label="t('dialogs.createPr.titleField')" :problem="s.wrong[r.branch]">
              <DialogInput v-model="s.texts[r.branch].title" :disabled="s.busy" />
            </DialogField>
            <DialogField class="mb-3" :label="t('dialogs.createPr.description')">
              <DialogTextarea v-model="s.texts[r.branch].body" rows="2" :disabled="s.busy" />
            </DialogField>
          </template>
          <p v-if="r.baseNow" class="mb-0 text-12 text-muted">{{ t("dialogs.stackRequests.moves", { now: r.baseNow, base: r.base }) }}</p>
          <p v-if="r.push" class="mb-0 text-12 text-muted">{{ t("dialogs.stackRequests.pushes") }}</p>
        </li>
      </ol>
      <DialogCheck v-if="s.missing.length" v-model="s.draft" :disabled="s.busy">{{ t("dialogs.createPr.asDraft") }}</DialogCheck>
      <DialogCheck v-if="s.canLink" v-model="s.link" class="mt-5" :disabled="s.busy">{{ t("dialogs.stackRequests.link") }}</DialogCheck>
    </template>
    <template #footer>
      <CancelButton :busy="s.opening" @click="s.close" />
      <Button variant="primary" :disabled="!s.canOpen" @click="s.open">
        <GitPullRequestIcon :size="14" aria-hidden="true" />
        {{ s.missing.length ? t("dialogs.stackRequests.open", { ...forge.words, n: s.missing.length }, s.missing.length) : t("dialogs.stackRequests.update") }}
      </Button>
    </template>
  </DialogShell>
</template>
