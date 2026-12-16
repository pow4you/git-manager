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
  <div class="upload">
    <div class="bar"><div :style="{ width: `${percent}%` }" /></div>
    <span class="muted small">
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

<style scoped>
.upload {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
}

.bar {
  height: var(--s5);
  border-radius: var(--s3);
  background: var(--bg-hover);
  overflow: hidden;
}

.bar div {
  height: 100%;
  background: var(--accent);
  transition: width var(--dur) var(--ease-out);
}

.small {
  font-size: var(--fs-sm);
}
</style>
