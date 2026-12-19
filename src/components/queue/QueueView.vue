<script setup lang="ts">
// Box: the Queue view: its title and when queued items run (while the app is open, and through
// Windows Task Scheduler while it is closed, or why that could not be set up); then the items that
// failed and wait for Retry or Cancel, the items waiting for their time or running now, and the
// items that ran, with Clear.
import { BrushCleaningIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import Button from "@/components/ui/Button.vue";
import FailedItem from "./item/FailedItem.vue";
import FinishedItem from "./item/FinishedItem.vue";
import ScheduledItem from "./item/ScheduledItem.vue";

const queue = useQueueStore();

const scheduler = computed(() => {
  const s = queue.state?.scheduler;
  if (!s) return "";
  if (!s.supported) return t("queue.scheduler.unsupported");
  if (s.error) return t("queue.scheduler.error", { error: s.error });
  return s.active ? t("queue.scheduler.active") : t("queue.scheduler.inactive");
});

/** A section's title, with room for an action after it. */
const HEAD = "flex items-center gap-8 mt-13 mx-0 mb-5 text-12 font-semibold text-muted";
</script>

<template>
  <div class="queue flex flex-col min-h-0 min-w-0">
    <header class="pt-13 px-21 pb-8 border-b border-border">
      <h2 class="mt-0 mx-0 mb-5 text-16">{{ t("queue.title") }}</h2>
      <p class="m-0 max-w-[80ch] text-muted">{{ scheduler }}</p>
    </header>
    <div class="flex-1 min-h-0 overflow-y-auto pt-8 px-21 pb-21">
      <p v-if="!queue.items.length" class="py-21 px-0 text-muted">{{ t("queue.empty") }}</p>
      <section v-if="queue.failed.length">
        <h3 :class="HEAD">{{ t("queue.needsAttention") }}</h3>
        <FailedItem v-for="i in queue.failed" :key="i.id" :item="i" />
      </section>
      <section v-if="queue.waiting.length">
        <h3 :class="HEAD">{{ t("queue.scheduled") }}</h3>
        <ScheduledItem v-for="i in queue.waiting" :key="i.id" :item="i" />
      </section>
      <section v-if="queue.done.length">
        <h3 :class="HEAD">
          {{ t("queue.finished") }}
          <Button class="py-0 px-5 text-10 font-normal" :disabled="!!queue.busy" @click="queue.clearFinished">
            <BrushCleaningIcon :size="14" aria-hidden="true" />
            {{ t("queue.clear") }}
          </Button>
        </h3>
        <FinishedItem v-for="i in queue.done" :key="i.id" :item="i" />
      </section>
    </div>
  </div>
</template>
