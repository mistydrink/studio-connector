<script lang="ts">
  import { untrack } from 'svelte';
  import type { Session } from '../session.svelte';
  import { TownView } from '../world/view.svelte';
  import Pins from './Pins.svelte';

  let { session }: { session: Session } = $props();
  const view = untrack(() => new TownView(session));
  const canvas = (el: HTMLCanvasElement) => untrack(() => view.open(el));
</script>

<canvas {@attach canvas} tabindex="0" aria-label="The town in 3D. Areas where an agent is working are in color. Drag, scroll or use the arrow keys to look around."></canvas>
{#if view.shown && !view.broken}<Pins {session} {view} />{/if}
{#if view.broken && session.screen === 'map'}
  <p class="glass" role="status">The 3D map needs WebGL 2, and it’s turned off on this PC<button class="btn small" onclick={() => session.useMap('mind')}>Use the mind map</button></p>
{/if}

<style>
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; touch-action: none; cursor: grab; animation: in 0.3s; }
  canvas:active { cursor: grabbing; }
  canvas:focus-visible { outline-offset: -3px; }
  p { position: absolute; z-index: 5; left: var(--edge); top: 104px; max-width: min(420px, calc(100vw - 2 * var(--edge))); padding: 14px 18px; display: flex; gap: 14px; align-items: center; }
  @keyframes in { from { opacity: 0; } }
</style>
