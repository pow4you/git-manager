<script setup lang="ts">
// Box: the receipt before a push: the address and the account, the commits that go out, what is
// worth a look about them, and for a force push the commits that leave the remote branch. A push
// the remote would refuse says so and cannot be started.
import { ArrowUpFromLineIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import CommitList from "../shared/CommitList.vue";
import OutgoingNotes from "../shared/OutgoingNotes.vue";
import WarningNote from "../shared/WarningNote.vue";
import { providePush } from "./push";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"push"> }>();
const p = providePush(props.request);
</script>

<template>
  <DialogShell :title="p.title" :error="p.outgoing.error" :width="37.5" @close="p.close">
    <Skeleton v-if="p.outgoing.loading" :label="t('dialogs.push.reading')" shape="list" :n="4" />
    <template v-else-if="p.receipt">
      <dl class="grid grid-cols-[auto_1fr] gap-y-3 gap-x-13 mt-0 mx-0 mb-13">
        <dt class="text-muted">{{ t("dialogs.push.to") }}</dt>
        <dd class="m-0 font-mono text-12 self-center [overflow-wrap:anywhere] select-text">{{ p.receipt.url }}</dd>
        <template v-if="p.receipt.login">
          <dt class="text-muted">{{ t("dialogs.push.as") }}</dt>
          <dd class="m-0">{{ p.receipt.login }}</dd>
        </template>
      </dl>
      <WarningNote v-if="p.refused">{{ t("dialogs.push.refused", { place: p.place, branch: p.branch }, p.receipt.theirsTotal) }}</WarningNote>
      <p>{{ p.summary }}</p>
      <CommitList v-if="p.receipt.commits.length" class="mb-13" :commits="p.receipt.commits" :total="p.receipt.total" />
      <template v-if="p.force && p.receipt.theirsTotal">
        <WarningNote>{{ t("dialogs.push.replaces", { place: p.place }, p.receipt.theirsTotal) }}</WarningNote>
        <CommitList class="mb-13" :commits="p.receipt.theirs" :total="p.receipt.theirsTotal" />
      </template>
      <OutgoingNotes :outgoing="p.outgoing" />
      <CommandLine v-if="!p.nothing">{{ p.command }}</CommandLine>
    </template>
    <template #note>{{ t(p.force ? "dialogs.push.noteForce" : "dialogs.push.note") }}</template>
    <template #footer>
      <CancelButton @click="p.close" />
      <Button :variant="p.force ? 'danger' : 'primary'" autofocus :disabled="!p.ready" @click="p.push">
        <ArrowUpFromLineIcon :size="14" aria-hidden="true" />
        {{ t(p.force ? "dialogs.push.force" : p.anyway ? "dialogs.push.anyway" : "dialogs.push.push") }}
      </Button>
    </template>
  </DialogShell>
</template>
