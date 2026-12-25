<script setup lang="ts">
// Box: resplit a branch: where the new branches start (to choose; changing it loads the board
// again), the commit that is, how the board works and whether your files change; the board (the
// commits left out, a column per new branch, Add branch, Suggest branches, One branch per commit);
// what happens to the branch itself (child branches, moved off or deleted) and merging the new
// branches; and Create.
import { PlusIcon, Rows3Icon, WandSparklesIcon } from "@lucide/vue";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import DialogError from "@/components/ui/dialog/DialogError.vue";
import DialogFooter from "@/components/ui/dialog/DialogFooter.vue";
import DialogFrame from "@/components/ui/dialog/DialogFrame.vue";
import DialogHeader from "@/components/ui/dialog/DialogHeader.vue";
import CancelButton from "../shared/CancelButton.vue";
import ColumnHint from "../shared/ColumnHint.vue";
import ColumnTitle from "../shared/ColumnTitle.vue";
import BoardColumn from "./BoardColumn.vue";
import BranchColumn from "./BranchColumn.vue";
import CommitCard from "./CommitCard.vue";
import CreateButton from "./CreateButton.vue";
import OptionCheck from "./OptionCheck.vue";
import { provideResplit } from "./resplit";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"resplit"> }>();
const r = provideResplit(props.request);
</script>

<template>
  <DialogFrame :label="t('dialogs.resplit.aria')" :busy="r.busy" :error="r.error" :width="68.75" :height="40" :vw="96" :vh="90" @close="r.close">
    <DialogHeader class="pb-8" :title="t('dialogs.resplit.title', { branch: r.branch })">
      <p class="text-muted">
        {{ t("dialogs.resplit.startFrom") }}
        <Select class="py-px px-5" :model-value="r.baseRef ?? ''" :disabled="r.busy || r.loading" @update:model-value="r.load">
          <SelectOption v-for="b in r.baseOptions" :key="b" :value="b">{{ r.baseLabel(b) }}</SelectOption>
        </Select>
        <template v-if="r.source">
          <i18n-t keypath="dialogs.resplit.baseInfo" tag="span">
            <template #hash><span class="font-mono text-12">{{ shortSha(r.source.base) }}</span></template>
            <template #subject>{{ r.source.baseSubject }}</template>
          </i18n-t>
          {{
            r.moving && r.source.checkedOut
              ? t("dialogs.resplit.filesMove", { branch: r.branch })
              : t("dialogs.resplit.filesKept")
          }}
        </template>
      </p>
    </DialogHeader>
    <Skeleton v-if="r.loading" class="flex-1 pt-8 px-21 pb-13" :label="t('dialogs.resplit.loading')" shape="cards" :n="4" />
    <div v-else-if="r.source" class="flex-1 min-h-0 flex gap-8 items-stretch overflow-x-auto pt-8 px-21 pb-13">
      <BoardColumn target="out" :hint="t('dialogs.resplit.leaveOut')">
        <ColumnTitle>{{ t("dialogs.resplit.leftOut") }}</ColumnTitle>
        <ColumnHint v-if="!r.unassigned.length">{{ t("dialogs.resplit.leftOutHint") }}</ColumnHint>
        <CommitCard v-for="c in r.unassigned" :key="c.hash" :commit="c" from="out" />
      </BoardColumn>
      <BranchColumn v-for="col in r.columns" :key="col.id" :column="col" />
      <div class="side flex-none flex flex-col gap-5 items-stretch">
        <ColumnHint v-if="!r.columns.length" class="max-w-[15rem]">{{ t("dialogs.resplit.start") }}</ColumnHint>
        <Button :disabled="r.busy" @click="r.addColumn"><PlusIcon :size="14" aria-hidden="true" />{{ t("dialogs.resplit.add") }}</Button>
        <Button :disabled="r.busy || r.suggesting" :title="t('dialogs.resplit.suggestTitle')" @click="r.suggestBranches">
          <WandSparklesIcon :size="14" aria-hidden="true" />
          {{ r.suggesting ? t("dialogs.resplit.suggesting") : t("dialogs.resplit.suggest") }}
        </Button>
        <Button :disabled="r.busy" :title="t('dialogs.resplit.onePerCommitTitle')" @click="r.onePerCommit">
          <Rows3Icon :size="14" aria-hidden="true" />
          {{ t("dialogs.resplit.onePerCommit") }}
        </Button>
      </div>
    </div>
    <DialogError :error="r.error" />
    <DialogFooter>
      <template #start>
        <OptionCheck v-model="r.nesting" :title="r.childrenTitle" :disabled="!r.canChildren || r.busy">
          {{ t("dialogs.resplit.children", { branch: r.branch }) }}
        </OptionCheck>
        <OptionCheck v-if="r.offerMoveOff" v-model="r.moving" :title="r.moveOffTitle" :disabled="!r.canMoveOff || r.busy">
          {{ t("dialogs.resplit.moveOff", { branch: r.branch }) }}
        </OptionCheck>
        <OptionCheck v-else v-model="r.deleteSource" :title="r.deleteTitle" :disabled="!r.canDelete || r.busy">
          {{ t("dialogs.resplit.deleteAfter", { branch: r.branch }) }}
        </OptionCheck>
        <OptionCheck v-model="r.mergeAfter" :title="r.mergeTitle" :disabled="!r.canMerge || r.busy">
          {{ t("dialogs.resplit.mergeEach", { target: r.mergeTarget ?? "main" }) }}
        </OptionCheck>
      </template>
      <template #note>{{ r.checking ? t("dialogs.resplit.checking") : t("common.undoNote") }}</template>
      <CancelButton :busy="r.busy" @click="r.close" />
      <CreateButton />
    </DialogFooter>
  </DialogFrame>
</template>
