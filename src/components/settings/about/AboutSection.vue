<script setup lang="ts">
// Box: About: version, git, and where settings, logs and the undo log are kept, as label and value.
import { MessageCircleMoreIcon } from "@lucide/vue";
import { onMounted } from "vue";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import Button from "@/components/ui/Button.vue";
import { useFeedbackStore } from "@/stores/feedback";
import SectionTitle from "../fields/SectionTitle.vue";

const form = useSettingsFormStore();
onMounted(form.loadAbout);
const DD = "m-0 select-text break-all";
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.about") }}</SectionTitle>
    <dl v-if="form.about" class="grid grid-cols-[max-content_1fr] gap-y-5 gap-x-13">
      <dt class="text-muted">{{ t("settings.about.version") }}</dt>
      <dd :class="DD">{{ form.about.version }}</dd>
      <dt class="text-muted">{{ t("settings.about.git") }}</dt>
      <dd :class="DD">{{ form.about.gitVersion }}</dd>
      <dt class="text-muted">{{ t("settings.about.configDir") }}</dt>
      <dd class="font-mono text-12" :class="DD">{{ form.about.configDir }}</dd>
      <dt class="text-muted">{{ t("settings.about.logDir") }}</dt>
      <dd class="font-mono text-12" :class="DD">{{ form.about.logDir }}</dd>
      <dt class="text-muted">{{ t("settings.about.undoLog") }}</dt>
      <dd :class="DD"><span class="font-mono text-12">.git/git-manager/</span> {{ t("settings.about.undoLogWhere") }}</dd>
    </dl>
    <Button class="mt-13" variant="danger" @click="useFeedbackStore().open()"><MessageCircleMoreIcon :size="14" aria-hidden="true" />{{ t("settings.about.feedback") }}</Button>
  </section>
</template>
