<script setup lang="ts">
// Box: the usual dialog: frame, title (and the `head` slot under it), a padded body (slot), the
// error, how far along its work is, and the footer with a note (slot `note`) and buttons (slot `footer`). Escape and a click
// on the backdrop close it unless it is busy.
//
// A failure is made hard to miss: each new error shakes the dialog once. With `failedTitle` the
// title says what failed ("Update failed") and the error itself goes small under the body,
// while the dialog's buttons offer the way out (Retry, the download page): the headline and the
// fix up front, the details below.
import { computed, ref, watch } from "vue";
import DialogProgress from "@/components/progress/DialogProgress.vue";
import DialogError from "./DialogError.vue";
import DialogFooter from "./DialogFooter.vue";
import DialogFrame from "./DialogFrame.vue";
import DialogHeader from "./DialogHeader.vue";

const props = defineProps<{
  title: string;
  /** For screen readers, when it says more than the title. */
  label?: string;
  busy?: boolean;
  error?: string | null;
  /** In rem; the dialog never gets wider than 94vw. */
  width?: number;
  /** The title while `error` is set. */
  failedTitle?: string;
}>();
const emit = defineEmits<{ close: [] }>();

const shake = ref(0);
watch(
  () => props.error,
  (now, before) => {
    if (now && now !== before) shake.value++;
  },
);
const shownTitle = computed(() => (props.error && props.failedTitle ? props.failedTitle : props.title));
</script>

<template>
  <DialogFrame :label="label ?? shownTitle" :busy="busy" :width="width" :shake="shake" @close="emit('close')">
    <DialogHeader :title="shownTitle" :class="error && failedTitle && '[&_h2]:text-danger'"><slot name="head" /></DialogHeader>
    <!-- Paragraphs in the body are spaced unless they set their own margin. -->
    <div class="overflow-auto pt-5 px-21 pb-13 [:where(&)_p]:mt-0 [:where(&)_p]:mb-8">
      <slot />
    </div>
    <DialogError :error="error" :small="!!failedTitle" />
    <DialogProgress :busy="busy" />
    <DialogFooter>
      <template #note><slot name="note" /></template>
      <slot name="footer" />
    </DialogFooter>
  </DialogFrame>
</template>
