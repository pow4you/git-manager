<script setup lang="ts">
// Element: how far the upload is: a bar for the file being sent, and which file of how many.
import { computed } from "vue";
import type { UploadProgress } from "@/api";
import { formatSize } from "@/cloneOptions";
import { t } from "@/i18n";

const props = defineProps<{ progress: UploadProgress }>();
const percent = computed(() => {
  const p = props.progress;
  return p.total ? Math.round((100 * p.sent) / p.total) : 0;
});
</script>

<template>
  <div class="flex flex-col gap-5">
    <div class="h-5 rounded-[var(--s3)] bg-bg-hover overflow-hidden">
      <div class="h-full bg-accent transition-[width] duration-333" :style="{ width: `${percent}%` }" />
    </div>
    <span class="text-12 text-muted">
      {{
        t("dialogs.attachFiles.progress", {
          file: progress.file,
          n: progress.index + 1,
          count: progress.count,
          sent: formatSize(progress.sent),
          total: formatSize(progress.total),
        })
      }}
    </span>
  </div>
</template>
