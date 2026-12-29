<script lang="ts">
  const PATHS = {
    close: 'm6 6 12 12M18 6 6 18',
    left: 'm14 6-6 6 6 6',
    right: 'm10 6 6 6-6 6',
    check: 'm5 12.5 4.5 4.5L19 7.5',
    lock: 'M5 11h14v9H5zM8 11V8a4 4 0 0 1 8 0v3',
    settings: 'M4 7h9M19 7h1M4 17h1M11 17h9M13 7a3 3 0 1 0 6 0a3 3 0 1 0-6 0M5 17a3 3 0 1 0 6 0a3 3 0 1 0-6 0',
    Rope: 'M5 13a7 4.5 0 1 0 14 0a7 4.5 0 1 0-14 0M8 10c1-4 8-5 11 1',
    Lamp: 'M12 4v4M8 8h8l2 8H6zM10 19h4',
    Oars: 'm5 5 14 14M19 5 5 19M4 7l3-3M17 4l3 3',
    Net: 'M5 6h14v12H5zM5 10h14M5 14h14M10 6v12M14.6 6v12',
    Boots: 'M8 4h5v9l6 3v4H8z',
    Kite: 'm12 3 6 7-6 8-6-8zM12 18c-3 1-1 3-3 4',
    Map: 'm4 6 5-2 6 2 5-2v14l-5 2-6-2-5 2zM9 4v14M15 6v14',
    Bell: 'M7 16V11a5 5 0 0 1 10 0v5l2 2H5zM10.5 21h3',
    Drum: 'M5 8a7 3 0 1 0 14 0a7 3 0 1 0-14 0M5 8v8c0 4 14 4 14 0V8M9 11l-2 7M15 11l2 7',
    Flag: 'M6 21V4M6 5c5-3 7 3 12 0v9c-5 3-7-3-12 0',
  };
  let { name, size = 18, draw = false, delay = 0 }: { name: string; size?: number; draw?: boolean; delay?: number } = $props();
</script>

<svg aria-hidden="true" width={size} height={size} viewBox="0 0 24 24">
  <path class={{ draw }} style:animation-delay="{delay}ms" pathLength="1" d={PATHS[name as keyof typeof PATHS]} />
</svg>

<style>
  svg { flex: none; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; display: block; }
  .draw { stroke-dasharray: 1; animation: draw 0.28s var(--out) backwards; }
  @keyframes draw { from { stroke-dashoffset: 1; opacity: 0; } }
</style>
