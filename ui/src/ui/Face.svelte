<script lang="ts">
  let { color, hair, size = 44, crown = false, busy = false, asleep = false }: {
    color: string; hair: string; size?: number; crown?: boolean; busy?: boolean; asleep?: boolean;
  } = $props();
</script>

<svg class={{ busy, asleep }} width={size} height={size} viewBox="0 0 44 44" aria-hidden="true">
  <rect class="shirt" x="6" y="34" width="32" height="10" rx="3" fill={color} />
  <g class="head">
    <rect x="8" y="9" width="28" height="27" rx="5" fill="#efc394" />
    <path d="M7 19V11a5 5 0 0 1 5-5h20a5 5 0 0 1 5 5v8l-4-5H12z" fill={hair} />
    <g class="look"><g class="eyes" fill="#1b1c21"><rect x="14.5" y="20" width="4" height="6" rx="1.4" /><rect x="25.5" y="20" width="4" height="6" rx="1.4" /></g></g>
    <rect class="mouth" x="18.5" y="30" width="7" height="2" rx="1" fill="#a8694a" />
    {#if crown}<path class="crown" d="M10 7 9-3l7 4.5L22-5l6 6.500 7-4.500L34 7z" fill="#ffc62e" />{/if}
  </g>
</svg>

<style>
  svg { flex: none; overflow: visible; display: block; }
  .look { transform: translate(var(--ex, 0), var(--ey, 0)); }
  .eyes { transform-box: fill-box; transform-origin: center; animation: blink 4.6s infinite; }
  .busy .head { animation: nod 0.62s ease-in-out infinite alternate; }
  .asleep .eyes { animation: none; transform: scaleY(0.2); }
  .asleep .head { transform: translateY(2px); }
  .crown { transform-box: fill-box; transform-origin: 50% 100%; animation: drop 0.5s var(--pop) backwards; }
  @keyframes blink { 0%, 94%, 100% { transform: scaleY(1); } 97% { transform: scaleY(0.1); } }
  @keyframes nod { from { transform: translateY(-1px); } to { transform: translateY(2.5px); } }
  @keyframes drop { from { transform: translateY(-26px) rotate(-24deg); opacity: 0; } }
</style>
