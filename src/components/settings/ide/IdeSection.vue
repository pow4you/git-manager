<script setup lang="ts">
// Box: IDE: the default for all repositories, the one for this repository, a test (opens this
// repository in the IDE that applies) and a new look for installed IDEs, and the IDEs found on
// this computer with version and path.
import { SearchIcon, SquareArrowOutUpRightIcon } from "@lucide/vue";
import { onMounted } from "vue";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import Button from "@/components/ui/Button.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SubTitle from "../fields/SubTitle.vue";
import GlobalIdeBlock from "./GlobalIdeBlock.vue";
import RepoIdeBlock from "./RepoIdeBlock.vue";

const form = useSettingsFormStore();
onMounted(() => form.scan(false));
const TD = "pt-3 pr-13 pb-3 pl-0 align-top";
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.ide") }}</SectionTitle>
    <p class="text-muted">{{ t("settings.ide.intro") }}</p>
    <GlobalIdeBlock />
    <RepoIdeBlock v-if="form.repoName" />
    <div class="flex gap-8 my-13 mx-0">
      <Button v-if="form.repoName" :disabled="form.testing || !form.effective" @click="form.testIde">
        <SquareArrowOutUpRightIcon :size="14" aria-hidden="true" />
        {{
          form.testing
            ? t("settings.ide.opening")
            : t("settings.ide.test", { repo: form.repoName, ide: form.effective?.name ?? "..." })
        }}
      </Button>
      <Button :disabled="form.scanning" :title="t('settings.ide.scanTitle')" @click="form.scan(true)">
        <SearchIcon :size="14" aria-hidden="true" />
        {{ form.scanning ? t("settings.ide.scanning") : t("settings.ide.scan") }}
      </Button>
    </div>
    <SubTitle>{{ t("settings.ide.found") }}</SubTitle>
    <table class="border-collapse w-full">
      <tr v-for="i in form.ides" :key="i.id">
        <td :class="TD">{{ i.name }}</td>
        <td class="text-muted" :class="TD">{{ i.version ?? "" }}</td>
        <td class="font-mono text-12 text-muted break-all" :class="TD" :title="i.path">{{ i.path }}</td>
      </tr>
      <tr v-if="!form.ides.length && !form.scanning">
        <td class="text-muted" :class="TD">{{ t("settings.ide.noneSupported") }}</td>
      </tr>
    </table>
  </section>
</template>
