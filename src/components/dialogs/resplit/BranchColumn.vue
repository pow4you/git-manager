<script setup lang="ts">
// Box: one new branch: its name, and Remove while it has no commits; its commits in order; and
// whether they apply: its problem, a commit missing what it builds on, or cleanly.
import { XIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import ColumnHint from "../shared/ColumnHint.vue";
import BoardColumn from "./BoardColumn.vue";
import CommitCard from "./CommitCard.vue";
import { type Column, useResplit } from "./resplit";

const props = defineProps<{ column: Column }>();
const r = useResplit();
const preview = computed(() => r.previews.get(props.column.id));
const STATUS = "status m-2 text-12";
</script>

<template>
  <BoardColumn
    :target="column.id"
    :hint="t('dialogs.resplit.moveToBranch', { name: column.name.trim() || t('dialogs.resplit.thisBranch') })"
    :bad="!!(preview?.problem || preview?.conflict)"
  >
    <div class="col-head flex gap-5">
      <input
        v-model="column.name"
        class="name flex-1 min-w-0 py-3 px-5 font-mono text-12 text-inherit bg-bg border border-border rounded-8 select-text"
        spellcheck="false"
        :disabled="r.busy"
        :aria-label="t('dialogs.resplit.branchName')"
      />
      <Button v-if="!column.commits.length" class="py-0 px-5 text-10" :title="t('dialogs.resplit.removeColumn')" @click="r.removeColumn(column.id)">
        <XIcon :size="14" aria-hidden="true" />
        {{ t("dialogs.resplit.remove") }}
      </Button>
    </div>
    <ColumnHint v-if="!column.commits.length">{{ t("dialogs.resplit.empty") }}</ColumnHint>
    <CommitCard
      v-for="c in r.commitsOf(column)"
      :key="c.hash"
      :commit="c"
      :from="column.id"
      :conflict="preview?.conflict?.hash === c.hash"
    />
    <p v-if="preview?.problem" :class="[STATUS, 'text-danger']">{{ preview.problem }}</p>
    <p v-else-if="preview?.conflict" :class="[STATUS, 'text-danger']">
      {{ t("dialogs.resplit.conflict", { subject: preview.conflict.subject, files: preview.conflict.files.join(", ") }) }}
    </p>
    <p v-else-if="column.commits.length && preview && !r.checking" :class="[STATUS, 'text-muted']">{{ t("dialogs.resplit.clean") }}</p>
  </BoardColumn>
</template>
