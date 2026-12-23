import { createPinia, setActivePinia } from "pinia";
import { beforeEach, expect, it } from "vitest";
import { useNoticesStore } from "./notices";

beforeEach(() => setActivePinia(createPinia()));

it("a notice about something that went wrong does not make the next one red", () => {
  const notices = useNoticesStore();
  notices.say("Something went wrong", { bad: true });
  expect(notices.bad).toBe(true);
  notices.say("Pushed main");
  expect(notices.bad).toBe(false);
});
