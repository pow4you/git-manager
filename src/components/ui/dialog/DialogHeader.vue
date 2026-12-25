<script setup lang="ts">
// Box: a dialog's title, and what goes under it (slot). The title names the dialog for screen
// readers (Reka's DialogTitle), so it sits inside a DialogFrame. The dialog may change the padding
// with a class, and put more than words in the title (slot `title`); paragraphs under the title have no margin unless they set one.
import { DialogTitle } from "reka-ui";
import { useAttrs } from "vue";
import { cn } from "@/cn";

defineOptions({ inheritAttrs: false });
const attrs = useAttrs();

defineProps<{ title: string }>();
</script>

<template>
  <header v-bind="{ ...attrs, class: cn('pt-13 px-21 pb-5 [:where(&)_p]:m-0', attrs.class) }">
    <DialogTitle as="h2" class="mt-0 mx-0 mb-5 text-21 leading-[1.25] [overflow-wrap:anywhere]"><slot name="title">{{ title }}</slot></DialogTitle>
    <slot />
  </header>
</template>
