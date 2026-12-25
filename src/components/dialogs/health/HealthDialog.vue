<script setup lang="ts">
// Box: repository health: size and shape, the largest folders and files, what keeps the repository
// fast, and `git maintenance`: run now, with how long the app's reads took before and after, or on
// a schedule.
import { WrenchIcon, XIcon } from "@lucide/vue";
import { formatSize } from "@/cloneOptions";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import MetaRow from "@/components/ui/MetaRow.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import FieldHint from "../shared/FieldHint.vue";
import { provideHealth } from "./health";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"health"> }>();
const h = provideHealth(props.request);
const GRID = "grid grid-cols-[auto_1fr] gap-x-13 gap-y-2 mt-0 mx-0 mb-13";
const TITLE = "mt-0 mx-0 mb-5 text-12 font-semibold";
</script>

<template>
  <DialogShell :title="t('dialogs.health.title')" :busy="h.busy" :error="h.error" :width="40" @close="h.close">
    <Skeleton v-if="!h.health && !h.error" :label="t('dialogs.health.loading')" shape="facts" :n="8" />
    <template v-else-if="h.health">
      <dl :class="GRID">
        <MetaRow v-for="[label, value] in h.shape" :key="label" :label="label">{{ value }}</MetaRow>
      </dl>
      <div class="grid grid-cols-2 gap-13 mb-13">
        <section v-for="list in h.largest" :key="list.title" class="min-w-0">
          <h3 :class="TITLE">{{ list.title }}</h3>
          <div v-for="item in list.items" :key="item.path" class="flex gap-8 text-12">
            <span class="flex-1 min-w-0 truncate" :title="item.path">{{ item.path }}</span>
            <span class="text-muted whitespace-nowrap">{{ formatSize(item.bytes) }}</span>
          </div>
        </section>
      </div>
      <p v-if="h.health.unknown" class="text-muted">{{ t("dialogs.health.unknown", { n: h.health.unknown.toLocaleString() }, h.health.unknown) }}</p>
      <h3 :class="TITLE">{{ t("dialogs.health.upkeep") }}</h3>
      <dl :class="GRID">
        <MetaRow v-for="[label, value] in h.upkeep" :key="label" :label="label">{{ value }}</MetaRow>
      </dl>
      <DialogCheck :model-value="h.health.scheduled" :disabled="h.busy" @update:model-value="h.schedule(!!$event)">
        {{ t("dialogs.health.scheduleCheck") }}
      </DialogCheck>
      <FieldHint>{{ t("dialogs.health.scheduleHint") }}</FieldHint>
      <table v-if="h.timings.length" class="mt-13 text-12 border-spacing-0 [&_td]:pr-21 [&_td]:py-2 [&_th]:pr-21 [&_th]:text-left [&_th]:font-semibold">
        <thead>
          <tr>
            <th>{{ t("dialogs.health.timed") }}</th>
            <th>{{ t("dialogs.health.before") }}</th>
            <th>{{ t("dialogs.health.after") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in h.timings" :key="row.name">
            <td>{{ row.name }}</td>
            <td class="text-muted">{{ row.before === undefined ? "" : t("dialogs.health.ms", { n: row.before }) }}</td>
            <td>{{ t("dialogs.health.ms", { n: row.after }) }}</td>
          </tr>
        </tbody>
      </table>
      <p v-else class="mt-13 mb-0 text-muted">{{ t(h.health.untidy ? "dialogs.health.untidy" : "dialogs.health.tidy") }}</p>
    </template>
    <template #footer>
      <Button type="button" :disabled="h.busy" @click="h.close"><XIcon :size="14" aria-hidden="true" />{{ t("dialogs.health.close") }}</Button>
      <Button variant="primary" :disabled="h.busy || !h.health" :title="t('dialogs.health.runTitle')" @click="h.maintain">
        <WrenchIcon :size="14" aria-hidden="true" />{{ t(h.busy ? "dialogs.health.running" : "dialogs.health.run") }}
      </Button>
    </template>
  </DialogShell>
</template>
