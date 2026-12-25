<script setup lang="ts">
// Box: the folded Options part: a one-line summary ("Everything", as plain `git clone`) and, open,
// one row per option. The full size, when the forge says, sits on the right.
//   History     all, the last N commits (`--depth`), or since a date (`--shallow-since`)
//   Files       contents now, or when needed (`--filter=blob:none`)
//   Branches    every branch, or one picked from the remote's (`--single-branch --branch`)
//   Folders     every folder, or picked next (`--sparse`: the top-level files first, folders after)
//   Submodules  cloned too (`--recurse-submodules`), with the same history and files options
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import InlineInput from "../shared/InlineInput.vue";
import { useClone } from "./clone";
import OptionRow from "./OptionRow.vue";
import Skeleton from "@/components/ui/Skeleton.vue";

const c = useClone();
</script>

<template>
  <section class="mb-8">
    <Button
      variant="quiet"
      type="button"
      class="flex w-full pl-0 text-left"
      :aria-expanded="c.optionsOpen"
      @click="c.optionsOpen = !c.optionsOpen"
    >
      <FoldChevron :open="c.optionsOpen" />
      <span class="flex-none">{{ t("dialogs.clone.options.title") }}</span>
      <span class="flex-1 min-w-0 truncate text-muted" :title="c.summary">{{ c.summary }}</span>
      <span v-if="c.fullSize" class="flex-none text-12 text-muted">{{ t("dialogs.clone.fullSize", { size: c.fullSize }) }}</span>
    </Button>
    <div v-if="c.optionsOpen" class="flex flex-col gap-8 py-5 pr-0 pl-fold">
      <OptionRow :label="t('dialogs.clone.options.history')">
        <ChoiceLabel><input v-model="c.choices.history" type="radio" name="history" value="all" :disabled="c.busy" />{{ t("dialogs.clone.options.allHistory") }}</ChoiceLabel>
        <ChoiceLabel>
          <input v-model="c.choices.history" type="radio" name="history" value="depth" :disabled="c.busy" />{{ t("dialogs.clone.options.last") }}
          <InlineInput v-model="c.choices.depth" type="number" :min="1" :disabled="c.busy || c.choices.history !== 'depth'" />
          {{ t("dialogs.clone.options.commits") }}
        </ChoiceLabel>
        <ChoiceLabel>
          <input v-model="c.choices.history" type="radio" name="history" value="since" :disabled="c.busy" />{{ t("dialogs.clone.options.since") }}
          <InlineInput v-model="c.choices.since" type="date" :disabled="c.busy || c.choices.history !== 'since'" />
        </ChoiceLabel>
        <template v-if="c.choices.history !== 'all'" #hint>{{ t("dialogs.clone.options.historyHint") }}</template>
      </OptionRow>
      <OptionRow :label="t('dialogs.clone.options.files')">
        <ChoiceLabel><input v-model="c.choices.files" type="radio" name="files" value="all" :disabled="c.busy" />{{ t("dialogs.clone.options.allFiles") }}</ChoiceLabel>
        <ChoiceLabel><input v-model="c.choices.files" type="radio" name="files" value="needed" :disabled="c.busy" />{{ t("dialogs.clone.options.whenNeeded") }}</ChoiceLabel>
        <template v-if="c.choices.files === 'needed'" #hint>{{ t("dialogs.clone.options.filesHint") }}</template>
      </OptionRow>
      <OptionRow :label="t('dialogs.clone.options.branches')">
        <ChoiceLabel><input v-model="c.choices.branches" type="radio" name="branches" value="all" :disabled="c.busy" />{{ t("dialogs.clone.options.allBranches") }}</ChoiceLabel>
        <ChoiceLabel><input v-model="c.choices.branches" type="radio" name="branches" value="one" :disabled="c.busy" />{{ t("dialogs.clone.options.oneBranch") }}</ChoiceLabel>
        <template v-if="c.choices.branches === 'one'">
          <span v-if="!c.source" class="text-muted">{{ t("dialogs.clone.options.pickSourceFirst") }}</span>
          <Skeleton v-else-if="c.headsLoading" class="w-[12rem]" :label="t('dialogs.clone.options.loadingBranches')" :n="1" />
          <DialogSelect v-else-if="c.heads?.branches.length" v-model="c.choices.branch" :disabled="c.busy">
            <SelectOption v-for="b in c.heads.branches" :key="b" :value="b">
              {{ b === c.heads.default ? t("dialogs.clone.options.defaultBranch", { branch: b }) : b }}
            </SelectOption>
          </DialogSelect>
        </template>
        <template v-if="c.choices.branches === 'one' && c.headsError" #hint>
          <span class="text-danger">{{ c.headsError }}</span>
        </template>
      </OptionRow>
      <OptionRow :label="t('dialogs.clone.options.folders')">
        <ChoiceLabel><input v-model="c.choices.folders" type="radio" name="folders" value="all" :disabled="c.busy" />{{ t("dialogs.clone.options.allFolders") }}</ChoiceLabel>
        <ChoiceLabel><input v-model="c.choices.folders" type="radio" name="folders" value="pick" :disabled="c.busy" />{{ t("dialogs.clone.options.pickFolders") }}</ChoiceLabel>
        <template v-if="c.choices.folders === 'pick'" #hint>{{ t("dialogs.clone.options.foldersHint") }}</template>
      </OptionRow>
      <OptionRow :label="t('dialogs.clone.options.submodules')">
        <DialogCheck v-model="c.choices.submodules" :disabled="c.busy">{{ t("dialogs.clone.options.withSubmodules") }}</DialogCheck>
      </OptionRow>
    </div>
  </section>
</template>
