<script lang="ts">
  let {
    value = $bindable(0),
    min = -24,
    max = 12,
    step = 0.5,
    label,
    unit = 'dB',
    oncommit,
  }: {
    value: number;
    min?: number;
    max?: number;
    step?: number;
    label: string;
    unit?: string;
    oncommit: (value: number) => void;
  } = $props();

  const SIZE = 58;
  const RADIUS = 23;
  const CX = SIZE / 2;
  const CY = SIZE / 2;
  const START = -135;
  const END = 135;

  let dragging = $state(false);
  let startY = 0;
  let startValue = 0;

  let t = $derived((value - min) / (max - min));
  let angle = $derived(START + (END - START) * Math.max(0, Math.min(1, t)));

  function polar(deg: number, r: number): [number, number] {
    const rad = ((deg - 90) * Math.PI) / 180;
    return [CX + r * Math.cos(rad), CY + r * Math.sin(rad)];
  }

  function arc(from: number, to: number): string {
    const [x1, y1] = polar(from, RADIUS);
    const [x2, y2] = polar(to, RADIUS);
    const large = Math.abs(to - from) > 180 ? 1 : 0;
    return `M${x1},${y1} A${RADIUS},${RADIUS} 0 ${large} 1 ${x2},${y2}`;
  }

  function down(event: PointerEvent) {
    dragging = true;
    startY = event.clientY;
    startValue = value;
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
    event.preventDefault();
  }

  function move(event: PointerEvent) {
    if (!dragging) return;
    const delta = (startY - event.clientY) * ((max - min) / 180);
    let next = startValue + delta;
    next = Math.round(next / step) * step;
    value = Math.max(min, Math.min(max, next));
  }

  function up() {
    if (!dragging) return;
    dragging = false;
    oncommit(value);
  }

  function reset() {
    value = 0;
    oncommit(0);
  }
</script>

<div class="knob">
  <svg
    viewBox="0 0 {SIZE} {SIZE}"
    width={SIZE}
    height={SIZE}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    ondblclick={reset}
    role="slider"
    tabindex="0"
    aria-label={label}
    aria-valuenow={value}
    aria-valuemin={min}
    aria-valuemax={max}
  >
    <path d={arc(START, END)} class="track" />
    <path d={arc(Math.min(START, angle), Math.max(START, angle))} class="fill" />
    <circle cx={CX} cy={CY} r="15" class="body" />
    <line
      x1={CX}
      y1={CY}
      x2={polar(angle, 12)[0]}
      y2={polar(angle, 12)[1]}
      class="needle"
    />
  </svg>
  <div class="meta">
    <span class="name">{label}</span>
    <span class="value mono">{value > 0 ? '+' : ''}{value.toFixed(1)}{unit}</span>
  </div>
</div>

<style>
  .knob {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  svg {
    cursor: ns-resize;
    touch-action: none;
  }

  .track {
    fill: none;
    stroke: #1d252d;
    stroke-width: 4;
    stroke-linecap: round;
  }

  .fill {
    fill: none;
    stroke: var(--accent);
    stroke-width: 4;
    stroke-linecap: round;
    filter: drop-shadow(0 0 6px rgba(195, 245, 63, 0.35));
  }

  .body {
    fill: #12181e;
    stroke: rgba(255, 255, 255, 0.1);
  }

  .needle {
    stroke: var(--text);
    stroke-width: 2;
    stroke-linecap: round;
  }

  .meta {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
  }

  .name {
    font-size: 10.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--dim);
  }

  .value {
    font-size: 11.5px;
    color: var(--text);
  }
</style>
