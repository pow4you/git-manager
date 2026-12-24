import { createPinia, setActivePinia } from "pinia";
import { beforeEach, expect, it, vi } from "vitest";

// What the stores need of a browser when they load.
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {}, removeItem: () => {} });
  vi.stubGlobal("window", { addEventListener: () => {}, removeEventListener: () => {} });
});

vi.mock("@/theme", async () => {
  const plain = (await import("@/persisted")).text;
  return { THEME_KEY: "theme", PALETTE_KEY: "palette", themeCodec: plain, paletteCodec: plain };
});

const calls: string[] = [];
let ready = true;
let emails = ["lea@example.invalid"];
let fails: string | null = null;
let profiles: { id: string; login?: string; host?: string }[] = [];
let signedIn: string[] = [];
const account = (host: string) => ({ host, login: "lea", name: "Lea", noreply: "", emails });
const answer = (host: string) => (fails ? Promise.reject(fails) : Promise.resolve(account(host)));

vi.mock("@/gateway/accounts", () => ({
  accountsApi: {
    platforms: async () => [
      { id: "codeberg", label: "Codeberg", host: "codeberg.org", ready },
      { id: "azure", label: "Azure DevOps", host: "dev.azure.com", ready: false },
    ],
    listProfiles: async () => profiles,
    signedIn: async () => signedIn,
    signOut: async (host: string, login: string) => {
      calls.push(`out ${host} ${login}`);
      signedIn = [];
    },
    deleteProfile: async (id: string) => (calls.push(`delete ${id}`), (profiles = profiles.filter((p) => p.id !== id))),
    saveProfile: async (p: object) => (profiles = [...profiles, { ...p, id: "p1" }]),
    startLogin: async (host: string) => (calls.push(`start ${host}`), { id: 4, url: "https://codeberg.org/x", code: null }),
    finishLogin: (id: number) => (calls.push(`finish ${id}`), answer("codeberg.org")),
    cancelLogin: async (id: number) => void calls.push(`cancel ${id}`),
    tokenLogin: (host: string, kind: string, _token: string, organization: string) => (calls.push(`token ${host} ${kind} ${organization}`.trim()), answer(host)),
    addForgeAccount: (host: string) => (calls.push(`helper ${host}`), answer(host)),
  },
}));
vi.mock("./app", () => ({
  useAppVM: () => ({
    openPage: async (url: string) => void calls.push(`open ${url}`),
    saveHost: async (host: string, kind: string) => void calls.push(`rule ${host} ${kind}`),
  }),
}));
vi.mock("./forge", () => ({ useForgeVM: () => ({ identityChanged: () => {}, signInAgain: async () => {} }) }));

const { useAccountsVM } = await import("./accounts");

beforeEach(() => {
  setActivePinia(createPinia());
  calls.length = 0;
  ready = true;
  emails = ["lea@example.invalid"];
  fails = null;
  profiles = [];
});

it("signs in in the browser and saves the account by itself, without a repository open", async () => {
  const vm = useAccountsVM();
  await vm.start();
  await vm.signInOn("codeberg.org");
  expect(calls).toEqual(["start codeberg.org", "open https://codeberg.org/x", "finish 4"]);
  expect(vm.pending).toBeNull();
  expect(vm.arrived).toMatchObject({ login: "lea", host: "codeberg.org", email: "lea@example.invalid" });
  expect([vm.editing, vm.connected]).toEqual([null, []]);
  vm.endArrival();
  expect(vm.arrived).toBeNull();
  expect(vm.landed).toBe("p1");
  expect(vm.connected).toHaveLength(1);
});

it("cancels a sign-in the platform has not answered yet", async () => {
  const vm = useAccountsVM();
  await vm.start();
  const signIn = vm.signInOn("codeberg.org");
  expect(vm.pending).toMatchObject({ url: "" });
  vm.cancelSignIn();
  await signIn;
  expect(calls).toEqual(["start codeberg.org", "cancel 4"]);
  expect([vm.problem, vm.arrived, vm.signingIn]).toEqual([null, null, false]);
});

it("greets an account it knows without adding it again", async () => {
  const vm = useAccountsVM();
  await vm.start();
  await vm.signInOn("codeberg.org");
  vm.endArrival();
  await vm.signInOn("codeberg.org");
  expect(vm.arrived).toMatchObject({ id: "p1" });
  expect(vm.connected).toHaveLength(1);
});

it("asks for the details when no email address comes with the account", async () => {
  const vm = useAccountsVM();
  await vm.start();
  emails = [];
  await vm.signInOn("codeberg.org");
  expect(vm.arrived).toBeNull();
  expect(vm.fromSignIn).toBe(true);
  vm.editing!.email = "lea@example.invalid";
  expect(await vm.save()).toBe(true);
  expect(vm.connected).toHaveLength(1);
});

it("offers an access token where the browser cannot sign in", async () => {
  ready = false;
  const vm = useAccountsVM();
  await vm.start();
  await vm.signInOn("codeberg.org");
  expect(calls).toEqual([]);
  expect([vm.otherOpen, vm.otherHost]).toEqual([true, "codeberg.org"]);
  expect(vm.tokenPage).toBe("https://codeberg.org/user/settings/applications");
});

it("signs out, shows it, and deletes the sign-in with the last profile that uses it", async () => {
  const card = (id: string) => ({ id, label: id, name: "Lea", email: "lea@example.invalid", login: "lea", host: "codeberg.org" });
  profiles = [card("p1"), card("p2")];
  signedIn = ["p1", "p2"];
  const vm = useAccountsVM();
  await vm.start();
  await vm.signOut(card("p1"));
  expect(vm.isSignedIn(card("p1"))).toBe(false);
  calls.length = 0;
  await vm.remove(card("p1"));
  await vm.remove(card("p2"));
  expect(calls).toEqual(["delete p1", "out codeberg.org lea", "delete p2"]);
});

it("asks for the organization a token is for on Azure DevOps", async () => {
  const vm = useAccountsVM();
  await vm.start();
  await vm.signInOn("dev.azure.com");
  expect([vm.otherRuns, vm.tokenPage]).toEqual(["azure", null]);
  vm.organization = "fabrikam";
  expect(vm.tokenPage).toBe("https://dev.azure.com/fabrikam/_usersSettings/tokens");
  vm.token = "tok";
  await vm.signInOther();
  expect(calls).toEqual(["token dev.azure.com azure fabrikam"]);
  expect([vm.token, vm.organization]).toEqual(["", ""]);
});

it("says why a sign-in failed, but not when the user stopped it", async () => {
  const vm = useAccountsVM();
  await vm.start();
  fails = "login-offline: no route";
  await vm.signInOn("codeberg.org");
  expect(vm.problem).toEqual({ code: "offline", details: "no route", host: "codeberg.org" });
  fails = "login-cancelled: ";
  await vm.signInOn("codeberg.org");
  expect(vm.problem).toBeNull();
  fails = "something else";
  await vm.signInOn("codeberg.org");
  expect(vm.problem).toEqual({ code: "other", details: "something else", host: "codeberg.org" });
});

it("remembers what runs on a server only once the sign-in worked", async () => {
  const vm = useAccountsVM();
  await vm.start();
  vm.openOther("https://Git.Example.org/");
  vm.token = "tok";
  fails = "login-bad-token: ";
  await vm.signInOther();
  expect(calls).toEqual(["token git.example.org gitea"]);
  expect([vm.otherOpen, vm.token]).toEqual([true, "tok"]);
  fails = null;
  await vm.signInOther();
  expect(calls[calls.length - 1]).toBe("rule git.example.org gitea");
  expect([vm.otherOpen, vm.token]).toEqual([false, ""]);
});
