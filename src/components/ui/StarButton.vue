<script setup lang="ts">
// Element: a star that marks a favourite: filled when on, an outline otherwise. Clicks fall
// through to the caller. The off state is hidden until its row is hovered (the hover group "row",
// see sidebar/rows/SidebarRow; other rows show it through the class "star").
import { StarIcon } from "lucide-vue-next";
import Button from "./Button.vue";

defineProps<{ on: boolean; title: string }>();
</script>

<template>
  <Button
    variant="quiet"
    icon
    class="star size-pill hover:text-star"
    :class="on ? 'visible text-star' : 'invisible text-muted group-hover/row:visible'"
    :title="title"
    :aria-label="title"
    :aria-pressed="on"
  >
    <StarIcon :size="12" :fill="on ? 'currentColor' : 'none'" aria-hidden="true" />
  </Button>
</template>
