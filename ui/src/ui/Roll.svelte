<script lang="ts">
  import { rise, leave } from './motion';

  let { text, down = false }: { text: string; down?: boolean } = $props();
  const way = $derived(down ? -1 : 1);
</script>

<span class="roll num" aria-hidden="true">
  {#each text.split('') as char, i (i)}
    <span class="slot">
      {#key char}
        <span class="char" in:rise={{ y: 22 * way, scale: 1, duration: 260, delay: i * 18 }} out:leave={{ y: -22 * way, scale: 1, duration: 200 }}>{char === ' ' ? '\u00a0' : char}</span>
      {/key}
    </span>
  {/each}
</span>
<span class="read">{text}</span>

<style>
  .roll { display: inline-flex; }
  .slot { display: inline-grid; overflow: clip; overflow-clip-margin: 4px; }
  .char { grid-area: 1 / 1; }
  .read { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
</style>
