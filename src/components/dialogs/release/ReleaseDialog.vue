<script setup lang="ts">
// Box: make a release from a tag (chosen in the head): its title, notes drafted from the commits
// since the tag before it, pre-release, and files to attach. Above the fields, what the release is
// made of: the commits since the previous tag, whether the tag still has to be pushed (after the
// draft is saved, on GitHub), and whether it is kept as a draft or public at once. GitHub saves it
// as a draft (then sends the files) to publish later; GitLab publishes, after asking.
import { GlobeIcon, SaveIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import ReleaseFilesField from "../attachFiles/ReleaseFilesField.vue";
import CancelButton from "../shared/CancelButton.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import HeadSelect from "../shared/HeadSelect.vue";
import KeptNote from "../shared/KeptNote.vue";
import StopButton from "../shared/StopButton.vue";
import { provideRelease } from "./release";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"release"> }>();
const rel = provideRelease(props.request);
const forge = useForgeVM();
const STATUS = "mt-8 mx-0 mb-0";
</script>

<template>
  <DialogShell
    :title="t('dialogs.release.title')"
    :label="t('dialogs.release.title')"
    :busy="rel.busy"
    :error="rel.error"
    :width="37.5"
    @close="rel.close"
  >
    <template #head>
      <i18n-t keypath="dialogs.release.fromTag" tag="label">
        <template #tag>
          <HeadSelect v-model="rel.tag" :disabled="rel.busy">
            <SelectOption v-for="x in rel.choices" :key="x" :value="x">{{ x }}</SelectOption>
          </HeadSelect>
        </template>
      </i18n-t>
    </template>
    <p v-if="!rel.choices.length" class="text-muted">{{ t("dialogs.release.noTags") }}</p>
    <Skeleton v-if="rel.loading" class="mt-8" :label="t('dialogs.release.checking')" shape="fields" :n="3" />
    <p v-else-if="rel.hasRelease" :class="[STATUS, 'text-danger']">{{ t("dialogs.release.exists", { tag: rel.tag }) }}</p>
    <template v-else-if="rel.draft">
      <p :class="[STATUS, 'text-muted']">
        {{
          rel.draft.previous
            ? t("dialogs.release.since", { previous: rel.draft.previous }, rel.draft.commits)
            : t("dialogs.release.all", rel.draft.commits)
        }}
        <i18n-t
          v-if="!rel.draft.onRemote"
          :keypath="rel.drafts ? 'dialogs.release.notOnRemoteDraft' : 'dialogs.release.notOnRemote'"
          tag="span"
        >
          <template #tag>{{ rel.tag }}</template>
          <template #remote>{{ rel.draft.remote }}</template>
          <template #command><span class="font-mono text-12">git push {{ rel.draft.remote }} refs/tags/{{ rel.tag }}</span></template>
        </i18n-t>
      </p>
      <p :class="[STATUS, 'text-muted']">
        {{ rel.drafts ? t("dialogs.release.asDraft", { ...forge.words }) : t("dialogs.release.public", { ...forge.words }) }}
      </p>
    </template>
    <template v-if="!rel.loading && rel.draft && !rel.hasRelease">
      <KeptNote v-if="rel.restored" class="mt-8" :busy="rel.busy" @reset="rel.startOver" />
      <DialogField class="mt-8 mb-0" :label="t('dialogs.release.name')">
        <DialogInput v-model="rel.name" :disabled="rel.busy" @input="rel.named = true" />
      </DialogField>
      <DialogField class="mt-8 mb-0" :label="t('dialogs.release.notes')">
        <DialogTextarea v-model="rel.notes" rows="8" :disabled="rel.busy" @input="rel.touched = true" />
      </DialogField>
      <DialogCheck v-if="rel.drafts" v-model="rel.prerelease" class="mt-8" :disabled="rel.busy">
        {{ t("dialogs.release.prerelease") }}
      </DialogCheck>
      <ReleaseFilesField class="mt-8" :disabled="rel.busy" />
    </template>
    <template #footer>
      <StopButton v-if="rel.files.sending" @click="rel.files.stop" />
      <CancelButton v-else :busy="rel.busy" @click="rel.close" />
      <Button variant="primary" :disabled="!rel.canCreate" @click="rel.submit">
        <component :is="rel.drafts ? SaveIcon : GlobeIcon" :size="14" aria-hidden="true" />
        {{ rel.drafts ? t("dialogs.release.saveDraft") : t("dialogs.release.publishEllipsis") }}
      </Button>
    </template>
  </DialogShell>
</template>
