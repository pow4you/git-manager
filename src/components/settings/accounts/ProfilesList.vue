<script setup lang="ts">
// Box: a list of profiles, each a card; what to say when there are none comes in the slot. A deleted
// one slides out to the right, and everything below springs up into its place.
import { ref } from "vue";
import type { Profile } from "@/gateway/accounts";
import { springUp } from "@/springUp";
import ProfileItem from "./ProfileItem.vue";

defineProps<{ profiles: Profile[] }>();
/** While a card slides out, so it does not make the page scroll sideways. */
const leaving = ref(0);

function leave(el: Element) {
  leaving.value++;
  void springUp(el.closest<HTMLElement>(".settings") ?? document.body);
}
</script>

<template>
  <TransitionGroup
    tag="ul"
    class="relative list-none flex flex-col gap-5 mt-0 mx-0 mb-8 p-0"
    :class="leaving && 'overflow-x-clip'"
    leave-active-class="absolute inset-x-0 pointer-events-none transition duration-333"
    leave-to-class="translate-x-[8rem] opacity-0"
    @before-leave="leave"
    @after-leave="leaving--"
  >
    <ProfileItem v-for="p in profiles" :key="p.id" :profile="p" />
    <li v-if="!profiles.length" key="none" class="p-8 text-muted border border-border rounded-8 animate-fade"><slot /></li>
  </TransitionGroup>
</template>
