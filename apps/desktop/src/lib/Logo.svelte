<script lang="ts">
  /**
   * Sonora's waveform mark: five rounded bars around a sine wave, with a dot on
   * each side. The gradient needs per-instance ids so several copies can live on
   * one page.
   */
  let { size = 24, class: className = '' }: { size?: number; class?: string } = $props();

  const uid = `sonora-${Math.random().toString(36).slice(2, 9)}`;
</script>

<svg
  class={className}
  width={size}
  height={size}
  viewBox="0 0 64 64"
  fill="none"
  aria-hidden="true"
>
  <defs>
    <linearGradient id="{uid}-bars" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#bdf53a" />
      <stop offset="1" stop-color="#3da60c" />
    </linearGradient>
    <linearGradient id="{uid}-wave" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#d7fb6b" />
      <stop offset="1" stop-color="#a4ea2c" />
    </linearGradient>
  </defs>

  <g fill="url(#{uid}-bars)">
    <circle cx="5.2" cy="32" r="2.7" />
    <rect x="11.8" y="24" width="5.6" height="16" rx="2.8" />
    <rect x="21.2" y="17" width="5.6" height="30" rx="2.8" />
    <rect x="30.6" y="10" width="5.6" height="44" rx="2.8" />
    <rect x="40" y="17" width="5.6" height="30" rx="2.8" />
    <rect x="49.4" y="24" width="5.6" height="16" rx="2.8" />
    <circle cx="61.2" cy="32" r="2.7" />
  </g>

  <path
    d="M2 35.4C8.6 25.6 16.4 24.2 23.2 31.4c6.8 7.2 14.8 7.4 21.8 0 6.8-7.2 14.2-7 17 1.4"
    stroke="url(#{uid}-wave)"
    stroke-width="3.4"
    stroke-linecap="round"
  />
</svg>
