<script lang="ts">
  import { FREQ_GUIDES, computeCurve, freqToX, xToFreq } from './dsp';
  import type { Preset } from './types';

  let {
    preset = $bindable(),
    selected = $bindable(),
    oncommit,
    rate = 48000,
  }: {
    preset: Preset;
    selected: number;
    oncommit: (index: number) => void;
    rate?: number;
  } = $props();

  const W = 1000;
  const H = 300;
  const TOP = 20;
  const BOTTOM = 30;
  const DB_RANGE = 18;

  let svgEl: SVGSVGElement | undefined = $state();
  let dragging: number | null = $state(null);
  let hovered: number | null = $state(null);
  let localPreset = $derived(preset);
  let curve = $derived(computeCurve(localPreset, rate, 220));

  const dbToY = (db: number) => {
    const clamped = Math.max(-DB_RANGE, Math.min(DB_RANGE, db));
    const span = H - TOP - BOTTOM;
    return TOP + ((DB_RANGE - clamped) / (DB_RANGE * 2)) * span;
  };

  const yToDb = (y: number) => {
    const span = H - TOP - BOTTOM;
    const t = (y - TOP) / span;
    return DB_RANGE - t * DB_RANGE * 2;
  };

  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
  const roundFreq = (f: number) =>
    f < 100 ? Math.round(f) : f < 1000 ? Math.round(f / 5) * 5 : Math.round(f / 50) * 50;

  let linePath = $derived(
    curve
      .map((db, i) => {
        const x = (i / (curve.length - 1)) * W;
        return `${i === 0 ? 'M' : 'L'}${x.toFixed(2)},${dbToY(db).toFixed(2)}`;
      })
      .join(' '),
  );

  let areaPath = $derived(
    `M0,${H - BOTTOM} ` +
      curve
        .map((db, i) => {
          const x = (i / (curve.length - 1)) * W;
          return `L${x.toFixed(2)},${dbToY(db).toFixed(2)}`;
        })
        .join(' ') +
      ` L${W},${H - BOTTOM} Z`,
  );

  function beginDrag(event: PointerEvent, index: number) {
    event.preventDefault();
    dragging = index;
    selected = index;
    const band = preset.bands[index];
    if (band && !band.enabled) band.enabled = true;
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
  }

  function moveDrag(event: PointerEvent) {
    if (dragging === null || !svgEl) return;
    const rect = svgEl.getBoundingClientRect();
    const x = clamp(((event.clientX - rect.left) / rect.width) * W, 0, W);
    const y = ((event.clientY - rect.top) / rect.height) * H;
    const band = preset.bands[dragging];
    if (!band) return;
    if (band.kind === 'peaking' || band.kind === 'low_shelf' || band.kind === 'high_shelf') {
      band.gain_db = Math.round(clamp(yToDb(y), -DB_RANGE, DB_RANGE) * 10) / 10;
    }
    band.freq = clamp(roundFreq(xToFreq(x, W)), 20, 20000);
  }

  function endDrag() {
    if (dragging !== null) {
      const index = dragging;
      dragging = null;
      oncommit(index);
    }
  }

  function nudge(event: KeyboardEvent, index: number) {
    const band = preset.bands[index];
    if (!band) return;
    const step = event.shiftKey ? 1 : 0.1;
    switch (event.key) {
      case 'ArrowUp':
        band.gain_db = Math.min(18, band.gain_db + step);
        break;
      case 'ArrowDown':
        band.gain_db = Math.max(-18, band.gain_db - step);
        break;
      case 'ArrowLeft':
        band.freq = Math.max(20, Math.round(band.freq / 1.1));
        break;
      case 'ArrowRight':
        band.freq = Math.min(20000, Math.round(band.freq * 1.1));
        break;
      case 'Enter':
        band.enabled = !band.enabled;
        event.preventDefault();
        oncommit(index);
        return;
      default:
        return;
    }
    event.preventDefault();
    selected = index;
  }

</script>

<div class="eq-wrap">
  <svg
    bind:this={svgEl}
    class="eq"
    viewBox="0 0 {W} {H}"
    preserveAspectRatio="none"
    onpointermove={moveDrag}
    onpointerup={endDrag}
    onpointercancel={endDrag}
    role="presentation"
  >
    <defs>
      <linearGradient id="eqFill" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="rgba(195,245,63,0.28)" />
        <stop offset="60%" stop-color="rgba(195,245,63,0.06)" />
        <stop offset="100%" stop-color="rgba(195,245,63,0)" />
      </linearGradient>
      <linearGradient id="eqLine" x1="0" y1="0" x2="1" y2="0">
        <stop offset="0%" stop-color="#8be04a" />
        <stop offset="50%" stop-color="#d9ff76" />
        <stop offset="100%" stop-color="#8be04a" />
      </linearGradient>
    </defs>

    {#each FREQ_GUIDES as freq}
      {@const x = freqToX(freq, W)}
      <line x1={x} y1={TOP} x2={x} y2={H - BOTTOM} class="grid" />
      <text x={x} y={H - 8} class="axis" text-anchor="middle">
        {freq >= 1000 ? `${freq / 1000}k` : freq}
      </text>
    {/each}

    {#each [-12, -6, 6, 12] as db}
      <line x1="0" y1={dbToY(db)} x2={W} y2={dbToY(db)} class="grid faint" />
    {/each}
    <line x1="0" y1={dbToY(0)} x2={W} y2={dbToY(0)} class="zero" />

    <path d={areaPath} fill="url(#eqFill)" />
    <path d={linePath} class="curve" stroke="url(#eqLine)" />

    {#each preset.bands as band, index}
      {@const x = freqToX(band.freq, W)}
      {@const y = dbToY(band.gain_db)}
      {@const active = band.kind === 'peaking' || band.kind === 'low_shelf' || band.kind === 'high_shelf'}
      <g
        class="handle"
        class:selected={selected === index}
        class:muted={!band.enabled}
        role="slider"
        tabindex="0"
        aria-label={`Band ${index + 1}, ${Math.round(band.freq)} hertz`}
        aria-valuenow={band.gain_db}
        aria-valuemin={-18}
        aria-valuemax={18}
        onpointerdown={(e) => beginDrag(e, index)}
        onpointerenter={() => (hovered = index)}
        onpointerleave={() => (hovered = null)}
        onkeydown={(e) => nudge(e, index)}
        onkeyup={() => oncommit(index)}
      >
        <circle cx={x} cy={y} r="26" class="hit" />
        <circle cx={x} cy={y} r={selected === index ? 9 : 7} class="dot" />
        {#if hovered === index || selected === index}
          <g class="tag">
            <rect x={x - 34} y={y - 44} width="68" height="24" rx="7" />
            <text x={x} y={y - 28} text-anchor="middle">
              {(band.gain_db > 0 ? '+' : '') + band.gain_db.toFixed(1)}
            </text>
          </g>
        {/if}
        {#if !active}
          <circle cx={x} cy={y} r="12" class="ring" />
        {/if}
      </g>
    {/each}
  </svg>
</div>

<style>
  .eq-wrap {
    width: 100%;
    height: 100%;
    min-height: 240px;
    touch-action: none;
  }

  .eq {
    width: 100%;
    height: 100%;
    display: block;
    overflow: visible;
  }

  .grid {
    stroke: rgba(255, 255, 255, 0.06);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }

  .grid.faint {
    stroke: rgba(255, 255, 255, 0.035);
  }

  .zero {
    stroke: rgba(255, 255, 255, 0.16);
    stroke-width: 1;
    stroke-dasharray: 4 5;
    vector-effect: non-scaling-stroke;
  }

  .axis {
    fill: #4b5863;
    font-size: 11px;
    font-family: var(--mono);
  }

  .curve {
    fill: none;
    stroke-width: 2.2;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
    filter: drop-shadow(0 0 10px rgba(195, 245, 63, 0.35));
  }

  .handle {
    cursor: grab;
  }

  .handle:active {
    cursor: grabbing;
  }

  .hit {
    fill: transparent;
  }

  .dot {
    fill: #0b0f13;
    stroke: var(--accent);
    stroke-width: 2;
    transition: r 0.12s ease;
    pointer-events: none;
  }

  .handle.muted .dot {
    stroke: #4b5863;
  }

  .handle.selected .dot {
    fill: var(--accent);
  }

  .ring {
    fill: none;
    stroke: rgba(195, 245, 63, 0.35);
    stroke-width: 1.5;
    pointer-events: none;
  }

  .tag rect {
    fill: #0b0f13;
    stroke: rgba(255, 255, 255, 0.14);
  }

  .tag text {
    fill: var(--text);
    font-size: 11px;
    font-family: var(--mono);
  }
</style>
