<script setup lang="ts">
// Box: the chosen version: its message, its files, each with a button that brings back only that
// one, and what is different from the version before or from the change now.
import { ArchiveRestoreIcon, HistoryIcon } from "@lucide/vue";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import PatchText from "./PatchText.vue";
import { useChangeHistory } from "./changeHistory";

const d = useChangeHistory();
</script>

<template>
  <div class="flex flex-col min-w-0 min-h-0 gap-8">
    <template v-if="d.version">
      <header class="flex items-center gap-8">
        <div class="flex-1 min-w-0">
          <h3 class="m-0 text-13 font-semibold truncate" :title="d.version.subject">{{ d.version.subject || t("dialogs.changeHistory.version", { number: d.version.number }) }}</h3>
          <Button v-if="d.version.on.length" variant="link" type="button" class="font-mono text-12" :title="t('dialogs.changeHistory.goTo')" @click="d.goTo(d.version.hash)">{{ shortSha(d.version.hash) }}</Button>
          <span v-else class="font-mono text-12 text-muted">{{ shortSha(d.version.hash) }}</span>
        </div>
        <span v-if="d.version.hash === d.here?.hash" class="text-12 text-muted">{{ t("dialogs.changeHistory.isNow") }}</span>
        <Button v-else-if="!d.version.gone" type="button" :disabled="!!d.blocked || d.checking" :title="d.blocked" @click="d.restore(d.version)">
          <HistoryIcon :size="14" aria-hidden="true" />{{ t("dialogs.changeHistory.restoreVersion") }}
        </Button>
      </header>
      <p v-if="d.version.gone" class="m-0 text-muted">{{ t("dialogs.changeHistory.goneText") }}</p>
      <template v-else>
        <ul class="flex-none list-none m-0 p-0 max-h-[9rem] overflow-auto border border-border rounded-8">
          <li v-for="f in d.files" :key="f.path" class="flex items-center gap-8 min-h-row px-8 [&+&]:border-t border-border">
            <span class="flex-1 min-w-0 truncate font-mono text-12" :title="f.path">{{ f.path }}</span>
            <Button
              v-if="d.version.hash !== d.here?.hash"
              variant="quiet"
              type="button"
              class="flex-none py-2 px-5 text-12"
              :disabled="!!d.blocked || d.checking"
              :title="d.blocked ?? t('dialogs.changeHistory.restoreFileTitle')"
              @click="d.restore(d.version, f)"
            >
              <ArchiveRestoreIcon :size="12" aria-hidden="true" />{{ t("dialogs.changeHistory.restore") }}
            </Button>
          </li>
        </ul>
        <div class="flex gap-5" role="tablist">
          <Button v-for="v in d.views" :key="v" variant="tab" type="button" role="tab" class="py-3 px-8 text-12" :active="d.view === v" :aria-selected="d.view === v" @click="d.view = v">
            {{ t(`dialogs.changeHistory.view.${v}`, { number: d.numberOf(d.version.from) }) }}
          </Button>
        </div>
        <PatchText class="flex-1 min-h-0" :shown="d.text" :between="d.view !== 'patch'" />
      </template>
    </template>
  </div>
</template>
