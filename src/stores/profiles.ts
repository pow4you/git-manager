import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Platform, Profile } from "@/gateway/accounts";
import type { HostKind } from "@/gateway/app";
import type { LoginCode } from "@/format";

/**
 * Settings, Accounts: the profiles (commit name, email and account), the one being
 * edited, and the sign-in under way. Plain state; the accounts view-model (`@/viewmodels/accounts`)
 * fills it.
 */
export const useProfilesStore = defineStore("profiles", () => {
  const profiles = ref<Profile[]>([]);
  /** The ids of the profiles whose account is signed in; null until that is known. */
  const signedIn = ref<string[] | null>(null);
  const editing = ref<Profile | null>(null);
  /** The profile as it was when editing started; edits differ from it until saved or cancelled. */
  const original = ref("");
  const dirty = computed(() => !!editing.value && JSON.stringify(editing.value) !== original.value);
  const busy = ref(false);
  const error = ref<string | null>(null);
  const info = ref<string | null>(null);

  // Connect an account
  const platforms = ref<Platform[]>([]);
  const signingIn = ref(false);
  /** The sign-in under way; without a `url` the platform has not answered yet. */
  const pending = ref<{ id: number; host: string; label: string; url: string; code: string | null } | null>(null);
  /** The account a sign-in just brought, while the page celebrates it; `added` when it is new. */
  const arrived = ref<{ profile: Profile; added: boolean } | null>(null);
  /** The profile whose card appears after that. */
  const landed = ref<string | null>(null);
  /** Why the last sign-in failed, and where. */
  const problem = ref<{ code: Exclude<LoginCode, "cancelled">; details: string; host: string } | null>(null);
  /** "Use another server": open or not, and its fields. */
  const otherOpen = ref(false);
  const otherHost = ref("");
  const otherKind = ref<HostKind>("gitea");
  const token = ref("");
  /** Azure DevOps: the organization the token is for. */
  const organization = ref("");
  /** The profile being made is of an account just signed in to. */
  const fromSignIn = ref(false);
  /** Email addresses offered for the profile being made from a new account. */
  const emailChoices = ref<string[]>([]);

  return { profiles, signedIn, editing, original, dirty, busy, error, info, platforms, signingIn, pending, arrived, landed, problem, otherOpen, otherHost, otherKind, token, organization, fromSignIn, emailChoices };
});
