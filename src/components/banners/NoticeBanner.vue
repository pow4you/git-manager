<script setup lang="ts">
// Box: what the last action did, with a link to the page it is about on its forge (a pull or merge
// request, a new repository) or a follow-up action (restoring stashed changes, say) when it has
// one. Hidden while an error is shown.
import { useNoticesStore } from "@/stores/notices";
import DismissButton from "@/components/ui/DismissButton.vue";
import Button from "@/components/ui/Button.vue";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";

const notices = useNoticesStore();
const github = useGithubStore();
</script>

<template>
  <div v-if="notices.notice && !notices.error" class="flex justify-between gap-13 py-5 px-13 border-b border-border bg-diff-add select-text animate-arrive">
    <span>
      {{ notices.notice }}
      <Button v-if="notices.url" variant="link" @click="github.open(notices.url)">
        {{ t("banners.openOnGithub", { forge: notices.url.includes("gitlab") ? "GitLab" : github.words.forge }) }}
      </Button>
      <Button v-if="notices.action && notices.action.for === notices.notice" variant="link" class="ml-5" @click="notices.action.run()">
        {{ notices.action.label }}
      </Button>
    </span>
    <DismissButton @click="notices.dismissNotice" />
  </div>
</template>
