<script setup lang="ts">
// Box: one profile: avatar, who it is, in use (or Use for this repository), Edit and Delete.
import type { Profile } from "@/api";
import { useGithubStore } from "@/stores/github";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import DeleteProfileButton from "./DeleteProfileButton.vue";
import EditProfileButton from "./EditProfileButton.vue";
import InUseTag from "./InUseTag.vue";
import ProfileWho from "./ProfileWho.vue";
import UseProfileButton from "./UseProfileButton.vue";

const props = defineProps<{ profile: Profile }>();
const github = useGithubStore();
</script>

<template>
  <li class="profile" :class="{ active: github.identity?.profile === props.profile.id }">
    <AvatarImg :login="props.profile.login || null" :host="props.profile.host" :label="props.profile.label" :size="1.75" />
    <ProfileWho :profile="props.profile" class="grow" />
    <InUseTag v-if="github.identity?.profile === props.profile.id" />
    <UseProfileButton v-else :profile="props.profile" />
    <EditProfileButton :profile="props.profile" />
    <DeleteProfileButton :profile="props.profile" />
  </li>
</template>

<style scoped>
.profile {
  display: flex;
  align-items: center;
  gap: var(--s5);
  padding: var(--s8) var(--s8);
}

.profile + .profile {
  border-top: 0.0625rem solid var(--border);
}

.profile.active {
  background: var(--bg-subtle);
}

.grow {
  flex: 1;
  min-width: 0;
}
</style>
