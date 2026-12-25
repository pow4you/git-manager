<script setup lang="ts">
// Box: IDE: the default for all repositories, the one for this repository, and the IDEs found on this
// computer with version and path, with a new look for them.
import { SearchIcon } from "@lucide/vue";
import { onMounted } from "vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingNote from "../fields/SettingNote.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import GlobalIdeBlock from "./GlobalIdeBlock.vue";
import RepoIdeBlock from "./RepoIdeBlock.vue";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;
onMounted(() => form.scan(false));
</script>

<template>
  <section>
    <SectionTitle :hint="t('settings.ide.intro')">{{ t("settings.sections.ide") }}</SectionTitle>
    <GlobalIdeBlock />
    <RepoIdeBlock v-if="form.repoName" />
    <SettingsGroup :title="t('settings.ide.found')">
      <template #aside>
        <Button :disabled="form.scanning" @click="form.scan(true)">
          <SearchIcon :size="14" aria-hidden="true" />
          {{ form.scanning ? t("settings.ide.scanning") : t("settings.ide.scan") }}
        </Button>
      </template>
      <SettingRow v-for="i in form.ides" :key="i.id" :label="i.name" :hint="i.path" div>
        <span class="text-muted">{{ i.version ?? "" }}</span>
      </SettingRow>
      <SettingNote v-if="!form.ides.length && !form.scanning" class="my-8">{{ t("settings.ide.noneSupported") }}</SettingNote>
    </SettingsGroup>
  </section>
</template>
