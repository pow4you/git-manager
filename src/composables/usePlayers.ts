import { computed, onBeforeUnmount, reactive, ref, shallowRef } from "vue";

export type Which = "old" | "new";

/** The old and the new version of a sound or video, played as one: both run together and one is heard. */
export function usePlayers() {
  const players = shallowRef<Record<Which, HTMLMediaElement | null>>({ old: null, new: null });
  const heard = ref<Which>("new");
  const playing = ref(false);
  const time = ref(0);
  const durations = reactive<Record<Which, number>>({ old: 0, new: 0 });
  const duration = computed(() => Math.max(durations.old, durations.new));
  const each = () => (["old", "new"] as const).flatMap((w) => (players.value[w] ? [[w, players.value[w]] as const] : []));

  function hear(which: Which) {
    heard.value = which;
    for (const [w, p] of each()) p.muted = w !== which;
  }
  /** Takes in a player once it knows its length. */
  function add(which: Which, player: HTMLMediaElement) {
    players.value = { ...players.value, [which]: player };
    durations[which] = Number.isFinite(player.duration) ? player.duration : 0;
    hear(players.value.new ? "new" : "old");
  }
  function seek(to: number) {
    time.value = Math.min(duration.value, Math.max(0, to));
    for (const [w, p] of each()) p.currentTime = Math.min(time.value, durations[w]);
  }

  let frame = 0;
  /** The longer one leads; the other is pulled along when it falls behind. */
  function follow() {
    const list = each();
    const lead = list.reduce((a, b) => (durations[b[0]] > durations[a[0]] ? b : a));
    time.value = lead[1].currentTime;
    for (const [w, p] of list) if (p !== lead[1] && time.value < durations[w] && Math.abs(p.currentTime - time.value) > 0.15) p.currentTime = time.value;
    if (lead[1].ended) return pause();
    frame = requestAnimationFrame(follow);
  }
  function pause() {
    cancelAnimationFrame(frame);
    playing.value = false;
    for (const [, p] of each()) p.pause();
  }
  async function play() {
    if (!each().length) return;
    if (time.value >= duration.value - 0.05) seek(0);
    playing.value = true;
    await Promise.allSettled(each().flatMap(([w, p]) => (time.value < durations[w] ? [p.play()] : [])));
    if (playing.value) follow();
  }
  onBeforeUnmount(pause);

  return reactive({ heard, playing, time, duration, durations, hear, add, seek, play, pause, toggle: () => (playing.value ? pause() : void play()) });
}

export type Players = ReturnType<typeof usePlayers>;
