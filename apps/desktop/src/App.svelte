<script lang="ts">
  import { onMount } from 'svelte';
  import EffectsView from './lib/EffectsView.svelte';
  import SoundboardView from './lib/SoundboardView.svelte';
  import DevicesView from './lib/DevicesView.svelte';
  import Logo from './lib/Logo.svelte';
  import StreamsView from './lib/StreamsView.svelte';
  import RoutingView from './lib/RoutingView.svelte';
  import SettingsView from './lib/SettingsView.svelte';
  import * as ipc from './lib/ipc';
  import { hotkeyCapture, markTriggered, matches } from './lib/hotkeys.svelte';
  import { language, setLanguage, t } from './lib/i18n.svelte';
  import { apply, prefs } from './lib/prefs.svelte';
  import type { Meters, Snapshot } from './lib/types';

  type Tab = 'effects' | 'soundboard' | 'devices' | 'streams' | 'routing' | 'settings';

  let snap = $state<Snapshot | null>(null);
  let meters = $state<Meters>({ peak_l: 0, peak_r: 0, mic_l: 0, mic_r: 0 });
  let tab = $state<Tab>('effects');
  let error = $state<string | null>(null);
  let masterDraft = $state(0.9);

  const TABS: { id: Tab }[] = [
    { id: 'effects' },
    { id: 'soundboard' },
    { id: 'devices' },
    { id: 'streams' },
    { id: 'routing' },
    { id: 'settings' },
  ];

  const tabKey = $derived(`nav.${tab}`);
  const title = $derived(t(tabKey));
  const subtitle = $derived(t(`hint.${tab}`));

  async function refresh() {
    try {
      snap = await ipc.snapshot();
      error = null;
    } catch (e) {
      error = String(e);
    }
  }

  function report(e: unknown) {
    error = e instanceof Error ? e.message : String(e);
  }

  function update(next: Snapshot) {
    snap = next;
    error = null;
  }

  onMount(() => {
    apply();
    document.documentElement.lang = language();
    if (prefs.startTab) tab = prefs.startTab;
    refresh();

    function onKey(event: KeyboardEvent) {
      // A pad that is being bound owns the keyboard until it captures a combo.
      if (hotkeyCapture.padId !== null || event.repeat) return;
      const target = event.target;
      if (
        target instanceof Element &&
        target.closest('input, select, textarea, [contenteditable="true"]')
      ) {
        return;
      }
      const pad = snap?.pads.find((p) => p.hotkey && matches(event, p.hotkey));
      if (!pad) return;
      event.preventDefault();
      markTriggered(pad.id);
      ipc.playPad(pad.id).catch(report);
    }

    window.addEventListener('keydown', onKey);

    let alive = true;
    const id = setInterval(async () => {
      if (!alive) return;
      try {
        meters = await ipc.meters();
      } catch {
        /* engine may be starting */
      }
    }, 90);
    return () => {
      alive = false;
      clearInterval(id);
      window.removeEventListener('keydown', onKey);
    };
  });

  $effect(() => {
    if (snap) masterDraft = snap.master;
  });

  const toPercent = (peak: number) => {
    if (peak <= 0.0005) return 0;
    const db = 20 * Math.log10(peak);
    return Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
  };

  async function commitMaster(value: number) {
    try {
      snap = await ipc.setMaster(value);
    } catch (e) {
      report(e);
    }
  }
</script>

<div class="shell">
  <aside class="rail">
    <div class="brand" title="Sonora">
      <Logo size={27} />
    </div>

    <nav>
      {#each TABS as item}
        <button
          class="nav"
          class:active={tab === item.id}
          onclick={() => (tab = item.id)}
          aria-current={tab === item.id ? 'page' : undefined}
          title={t(`nav.${item.id}`)}
        >
          {#if item.id === 'effects'}
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M4 7h10M18 7h2M4 17h4M12 17h8" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" />
              <circle cx="16" cy="7" r="2.2" stroke="currentColor" stroke-width="1.7" fill="none" />
              <circle cx="10" cy="17" r="2.2" stroke="currentColor" stroke-width="1.7" fill="none" />
            </svg>
          {:else if item.id === 'soundboard'}
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="4" y="4" width="7" height="7" rx="2" stroke="currentColor" stroke-width="1.7" fill="none" />
              <rect x="13" y="4" width="7" height="7" rx="2" stroke="currentColor" stroke-width="1.7" fill="none" />
              <rect x="4" y="13" width="7" height="7" rx="2" stroke="currentColor" stroke-width="1.7" fill="none" />
              <rect x="13" y="13" width="7" height="7" rx="2" stroke="currentColor" stroke-width="1.7" fill="none" />
            </svg>
          {:else if item.id === 'devices'}
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="6" y="3" width="12" height="18" rx="3" stroke="currentColor" stroke-width="1.7" fill="none" />
              <circle cx="12" cy="14" r="3.2" stroke="currentColor" stroke-width="1.7" fill="none" />
              <path d="M9 7h6" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" />
            </svg>
          {:else if item.id === 'streams'}
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M4 10v4h3l4 3V7l-4 3H4Z" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" fill="none" />
              <path d="M15 9.5a4 4 0 0 1 0 5M17.6 7a7.2 7.2 0 0 1 0 10" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" fill="none" />
            </svg>
          {:else if item.id === 'routing'}
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="6" cy="6" r="2.4" stroke="currentColor" stroke-width="1.7" fill="none" />
              <circle cx="18" cy="18" r="2.4" stroke="currentColor" stroke-width="1.7" fill="none" />
              <circle cx="18" cy="6" r="2.4" stroke="currentColor" stroke-width="1.7" fill="none" />
              <path d="M8.4 6h7.2M6 8.4v9.2l9.4-9.4" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" fill="none" />
            </svg>
          {:else}
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="1.7" fill="none" />
              <path d="M12 3.6v2.2M12 18.2v2.2M20.4 12h-2.2M5.8 12H3.6M18 6l-1.6 1.6M7.6 16.4 6 18M18 18l-1.6-1.6M7.6 7.6 6 6" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" />
            </svg>
          {/if}
          <span>{t(`nav.${item.id}`)}</span>
        </button>
      {/each}
    </nav>

    <div class="rail-foot">
      {#if !ipc.isTauri}
        <span class="preview" title={t('app.preview_hint')}>{t('app.preview')}</span>
      {/if}
      <span class="version mono">v0.1.0</span>
    </div>
  </aside>

  <div class="content">
    <header class="topbar">
      <div class="title">
        <h1>{title}</h1>
        <p>{subtitle}</p>
      </div>

      <div class="status">
        <span
          class="pill"
          class:ok={snap?.status.running && snap?.status.chain_loaded}
          class:warn={snap?.status.running && !snap?.status.chain_loaded}
          class:err={!snap?.status.running}
        >
          <span class="dot"></span>
          {#if !snap}
            {t('status.connecting')}
          {:else if snap.status.running && snap.status.chain_loaded}
            {t('status.live')}
          {:else if snap.status.running}
            {t('status.rebooting')}
          {:else}
            {t('status.offline')}
          {/if}
        </span>

        <span class="pill mono">{((snap?.status.sample_rate ?? 0) / 1000).toFixed(1) || '—'} kHz</span>

        <div class="master">
          <span class="master-label" title={t('master.volume')}>{t('master.pads')}</span>
          <input
            type="range"
            min="0"
            max="1.5"
            step="0.01"
            value={masterDraft}
            oninput={(e) => (masterDraft = Number(e.currentTarget.value))}
            onchange={() => commitMaster(masterDraft)}
            aria-label={t('master.volume')}
          />
          <span class="master-value mono">{(masterDraft * 100).toFixed(0)}%</span>
        </div>
      </div>
    </header>

    {#if error}
      <div class="banner">
        <span>{error}</span>
        <button onclick={() => (error = null)} aria-label={t('app.dismiss')}>×</button>
      </div>
    {/if}

    <main class="view">
      {#if !snap}
        <div class="loading">
          <div class="spinner"></div>
          <span>{t('app.loading')}</span>
        </div>
      {:else if tab === 'effects'}
        <EffectsView {snap} onupdate={update} onerror={report} />
      {:else if tab === 'soundboard'}
        <SoundboardView {snap} onupdate={update} onerror={report} />
      {:else if tab === 'devices'}
        <DevicesView {snap} {meters} onupdate={update} onerror={report} />
      {:else if tab === 'streams'}
        <StreamsView onerror={report} />
      {:else if tab === 'routing'}
        <RoutingView {snap} />
      {:else}
        <SettingsView {snap} />
      {/if}
    </main>

    <footer class="meters">
      <span class="meters-label">{t('meter.output')}</span>
      <div class="bar-row">
        <span class="chan mono">L</span>
        <div class="bar">
          <div class="fill" style="width: {toPercent(meters.peak_l)}%"></div>
        </div>
      </div>
      <div class="bar-row">
        <span class="chan mono">R</span>
        <div class="bar">
          <div class="fill" style="width: {toPercent(meters.peak_r)}%"></div>
        </div>
      </div>
      <div class="scale mono">
        <span>-60</span><span>-30</span><span>-12</span><span>0</span>
      </div>
    </footer>
  </div>
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 84px minmax(0, 1fr);
    height: 100%;
    background:
      radial-gradient(1200px 600px at 80% -20%, var(--accent-soft), transparent 60%),
      var(--bg);
  }

  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 26px;
    padding: 18px 0 16px;
    border-right: 1px solid var(--line);
    background: rgba(9, 11, 14, 0.75);
    backdrop-filter: blur(8px);
  }

  .brand {
    width: 40px;
    height: 40px;
    border-radius: 13px;
    display: grid;
    place-items: center;
    background:
      radial-gradient(120% 120% at 25% 15%, rgba(196, 245, 80, 0.16), transparent 55%),
      linear-gradient(160deg, #151a10, #070907);
    border: 1px solid rgba(157, 232, 44, 0.42);
    box-shadow:
      0 8px 22px -10px rgba(160, 240, 44, 0.55),
      inset 0 1px 0 rgba(255, 255, 255, 0.04);
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    align-items: center;
  }

  .nav {
    width: 64px;
    padding: 9px 0 7px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    border-radius: 11px;
    color: var(--dim);
    font-size: 9.5px;
    font-weight: 550;
    letter-spacing: 0.02em;
    transition: color 0.15s ease, background 0.15s ease;
  }

  .nav svg {
    width: 21px;
    height: 21px;
  }

  .nav:hover {
    color: var(--muted);
    background: rgba(255, 255, 255, 0.03);
  }

  .nav.active {
    color: var(--accent);
    background: var(--accent-soft);
  }

  .rail-foot {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .version {
    font-size: 9.5px;
    color: #3d4852;
  }

  .preview {
    font-size: 9px;
    color: var(--warn);
    border: 1px solid rgba(255, 196, 107, 0.3);
    background: rgba(255, 196, 107, 0.08);
    padding: 2px 6px;
    border-radius: 999px;
  }

  .content {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 20px 22px 14px;
    gap: 14px;
  }

  .topbar {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 20px;
  }

  .title h1 {
    margin: 0;
    font-size: 21px;
    font-weight: 620;
    letter-spacing: -0.02em;
  }

  .title p {
    margin: 3px 0 0;
    font-size: 12.5px;
    color: var(--dim);
  }

  .status {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .master {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 5px 12px;
    border: 1px solid var(--line);
    border-radius: 999px;
    background: var(--surface);
  }

  .master-label {
    font-size: 11px;
    color: var(--dim);
  }

  .master input {
    width: 92px;
    height: 3px;
  }

  .master-value {
    font-size: 11px;
    color: var(--text);
    min-width: 34px;
    text-align: right;
  }

  .banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 13px;
    border-radius: 10px;
    border: 1px solid rgba(255, 122, 122, 0.28);
    background: rgba(255, 122, 122, 0.08);
    color: #ffb4b4;
    font-size: 12px;
  }

  .banner button {
    color: inherit;
    font-size: 16px;
    line-height: 1;
  }

  .view {
    flex: 1;
    min-height: 0;
  }

  .loading {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    color: var(--dim);
    font-size: 13px;
  }

  .spinner {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 2px solid var(--surface-3);
    border-top-color: var(--accent);
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .meters {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface);
  }

  .meters-label {
    font-size: 10.5px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--dim);
  }

  .bar-row {
    display: flex;
    align-items: center;
    gap: 7px;
    flex: 1;
    min-width: 0;
  }

  .chan {
    font-size: 10px;
    color: var(--dim);
    width: 10px;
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

  .scale {
    display: flex;
    gap: 10px;
    font-size: 9.5px;
    color: #3d4852;
  }

  @media (max-width: 1040px) {
    .meters .scale {
      display: none;
    }
  }
</style>
