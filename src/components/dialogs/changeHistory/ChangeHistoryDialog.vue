<script setup lang="ts">
// Box: the history of a change: its ID, its request, the changes it came from or went into, and
// every version of it with what is different. Versions that went different ways stand side by side.
import { GitPullRequestIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useAppVM } from "@/viewmodels/app";
import { useForgeVM } from "@/viewmodels/forge";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SideBySide from "./SideBySide.vue";
import VersionDetails from "./VersionDetails.vue";
import VersionList from "./VersionList.vue";
import { provideChangeHistory } from "./changeHistory";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"changeHistory"> }>();
const d = provideChangeHistory(props.request);
const forge = useForgeVM();
</script>

<template>
  <DialogShell :title="t('dialogs.changeHistory.title')" :error="d.error" :width="68" @close="d.close">
    <template v-if="d.found" #head>
      <div class="flex flex-wrap items-center gap-x-13 gap-y-3 mt-3 text-12 text-muted">
        <Button variant="link" type="button" class="font-mono text-12" :title="t('dialogs.changeHistory.copyId')" @click="useAppVM().copyText(d.found.id, t('dialogs.changeHistory.id'))">
          {{ d.found.id.slice(0, 12) }}
        </Button>
        <Button v-for="r in d.requests" :key="r.number" variant="link" type="button" class="text-12 max-w-[21rem]" :title="r.title" @click="forge.open(r.url)">
          <GitPullRequestIcon :size="12" aria-hidden="true" class="flex-none" /><span class="truncate">{{ forge.words.sign }}{{ r.number }} {{ r.title }}</span>
        </Button>
        <span v-for="l in d.found.links" :key="l.kind + l.id" class="inline-flex items-center gap-3 min-w-0">
          {{ t(`dialogs.changeHistory.link.${l.kind}${l.cameFrom ? "From" : "Into"}`) }}
          <Button variant="link" type="button" class="text-12 max-w-[13rem]" :title="l.subject" @click="d.show(l.hash)"><span class="truncate">{{ l.subject || l.id.slice(0, 8) }}</span></Button>
        </span>
      </div>
    </template>
    <Skeleton v-if="!d.found && !d.error" :label="t('dialogs.changeHistory.loading')" shape="list" :n="6" />
    <template v-else-if="d.found">
      <div v-if="d.ends.length > 1" class="flex items-center gap-8 mb-8">
        <span class="flex-1 text-warn">{{ t("dialogs.changeHistory.diverged", d.ends.length) }}</span>
        <Button type="button" :pressed="d.sideBySide" :aria-pressed="d.sideBySide" @click="d.sideBySide = !d.sideBySide">{{ t("dialogs.changeHistory.sideBySide") }}</Button>
      </div>
      <SideBySide v-if="d.sideBySide" class="h-[55vh]" />
      <div v-else class="grid grid-cols-[18rem_1fr] gap-13 h-[55vh]">
        <VersionList />
        <VersionDetails />
      </div>
    </template>
    <template #note>{{ t("dialogs.changeHistory.note") }}</template>
    <template #footer><Button variant="primary" @click="d.close">{{ t("common.done") }}</Button></template>
  </DialogShell>
</template>
