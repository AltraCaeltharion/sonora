<script lang="ts">
  let {
    left,
    right,
    label,
  }: {
    left: number;
    right: number;
    label: string;
  } = $props();

  const toPercent = (peak: number) => {
    if (peak <= 0.0005) return 0;
    const db = 20 * Math.log10(peak);
    return Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
  };

  const peakDb = $derived(left > 0.0005 ? `${(20 * Math.log10(left)).toFixed(1)} dB` : '−∞ dB');
</script>

<div class="meter">
  <div class="head">
    <span class="label">{label}</span>
    <span class="value mono">{peakDb}</span>
  </div>
  <div class="rows">
    <span class="chan mono">L</span>
    <div class="bar"><div class="fill" style="width: {toPercent(left)}%"></div></div>
  </div>
  <div class="rows">
    <span class="chan mono">R</span>
    <div class="bar"><div class="fill" style="width: {toPercent(right)}%"></div></div>
  </div>
</div>

<style>
  .meter {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }

  .label {
    font-size: 10.5px;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: var(--dim);
  }

  .value {
    font-size: 10.5px;
    color: var(--muted);
  }

  .rows {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .chan {
    font-size: 9.5px;
    color: var(--dim);
    width: 9px;
  }

  .bar {
    flex: 1;
    height: 6px;
    border-radius: 999px;
    background: #11161b;
    overflow: hidden;
  }

  .fill {
    height: 100%;
    border-radius: 999px;
    background: linear-gradient(90deg, #7dd34a, var(--accent) 60%, #ffd166);
    transition: width 0.09s linear;
  }
</style>
