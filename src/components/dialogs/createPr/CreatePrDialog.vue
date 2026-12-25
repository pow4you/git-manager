<script setup lang="ts">
// Box: open a pull request (GitLab: merge request) for a branch: into which base (on owner/repo),
// what it brings (checking, no commits, or how many and what is not pushed yet), title,
// description and draft, whom to ask for a review (from CODEOWNERS), and what is worth a look about the commits it pushes. Pushes the branch first when the remote does not have all of it.
import { GitPullRequestIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import type { DialogRequest } from "@/stores/dialogs";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CancelButton from "../shared/CancelButton.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import FieldHint from "../shared/FieldHint.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import HeadSelect from "../shared/HeadSelect.vue";
import OutgoingNotes from "../shared/OutgoingNotes.vue";
import KeptNote from "../shared/KeptNote.vue";
import { provideCreatePr } from "./createPr";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"createPr"> }>();
const pr = provideCreatePr(props.request);
const forge = useForgeVM();
</script>

<template>
  <DialogShell
    :title="t('dialogs.createPr.title', { branch: pr.branch, ...forge.words })"
    :label="t('dialogs.createPr.aria', { ...forge.words })"
    :busy="pr.busy"
    :error="pr.error"
    :width="37.5"
    @close="pr.close"
  >
    <template #head>
      <i18n-t keypath="dialogs.createPr.into" tag="label">
        <template #base>
          <HeadSelect v-model="pr.base" :disabled="pr.busy">
            <SelectOption v-for="b in pr.bases" :key="b" :value="b">{{ b }}</SelectOption>
          </HeadSelect>
        </template>
        <template #repo><span class="font-mono text-12 [overflow-wrap:anywhere]">{{ pr.repoName }}</span></template>
      </i18n-t>
    </template>
    <Skeleton v-if="pr.loading" class="my-8" :label="t('dialogs.createPr.checking')" shape="fields" :n="3" />
    <template v-else-if="pr.draft">
      <p v-if="pr.draft.commits === 0" class="my-[1em] text-danger">
        {{ t("dialogs.createPr.noCommits", { base: pr.base, branch: pr.branch }) }}
      </p>
      <p v-else class="my-[1em] text-muted">
        {{ t("dialogs.createPr.commits", pr.draft.commits) }}
        <i18n-t v-if="!pr.draft.onRemote" keypath="dialogs.createPr.notOnRemote" tag="span">
          <template #branch>{{ pr.branch }}</template>
          <template #remote>{{ pr.draft.remote }}</template>
          <template #command><span class="font-mono text-12 [overflow-wrap:anywhere]">git push --set-upstream {{ pr.draft.remote }} {{ pr.branch }}</span></template>
        </i18n-t>
      </p>
    </template>
    <template v-if="!pr.loading && pr.draft">
      <KeptNote v-if="pr.restored" :busy="pr.busy" @reset="pr.startOver" />
      <DialogField class="mt-8 mb-0" :label="t('dialogs.createPr.titleField')" :problem="pr.wrong.title">
        <DialogInput v-model="pr.title" :disabled="pr.busy" @input="pr.touched = true" />
      </DialogField>
      <DialogField class="mt-8 mb-0" :label="t('dialogs.createPr.description')">
        <DialogTextarea v-model="pr.body" rows="6" :disabled="pr.busy" @input="pr.touched = true" />
      </DialogField>
      <template v-if="pr.canSkipPush">
        <DialogCheck v-model="pr.push" class="mt-8" :disabled="pr.busy">
          {{ t("dialogs.createPr.unpushed", { remote: pr.draft.remote }, pr.draft.unpushed) }}
        </DialogCheck>
        <FieldHint v-if="!pr.push">{{ t("dialogs.createPr.withoutPush", { remote: pr.draft.remote, ...forge.words }) }}</FieldHint>
      </template>
      <OutgoingNotes v-if="pr.needsPush" class="mt-8" :outgoing="pr.outgoing" />
      <fieldset v-if="pr.suggested.length" class="flex flex-col gap-5 min-w-0 mt-8 mx-0 mb-0 p-0 border-0" :disabled="pr.busy">
        <legend class="mb-5 p-0 text-muted">{{ t("dialogs.createPr.reviewers") }}</legend>
        <div class="flex flex-wrap gap-x-13 gap-y-5 max-h-[calc(var(--row-height)*4)] overflow-y-auto">
          <DialogCheck v-for="r in pr.suggested" :key="r.name" :model-value="pr.picked.includes(r.name)" @update:model-value="pr.pick(r.name, $event)">
            <AvatarImg v-if="!r.team" :login="r.name" :host="forge.status?.repo?.host" :size="1" />
            {{ r.name }}
            <span class="text-12 text-muted">{{ t("dialogs.createPr.owns", r.files) }}</span>
          </DialogCheck>
        </div>
      </fieldset>
      <DialogCheck v-model="pr.asDraft" class="mt-8" :disabled="pr.busy">{{ t("dialogs.createPr.asDraft") }}</DialogCheck>
    </template>
    <template #note>{{ pr.step }}</template>
    <template #footer>
      <CancelButton :busy="pr.busy" @click="pr.close" />
      <Button variant="primary" :disabled="!pr.canCreate" @click="pr.submit">
        <GitPullRequestIcon :size="14" aria-hidden="true" />
        {{ pr.needsPush ? t("dialogs.createPr.pushAndCreate", { ...forge.words }) : t("dialogs.createPr.create", { ...forge.words }) }}
      </Button>
    </template>
  </DialogShell>
</template>
