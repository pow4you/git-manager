<script setup lang="ts">
// Element: the end of a long file list so far. The next rows load when it scrolls into view; a
// click does the same.
import { onBeforeUnmount, onMounted, ref } from "vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";

defineProps<{ left: number }>();
const emit = defineEmits<{ more: [] }>();

const el = ref<HTMLElement | null>(null);
let seen: IntersectionObserver | undefined;
onMounted(() => {
  seen = new IntersectionObserver((entries) => entries.some((e) => e.isIntersecting) && emit("more"));
  if (el.value) seen.observe(el.value);
});
onBeforeUnmount(() => seen?.disconnect());
</script>

<template>
  <li ref="el" role="none" class="px-13 py-2">
    <Button variant="link" class="text-12" tabindex="-1" @click="emit('more')">{{ t("files.more", { n: left.toLocaleString() }, left) }}</Button>
  </li>
</template>
