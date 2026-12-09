<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { AboutInfo, Ide, IdeChoice, Identity, Settings } from "../api";
import { api, errorText } from "../api";
import ProfilesPanel from "./ProfilesPanel.vue";

export type SettingsSection = "general" | "ide" | "accounts" | "about";

const props = defineProps<{
  repo: string;
  repoName: string;
  settings: Settings;
  identity: Identity | null;
  section: SettingsSection;
  /** Closing was tried with unsaved edits. */
  blocked: boolean;
}>();
const emit = defineEmits<{
  save: [settings: Settings];
  section: [section: SettingsSection];
  identity: [identity: Identity];
  dirty: [dirty: boolean];
  leave: [];
  stay: [];
}>();

const THEMES: { id: Settings["theme"]; label: string }[] = [
  { id: "system", label: "System" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

const SECTIONS: { id: SettingsSection; label: string }[] = [
  { id: "general", label: "General" },
  { id: "ide", label: "IDE" },
  { id: "accounts", label: "Accounts" },
  { id: "about", label: "About" },
];

const ides = ref<Ide[]>([]);
const scanning = ref(false);
const about = ref<AboutInfo | null>(null);
const message = ref<{ text: string; error: boolean } | null>(null);
const testing = ref(false);
watch(
  () => props.section,
  () => (message.value = null),
);

async function scan(rescan: boolean) {
  scanning.value = true;
  try {
    ides.value = await api.detectIdes(rescan);
  } catch (e) {
    message.value = { text: errorText(e), error: true };
  } finally {
    scanning.value = false;
  }
}

onMounted(async () => {
  void scan(false);
  try {
    about.value = await api.aboutInfo();
  } catch {
    /* About is informational only. */
  }
});

// ----- General -----

function update(patch: Partial<Settings>) {
  emit("save", { ...patched(), ...patch });
}

// ----- Text fields: edited as drafts, saved on Enter or when the field loses focus -----

type Drafts = { staleDays: number; globalName: string; globalCommand: string; repoName: string; repoCommand: string };

function savedValues(s: Settings): Drafts {
  const own = s.repoIde[repoKeyIn(s)];
  return {
    staleDays: s.staleDays,
    globalName: s.ide?.id === "custom" ? s.ide.name : "",
    globalCommand: s.ide?.id === "custom" ? s.ide.command ?? "" : "",
    repoName: own?.id === "custom" ? own.name : "",
    repoCommand: own?.id === "custom" ? own.command ?? "" : "",
  };
}

const drafts = ref<Drafts>(savedValues(props.settings));
// After a save, refresh only the drafts that were not being edited.
watch(
  () => props.settings,
  (now, old) => {
    const before = savedValues(old);
    const after = savedValues(now);
    const d = { ...drafts.value };
    for (const k of Object.keys(d) as (keyof Drafts)[]) if (d[k] === before[k]) (d as Record<string, unknown>)[k] = after[k];
    drafts.value = d;
  },
);

const validDays = (d: number) => Number.isFinite(d) && Math.round(d) >= 1 && Math.round(d) <= 3650;

const dirtyFields = computed(() => {
  const saved = savedValues(props.settings);
  return (Object.keys(saved) as (keyof Drafts)[]).filter((k) => drafts.value[k] !== saved[k]);
});
const profilesDirty = ref(false);
const dirtyWhere = computed(() => {
  const out: string[] = [];
  if (dirtyFields.value.includes("staleDays")) out.push("General: stale remote branches");
  if (dirtyFields.value.some((k) => k.startsWith("global"))) out.push("IDE: default custom command");
  if (dirtyFields.value.some((k) => k.startsWith("repo"))) out.push(`IDE: custom command for ${props.repoName}`);
  if (profilesDirty.value) out.push("Accounts: profile being edited");
  return out;
});
watch(
  () => dirtyWhere.value.length > 0,
  (d) => emit("dirty", d),
);

/** Saved settings with every valid draft applied. */
function patched(): Settings {
  const s = props.settings;
  const d = drafts.value;
  const next: Settings = { ...s, repoIde: { ...s.repoIde } };
  if (validDays(d.staleDays)) next.staleDays = Math.round(d.staleDays);
  if (s.ide?.id === "custom")
    next.ide = { ...s.ide, name: d.globalName.trim() || "custom command", command: d.globalCommand };
  const own = s.repoIde[repoKey.value];
  if (own?.id === "custom")
    next.repoIde[repoKey.value] = { ...own, name: d.repoName.trim() || "custom command", command: d.repoCommand };
  return next;
}

function commitDrafts() {
  if (!validDays(drafts.value.staleDays)) drafts.value = { ...drafts.value, staleDays: props.settings.staleDays };
  if (dirtyFields.value.length) emit("save", patched());
}

const profilesPanel = ref<InstanceType<typeof ProfilesPanel> | null>(null);

async function saveAndLeave() {
  commitDrafts();
  if (profilesPanel.value && !(await profilesPanel.value.save())) {
    emit("section", "accounts");
    return;
  }
  emit("leave");
}

function discardAndLeave() {
  drafts.value = savedValues(props.settings);
  profilesPanel.value?.discard();
  emit("leave");
}

// ----- IDE -----

/** Option value for a choice: a detected IDE id, `custom`, or `` for the fallback. */
const valueOf = (c: IdeChoice | null | undefined) => c?.id ?? "";

function choiceFor(value: string, command: string | null): IdeChoice | null {
  if (!value) return null;
  if (value === "custom") return { id: "custom", name: "custom command", path: null, command: command ?? "" };
  const ide = ides.value.find((i) => i.id === value);
  return ide ? { id: ide.id, name: ide.name, path: ide.path, command: null } : null;
}

function repoKeyIn(s: Settings) {
  return Object.keys(s.repoIde).find((k) => k.toLowerCase() === props.repo.toLowerCase()) ?? props.repo;
}
const repoKey = computed(() => repoKeyIn(props.settings));
const repoChoice = computed(() => props.settings.repoIde[repoKey.value] ?? null);

const fallbackName = computed(() => {
  const ws = ides.value.find((i) => i.id === "webstorm") ?? ides.value[0];
  return ws ? ws.name : "none found";
});

function setGlobal(value: string) {
  update({ ide: choiceFor(value, props.settings.ide?.command ?? null) });
}


function setRepo(value: string) {
  const map = { ...patched().repoIde };
  const c = choiceFor(value, repoChoice.value?.command ?? null);
  if (c) map[repoKey.value] = c;
  else delete map[repoKey.value];
  update({ repoIde: map });
}



/** The choice that applies to this repo right now (what "Open in ..." uses). */
const effective = computed<IdeChoice | null>(
  () => repoChoice.value ?? props.settings.ide ?? choiceFor(ides.value.find((i) => i.id === "webstorm")?.id ?? ides.value[0]?.id ?? "", null),
);

async function test() {
  const c = effective.value;
  if (!c) return;
  testing.value = true;
  message.value = null;
  try {
    await api.testIde(props.repo, c);
    message.value = { text: `Opened ${props.repoName} in ${c.name}.`, error: false };
  } catch (e) {
    message.value = { text: errorText(e), error: true };
  } finally {
    testing.value = false;
  }
}

const missing = (c: IdeChoice | null) => !!c && c.id !== "custom" && !ides.value.some((i) => i.path === c.path);
</script>

<template>
  <div class="settings">
    <nav class="sections">
      <button
        v-for="s in SECTIONS"
        :key="s.id"
        :class="{ active: section === s.id }"
        @click="emit('section', s.id)"
      >
        {{ s.label }}
      </button>
    </nav>

    <div class="content">
      <div v-if="blocked && dirtyWhere.length" class="unsaved" role="alert">
        <div>
          <strong>Unsaved changes</strong>
          <ul>
            <li v-for="w in dirtyWhere" :key="w">{{ w }}</li>
          </ul>
        </div>
        <div class="unsaved-actions">
          <button class="primary" @click="saveAndLeave">Save and close</button>
          <button @click="discardAndLeave">Discard</button>
          <button @click="emit('stay')">Keep editing</button>
        </div>
      </div>
      <p v-if="message" class="message" :class="{ error: message.error }">{{ message.text }}</p>

      <section v-show="section === 'general'">
        <h2>General</h2>
        <div class="row">
          <span class="label">Theme</span>
          <span class="segmented" role="radiogroup" aria-label="Theme">
            <button
              v-for="t in THEMES"
              :key="t.id"
              role="radio"
              :aria-checked="settings.theme === t.id"
              :class="{ on: settings.theme === t.id }"
              @click="update({ theme: t.id })"
            >
              {{ t.label }}
            </button>
          </span>
        </div>
        <label class="row">
          <span class="label">Stale remote branches</span>
          <span>
            no commits for
            <input
              v-model.number="drafts.staleDays"
              class="num"
              type="number"
              min="1"
              max="3650"
              @change="commitDrafts"
              @keydown.enter="commitDrafts"
            />
            days
          </span>
          <span class="hint muted">Marks branches as stale in the sidebar and preselects them in Clean up.</span>
        </label>
        <label class="row check">
          <input
            type="checkbox"
            :checked="settings.refreshOnFocus"
            @change="update({ refreshOnFocus: ($event.target as HTMLInputElement).checked })"
          />
          <span>Reload branches, history and changes when the window gets focus</span>
        </label>
        <label class="row check">
          <input
            type="checkbox"
            :checked="settings.githubOnFocus"
            :disabled="!settings.refreshOnFocus"
            @change="update({ githubOnFocus: ($event.target as HTMLInputElement).checked })"
          />
          <span>Also reload pull requests and checks (at most every two minutes)</span>
        </label>
      </section>

      <section v-show="section === 'ide'">
        <h2>IDE</h2>
        <p class="muted">Files, diffs and conflicts open here. Double-click a line in a diff to open the file at that line.</p>

        <div class="ide-block">
          <h3>Default for all repositories</h3>
          <select :value="valueOf(settings.ide)" @change="setGlobal(($event.target as HTMLSelectElement).value)">
            <option value="">Automatic ({{ fallbackName }})</option>
            <option v-for="i in ides" :key="i.id" :value="i.id">
              {{ i.name }}{{ i.version ? ` ${i.version}` : "" }}
            </option>
            <option value="custom">Custom command...</option>
          </select>
          <p v-if="missing(settings.ide)" class="error small">
            {{ settings.ide?.name }} was not found at {{ settings.ide?.path }} any more. Choose it again.
          </p>
          <template v-if="settings.ide?.id === 'custom'">
            <label class="row">
              <span class="label">Name</span>
              <input v-model="drafts.globalName" @change="commitDrafts" @keydown.enter="commitDrafts" />
            </label>
            <label class="row">
              <span class="label">Command</span>
              <input
                class="mono"
                v-model="drafts.globalCommand"
                placeholder='"C:\Tools\editor.exe" {repo} --goto {file}:{line}'
                spellcheck="false"
                @change="commitDrafts"
                @keydown.enter="commitDrafts"
              />
            </label>
            <p class="hint muted">
              <span class="mono">{repo}</span>, <span class="mono">{file}</span> and <span class="mono">{line}</span>
              are filled in. When only the repo is opened, words with {file} or {line} (and a flag right before them)
              are left out.
            </p>
          </template>
        </div>

        <div class="ide-block">
          <h3>For {{ repoName }}</h3>
          <select :value="valueOf(repoChoice)" @change="setRepo(($event.target as HTMLSelectElement).value)">
            <option value="">Use the default</option>
            <option v-for="i in ides" :key="i.id" :value="i.id">
              {{ i.name }}{{ i.version ? ` ${i.version}` : "" }}
            </option>
            <option value="custom">Custom command...</option>
          </select>
          <p v-if="missing(repoChoice)" class="error small">
            {{ repoChoice?.name }} was not found at {{ repoChoice?.path }} any more. Choose it again.
          </p>
          <template v-if="repoChoice?.id === 'custom'">
            <label class="row">
              <span class="label">Name</span>
              <input v-model="drafts.repoName" @change="commitDrafts" @keydown.enter="commitDrafts" />
            </label>
            <label class="row">
              <span class="label">Command</span>
              <input
                class="mono"
                v-model="drafts.repoCommand"
                spellcheck="false"
                @change="commitDrafts"
                @keydown.enter="commitDrafts"
              />
            </label>
          </template>
        </div>

        <div class="test">
          <button :disabled="testing || !effective" @click="test">
            {{ testing ? "Opening..." : `Test: open ${repoName} in ${effective?.name ?? "..."}` }}
          </button>
          <button :disabled="scanning" title="Look for installed IDEs again" @click="scan(true)">
            {{ scanning ? "Scanning..." : "Scan again" }}
          </button>
        </div>

        <h3>Found on this computer</h3>
        <table class="found">
          <tr v-for="i in ides" :key="i.id">
            <td>{{ i.name }}</td>
            <td class="muted">{{ i.version ?? "" }}</td>
            <td class="mono muted path" :title="i.path">{{ i.path }}</td>
          </tr>
          <tr v-if="!ides.length && !scanning">
            <td class="muted">No supported IDE found. Use a custom command.</td>
          </tr>
        </table>
      </section>

      <section v-show="section === 'accounts'">
        <h2>Accounts</h2>
        <ProfilesPanel
          ref="profilesPanel"
          :repo="repo"
          :repo-name="repoName"
          :identity="identity"
          @changed="emit('identity', $event)"
          @dirty="profilesDirty = $event"
        />
      </section>

      <section v-show="section === 'about'">
        <h2>About</h2>
        <dl v-if="about">
          <dt>Version</dt>
          <dd>{{ about.version }}</dd>
          <dt>git</dt>
          <dd>{{ about.gitVersion }}</dd>
          <dt>Settings and profiles</dt>
          <dd class="mono">{{ about.configDir }}</dd>
          <dt>Undo log</dt>
          <dd><span class="mono">.git/git-manager/</span> in each repository</dd>
        </dl>
      </section>
    </div>
  </div>
</template>

<style scoped>
.settings {
  display: grid;
  grid-template-columns: 160px minmax(0, 1fr);
  min-height: 0;
}

.sections {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 12px 8px;
  border-right: 1px solid var(--border);
}

.sections button {
  text-align: left;
  border-color: transparent;
  background: transparent;
}

.sections button.active {
  background: var(--bg-subtle);
  border-color: var(--border);
  font-weight: 600;
}

.content {
  overflow: auto;
  padding: 12px 24px 24px;
  max-width: 760px;
}

h2 {
  margin: 4px 0 12px;
  font-size: 16px;
}

h3 {
  margin: 16px 0 6px;
  font-size: 13px;
}

.row {
  display: grid;
  grid-template-columns: 180px minmax(0, 1fr);
  align-items: center;
  gap: 4px 12px;
  margin: 8px 0;
}

.row .hint {
  grid-column: 2;
}

.row.check {
  display: flex;
  gap: 8px;
}

.label {
  color: var(--text-muted);
}

input:not([type="checkbox"]),
select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 4px 8px;
  user-select: text;
}

select {
  min-width: 260px;
}

.num {
  width: 72px;
  margin: 0 4px;
}

.hint,
.small {
  font-size: 12px;
}

.ide-block {
  padding: 4px 0 8px;
}

.test {
  display: flex;
  gap: 8px;
  margin: 12px 0;
}

.found {
  border-collapse: collapse;
  width: 100%;
}

.found td {
  padding: 3px 12px 3px 0;
  vertical-align: top;
}

.path {
  font-size: 12px;
  word-break: break-all;
}

dl {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 6px 16px;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  user-select: text;
  word-break: break-all;
}

.segmented {
  display: inline-flex;
  justify-self: start;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 2px;
  gap: 2px;
  background: var(--bg-subtle);
}

.segmented button {
  border-color: transparent;
  background: transparent;
  padding: 2px 12px;
}

.segmented button.on {
  background: var(--bg);
  border-color: var(--border);
  font-weight: 600;
}

.unsaved {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 16px;
  margin: 0 0 12px;
  padding: 10px 12px;
  border: 1px solid var(--danger);
  border-radius: var(--radius);
  background: var(--diff-del);
}

.unsaved ul {
  margin: 4px 0 0;
  padding-left: 18px;
}

.unsaved-actions {
  display: flex;
  gap: 6px;
  flex-shrink: 0;
}

.message {
  padding: 6px 10px;
  border-radius: var(--radius);
  background: var(--diff-add);
  user-select: text;
}

.message.error,
.error {
  color: var(--danger);
}

.message.error {
  background: var(--diff-del);
}
</style>
