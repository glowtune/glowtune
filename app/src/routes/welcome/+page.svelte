<script lang="ts">
  // The welcome intro + hands-on tutorial, full screen. Shown on the first
  // start, and from Settings → About → "Replay the intro". The animation
  // itself lives in $lib/welcome/intro.js; this page connects it to the app:
  // the real service window, the song that starts playing, and the settings
  // the person switched on along the way.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import "$lib/welcome/intro.css";
  import { MARKUP, startIntro } from "$lib/welcome/intro.js";
  import type { Track, Playback } from "$lib/nowPlaying.svelte";

  let root: HTMLDivElement;

  onMount(() => {
    root.innerHTML = MARKUP;
    const win = getCurrentWindow();
    const unlisten: Promise<UnlistenFn>[] = [];
    let track: Track | null = null;
    let playing = false;
    startIntro({
      real: true,
      // The service window has to come in front of this one.
      openService: async (service: string) => {
        await win.setAlwaysOnTop(false);
        await invoke("open_service", { service });
      },
      toFront: async () => {
        await win.setAlwaysOnTop(true);
        await win.setFocus();
      },
      // Any app counts: Glowtune follows whatever plays.
      onPlaying: (cb: (t: Track) => void) => {
        const check = () => {
          if (playing && track?.title) cb(track);
        };
        unlisten.push(
          listen<Track | null>("np-track", (e) => {
            track = e.payload;
            check();
          }),
          listen<Playback>("np-playback", (e) => {
            playing = e.payload.status === "playing";
            check();
          }),
        );
      },
      // Undo a near-silent volume Windows may have kept for WebView2.
      soundOn: () => invoke("welcome_sound"),
      finish: (choices: { scene: boolean; lyrics: boolean; glow: boolean; theme: string | null }) =>
        invoke("finish_welcome", { choices }),
    });
    return () => unlisten.forEach((u) => u.then((f) => f()));
  });
</script>

<svelte:head><title>Welcome to Glowtune</title></svelte:head>
<div bind:this={root}></div>
