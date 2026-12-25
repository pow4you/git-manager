<script setup lang="ts">
// Box: spread commit dates: what it does, the window, the unpushed commits (oldest first) with
// their dates now and new, what stands in the way (a merge in the range, a window too small, or
// an error), and Apply, which gives the commits from the start on their new dates.
import { CalendarClockIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import SpreadFields from "../shared/SpreadFields.vue";
import RedateRow from "./RedateRow.vue";
import { provideRedate } from "./redate";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"redate"> }>();
const r = provideRedate(props.request);
const TH = "sticky top-0 text-left font-semibold bg-bg-subtle py-5 px-8 border-b border-border";
const PROBLEM = "mt-8 mx-21 mb-0 text-danger";
</script>

<template>
  <DialogFrame :label="t('dialogs.redate.aria')" :busy="r.busy" :error="r.error" :width="51.25" :vw="96" :vh="90" @close="r.close">
    <DialogHeader class="pb-8" :title="t('dialogs.redate.title', { branch: r.branch })">
      <p class="text-muted">{{ t(r.source?.checkedOut ? "dialogs.redate.explainedCheckedOut" : "dialogs.redate.explained") }}</p>
    </DialogHeader>
    <SpreadFields v-model="r.win" class="pt-5 px-21 pb-8" :disabled="r.busy" />
    <Skeleton v-if="r.loading" class="px-21" :label="t('dialogs.redate.reading')" shape="list" :n="5" />
    <div v-else-if="r.source?.commits.length" class="flex-1 min-h-0 overflow-auto my-0 mx-21 border border-border rounded-8">
      <table class="w-full border-collapse text-12">
        <thead>
          <tr>
            <th :class="TH" :title="t('dialogs.redate.fromTitle')">{{ t("dialogs.redate.from") }}</th>
            <th :class="TH">{{ t("dialogs.redate.commit") }}</th>
            <th :class="TH">{{ t("dialogs.redate.dateNow") }}</th>
            <th :class="TH">{{ t("dialogs.redate.newDate") }}</th>
          </tr>
        </thead>
        <tbody>
          <RedateRow v-for="(c, i) in r.source?.commits ?? []" :key="c.hash" :commit="c" :index="i" />
        </tbody>
      </table>
    </div>
    <p v-if="r.hasMerge" :class="PROBLEM">{{ t("dialogs.redate.hasMerge") }}</p>
    <p v-else-if="r.planError" :class="PROBLEM">{{ r.planError }}</p>
    <p v-if="r.error" :class="PROBLEM">{{ r.error }}</p>
    <DialogFooter class="mt-8">
      <template #note>{{ t("dialogs.redate.note") }}</template>
      <CancelButton :busy="r.busy" @click="r.close" />
      <Button variant="primary" :disabled="!r.canApply" @click="r.apply">
        <CalendarClockIcon :size="14" aria-hidden="true" />
        {{ r.busy ? t("dialogs.redate.rewriting") : t("dialogs.redate.apply", r.range.length) }}
      </Button>
    </DialogFooter>
  </DialogFrame>
</template>
