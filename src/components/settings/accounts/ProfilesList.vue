<script setup lang="ts">
// Box: a bordered list of profiles; what to say when there are none comes in the slot.
import type { Profile } from "@/gateway/accounts";
import ProfileItem from "./ProfileItem.vue";

defineProps<{ profiles: Profile[] }>();
</script>

<template>
  <ul class="list-none mt-0 mx-0 mb-8 p-0 border border-border rounded-8">
    <ProfileItem v-for="p in profiles" :key="p.id" :profile="p" />
    <li v-if="!profiles.length" class="p-8 text-muted"><slot /></li>
  </ul>
</template>
