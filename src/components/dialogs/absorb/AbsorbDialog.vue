<script setup lang="ts">
// Box: Absorb: where the staged changes go. What stays staged, then the commits of the branch,
// newest first, each with its blocks; where the walk stopped and the options that go past it; what
// it rewrites, or the commit that would conflict; and Absorb.
import { shortSha } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import RebaseReceipt from "../shared/RebaseReceipt.vue";
import AbsorbPlace from "./AbsorbPlace.vue";
import { provideAbsorb } from "./absorb";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"absorb"> }>();
const a = provideAbsorb(props.request);
</script>

<template>
  <DialogFrame :label="t('dialogs.absorb.title')" :busy="a.busy" :error="a.error" :width="47.5" :vh="90" @close="a.close">
    <DialogHeader class="pb-8" :title="t('dialogs.absorb.title')">
      <p class="text-muted">{{ t("dialogs.absorb.intro") }}</p>
    </DialogHeader>
    <Skeleton v-if="!a.plan && a.loading" class="px-21 pb-13" :label="t('dialogs.absorb.loading')" shape="list" :n="4" />
    <div v-else-if="a.plan" class="flex-1 min-h-0 flex flex-col gap-8 overflow-y-auto pt-2 px-21 pb-13 [&>*]:flex-none" :aria-busy="a.loading">
      <ol class="!flex-initial min-h-[10rem] list-none m-0 p-0 border border-border rounded-8 overflow-y-auto">
        <AbsorbPlace />
        <AbsorbPlace v-for="c in a.commits" :key="c.hash" :commit="c" />
        <li v-if="a.plan.stopped" class="stopped flex items-baseline gap-8 min-w-0 py-5 px-8 border-0 border-t border-dashed border-border text-12 text-muted">
          <span class="font-mono">{{ shortSha(a.plan.stopped.at.hash) }}</span>
          <span class="flex-1 min-w-0 truncate" :title="a.plan.stopped.at.subject">{{ a.plan.stopped.at.subject }}</span>
          <span>{{ t(`dialogs.absorb.stops.${a.plan.stopped.why}`, { author: a.plan.stopped.at.author }) }}</span>
        </li>
      </ol>
      <div v-if="a.options.length" class="flex flex-wrap gap-13">
        <DialogCheck v-for="o in a.options" :key="o" v-model="a.allow[o]" :disabled="a.busy || a.loading">{{ t(`dialogs.absorb.allow.${o}`) }}</DialogCheck>
      </div>
      <p v-if="!a.count" class="m-0 text-muted">{{ t("dialogs.absorb.nothing") }}</p>
      <Skeleton v-else-if="a.checking" :label="t('dialogs.absorb.checking')" :n="1" />
      <template v-else-if="a.check">
        <ConflictFiles
          v-if="a.check.conflict"
          class="my-0"
          :message="t('dialogs.absorb.conflict', { subject: a.check.conflict.subject }, a.check.conflict.files.length)"
          :files="a.check.conflict.files"
        />
        <p v-else class="m-0 text-ok">{{ t("dialogs.absorb.sameFiles") }}</p>
        <RebaseReceipt :receipt="a.check.receipt" />
      </template>
    </div>
    <DialogError :error="a.error" />
    <DialogFooter>
      <template #note>{{ t("dialogs.absorb.note") }}</template>
      <CancelButton :busy="a.busy" @click="a.close" />
      <Button variant="primary" :disabled="!a.canApply" @click="a.apply">{{ a.count ? t("dialogs.absorb.apply", a.count) : t("dialogs.absorb.applyNone") }}</Button>
    </DialogFooter>
  </DialogFrame>
</template>
