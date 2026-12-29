<script lang="ts">
  import type { Session } from './session.svelte';
  import Details from './ui/Details.svelte';
  import Header from './ui/Header.svelte';
  import { leave, rise } from './ui/motion';
  import Needs from './ui/Needs.svelte';
  import Pins from './ui/Pins.svelte';
  import Plan from './ui/Plan.svelte';
  import Timeline from './ui/Timeline.svelte';

  let { session }: { session: Session } = $props();
  const world = (canvas: HTMLCanvasElement) => session.open(canvas);
</script>

<main>
  <canvas {@attach world} tabindex="0" aria-label="The town in 3D. Areas where an agent is working are in color. Drag, scroll or use the arrow keys to look around."></canvas>
  <div class={["shade", { on: session.ready && session.screen === 'boss' }]}></div>
  {#if session.ready}
    {#if !session.broken}<Pins {session} />{/if}
    {#if session.screen === 'map'}
      <Timeline {session} />
      <Details {session} />
    {:else}
      <div class="boss">
        <Needs {session} />
        <Plan {session} />
      </div>
    {/if}
    <Header {session} />
  {/if}
  {#if session.broken && session.screen === 'map'}<p class="note glass" role="status">The 3D map needs WebGL 2, and it’s turned off on this PC</p>{/if}
  {#if session.failed}
    <p class="note glass" role="alert" in:rise out:leave>{session.failed}<button class="btn small" onclick={() => (session.failed = '')}>OK</button></p>
  {/if}
</main>

<style>
  main { position: relative; height: 100%; overflow: hidden; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; touch-action: none; cursor: grab; }
  canvas:active { cursor: grabbing; }
  canvas:focus-visible { outline-offset: -3px; }
  .shade { position: absolute; inset: 0 0 auto; height: 110px; pointer-events: none; opacity: 0; transition: opacity 0.28s; background: linear-gradient(rgb(17 18 20 / 0.85), rgb(17 18 20 / 0)); }
  .shade.on { opacity: 1; }
  .boss { position: absolute; inset: 0; pointer-events: none; }
  .boss > :global(*) { pointer-events: auto; }
  @media (max-width: 860px) {
    .boss { top: 160px; padding: 0 var(--edge) 16px; overflow: auto; pointer-events: auto; }
    .boss > :global(*) { position: static; width: auto; max-width: none; max-height: none; margin-bottom: 12px; }
  }
  .note { position: absolute; z-index: 5; left: 50%; top: 50%; translate: -50% -50%; padding: 14px 18px; display: flex; gap: 14px; align-items: center; }
</style>
