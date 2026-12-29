<script lang="ts">
  import type { Session } from '../session.svelte';
  import type { MapKind } from '../view';
  import Icon from './Icon.svelte';

  let { session }: { session: Session } = $props();
  const MAPS: [MapKind, string][] = [['mind', 'Mind map'], ['town', '3D map']];
</script>

<button class="btn icon" aria-label="Settings" popovertarget="settings"><Icon name="settings" size={20} /></button>

<div id="settings" popover="auto" class="glass" role="dialog" aria-labelledby="settings-title">
  <h2 id="settings-title">Settings</h2>
  <fieldset>
    <legend>Map</legend>
    {#each MAPS as [kind, label] (kind)}
      <label>
        <input type="radio" name="map" value={kind} checked={session.map === kind} onchange={() => session.useMap(kind)} />
        <svg viewBox="0 0 132 84" aria-hidden="true">
          {#if kind === 'mind'}
            <path d="M66 20C66 36 26 26 26 42M66 20V42M66 20C66 36 106 26 106 42M26 54V66M66 54V66M106 54V66" />
            <rect class="top" x="50" y="8" width="32" height="13" rx="4" />
            {#each [12, 52, 92] as x, i (x)}<g style:--i={i}><rect {x} y="42" width="28" height="12" rx="4" /><rect x={x + 3} y="65" width="22" height="9" rx="3" /></g>{/each}
          {:else}
            <path class="ground" d="M66 20 122 48 66 76 10 48Z" />
            {#each [[66, 24], [94, 38], [38, 38], [66, 50]] as [x, y], i (i)}
              <g style:--i={i}>
                <path class="roof" d="M{x} {y - 10}l13 6.5-13 6.5-13-6.5Z" />
                <path class="left" d="M{x - 13} {y - 3.5}l13 6.5v13l-13-6.5Z" />
                <path class="right" d="M{x + 13} {y - 3.5}l-13 6.5v13l13-6.5Z" />
              </g>
            {/each}
          {/if}
        </svg>
        <span>{label}</span>
      </label>
    {/each}
  </fieldset>
</div>

<style>
  [popover] { position: fixed; inset: 74px var(--edge) auto auto; margin: 0; border: 0; width: 328px; max-width: calc(100vw - 2 * var(--edge)); padding: 18px 20px 20px; color: inherit; background: rgb(28 29 35 / 0.96); transform-origin: top right; pointer-events: auto; }
  [popover]:popover-open { animation: in 0.24s var(--out); }
  h2 { font-size: 1.5rem; line-height: 1.875rem; margin-bottom: 10px; }
  fieldset { border: 0; margin: 0; padding: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  legend { padding: 0; margin-bottom: 8px; font-weight: 600; }
  label { position: relative; display: block; padding: 8px 8px 10px; border-radius: 12px; text-align: center; font-weight: 600; cursor: pointer; background: var(--field); box-shadow: inset 0 0 0 1px var(--line); transition: background-color 0.18s, box-shadow 0.18s, transform 0.15s var(--out); }
  label:active { transform: scale(0.97); }
  label:has(:checked) { background: var(--raise); box-shadow: inset 0 0 0 2px var(--ink); }
  label:has(:focus-visible) { outline: 2px solid #fff; outline-offset: 2px; }
  input { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
  svg { display: block; width: 100%; margin-bottom: 6px; }
  path { fill: none; stroke: #6d7280; stroke-width: 2; stroke-linecap: round; }
  rect { fill: #858b98; }
  .top { fill: var(--ink); }
  .ground { fill: rgb(255 255 255 / 0.07); stroke: none; }
  .roof { fill: #d5d8df; stroke: none; }
  .left { fill: #858b98; stroke: none; }
  .right { fill: #60656f; stroke: none; }
  g { transition: transform 0.28s var(--pop); transition-delay: calc(var(--i) * 40ms); }
  label:has(:checked) g { animation: pop 0.29s var(--pop) backwards; animation-delay: calc(var(--i) * 50ms); }
  @keyframes pop { from { transform: translateY(8px); opacity: 0; } }
  @keyframes in { from { opacity: 0; transform: translateY(-8px) scale(0.95); } }
  @media (hover: hover) and (pointer: fine) { label:hover { background: var(--raise); } }
  @media (max-width: 860px) { [popover] { top: 116px; } }
</style>
