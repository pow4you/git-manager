import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Profile } from "@/gateway/accounts";

/**
 * Settings, Accounts: the profiles (commit name, email and GitHub or GitLab account), the one being
 * edited, and the Add account form. Plain state; the accounts view-model (`@/viewmodels/accounts`)
 * fills it.
 */
export const useProfilesStore = defineStore("profiles", () => {
  const profiles = ref<Profile[]>([]);
  const editing = ref<Profile | null>(null);
  /** The profile as it was when editing started; edits differ from it until saved or cancelled. */
  const original = ref("");
  const dirty = computed(() => !!editing.value && JSON.stringify(editing.value) !== original.value);
  const busy = ref(false);
  const error = ref<string | null>(null);
  const info = ref<string | null>(null);

  // Add GitHub or GitLab account
  const signingIn = ref(false);
  const showSignIn = ref(false);
  const loginHint = ref("");
  /** The host to sign in on; github.com when empty. */
  const hostHint = ref("github.com");
  /** Email addresses offered for the profile being made from a new account. */
  const emailChoices = ref<string[]>([]);

  return { profiles, editing, original, dirty, busy, error, info, signingIn, showSignIn, loginHint, hostHint, emailChoices };
});
