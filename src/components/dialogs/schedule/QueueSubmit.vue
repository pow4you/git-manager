<script setup lang="ts">
// Element: puts it in the queue.
import { t } from "@/i18n";
import { useSchedule } from "./schedule";

const s = useSchedule();
</script>

<template>
  <button class="primary" type="submit" :disabled="!s.canQueue">
    {{
      s.busy
        ? t("dialogs.schedule.queuing")
        : s.mode === "drip"
          ? t("dialogs.schedule.queueDrip", s.dues.length)
          : t("dialogs.schedule.queue")
    }}
  </button>
</template>
