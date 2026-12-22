import { defineStore } from "pinia";
import { ref } from "vue";
import type { Author } from "@/gateway/forge";

/**
 * Accounts of commit authors, for their pictures, by lower-case email. Plain state; the forge
 * view-model (`@/viewmodels/forge`) asks for the rows in view and fills it.
 */
export const useAuthorsStore = defineStore("authors", () => {
  const logins = ref<Record<string, Author>>({});
  return { logins };
});
