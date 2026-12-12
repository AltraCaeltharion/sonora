<script lang="ts">
  import { LANGUAGES, language, setLanguage, t } from './i18n.svelte';
  import {
    ACCENTS,
    prefs,
    resetPrefs,
    setAccent,
    setReduceMotion,
    setStartTab,
    type StartTab,
  } from './prefs.svelte';
  import type { Snapshot } from './types';

  let { snap }: { snap: Snapshot } = $props();

  const START_TABS: { id: StartTab; label: string }[] = [
    { id: 'effects', label: 'nav.effects' },
    { id: 'soundboard', label: 'nav.soundboard' },
    { id: 'devices', label: 'nav.devices' },
    { id: 'streams', label: 'nav.streams' },
    { id: 'routing', label: 'nav.routing' },
    { id: 'settings', label: 'nav.settings' },
  ];

  function resetAll() {
    resetPrefs();
    setLanguage('en');
  }
</script>

<div class="settings">
  <section class="card">
    <div class="card-header">
      <div>
        <div class="card-title">{t('settings.language')}</div>
        <p class="hint">{t('settings.language_hint')}</p>
      </div>
    </div>

    <div class="languages">
      {#each LANGUAGES as item}
        <button
          class="language"
          class:active={language() === item.id}
          onclick={() => setLanguage(item.id)}
          aria-pressed={language() === item.id}
        >
          <span class="native">{item.label}</span>
          <span class="region mono">{item.region}</span>
        </button>
      {/each}
    </div>
  </section>

  <section class="card">
    <div class="card-header">
      <div class="card-title">{t('settings.interface')}</div>
    </div>

    <div class="row">
      <div>
        <div class="label">{t('settings.accent')}</div>
      </div>
      <div class="swatches">
        {#each ACCENTS as accent}
          <button
            class="swatch"
            class:active={prefs.accent === accent.id}
            style={`--swatch: ${accent.value}`}
            onclick={() => setAccent(accent.id)}
            aria-label={t(accent.label)}
            title={t(accent.label)}
          ></button>
        {/each}
      </div>
    </div>

    <div class="row">
      <div>
        <div class="label">{t('settings.motion')}</div>
        <div class="sub">{t('settings.motion_hint')}</div>
      </div>
      <button
        class="switch"
        class:on={prefs.reduceMotion}
        onclick={() => setReduceMotion(!prefs.reduceMotion)}
        aria-label={t('settings.motion')}
      ></button>
    </div>

    <div class="row">
      <div>
        <div class="label">{t('settings.start_tab')}</div>
        <div class="sub">{t('settings.start_tab_hint')}</div>
      </div>
      <select
        class="select"
        value={prefs.startTab}
        onchange={(e) => setStartTab(e.currentTarget.value as StartTab)}
        aria-label={t('settings.start_tab')}
      >
        {#each START_TABS as item}
          <option value={item.id}>{t(item.label)}</option>
        {/each}
      </select>
    </div>
  </section>

  <section class="card">
    <div class="card-header">
      <div class="card-title">{t('settings.engine')}</div>
      <span
        class="pill"
        class:ok={snap.status.running && snap.status.chain_loaded}
        class:warn={snap.status.running && !snap.status.chain_loaded}
        class:err={!snap.status.running}
      >
        <span class="dot"></span>
        {snap.status.running && snap.status.chain_loaded
          ? t('status.live')
          : snap.status.running
            ? t('status.rebooting')
            : t('status.offline')}
      </span>
    </div>

    <dl class="facts">
      <div>
        <dt>{t('settings.sample_rate')}</dt>
        <dd class="mono">{(snap.status.sample_rate / 1000).toFixed(1)} kHz</dd>
      </div>
      <div>
        <dt>{t('settings.chain')}</dt>
        <dd class="mono">
          {snap.status.chain_loaded ? t('settings.loaded') : t('settings.not_loaded')}
        </dd>
      </div>
      <div>
        <dt>{t('settings.sink')}</dt>
        <dd class="mono">{snap.status.sink}</dd>
      </div>
      <div>
        <dt>{t('settings.source')}</dt>
        <dd class="mono">{snap.status.source}</dd>
      </div>
    </dl>
  </section>

  <section class="card">
    <div class="card-header">
      <div class="card-title">{t('settings.about')}</div>
    </div>
    <p class="hint about">{t('settings.about_hint')}</p>
    <div class="row">
      <div>
        <div class="label">{t('settings.version')}</div>
        <div class="sub">{t('settings.reset_hint')}</div>
      </div>
      <div class="about-actions">
        <span class="mono version">v0.1.0</span>
        <button class="btn ghost" onclick={resetAll}>{t('settings.reset')}</button>
      </div>
    </div>
  </section>
</div>

<style>
  .settings {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }

  .settings > :nth-child(1),
  .settings > :nth-child(3) {
    grid-column: 1 / -1;
  }

  .hint {
    margin: 6px 0 0;
    max-width: 560px;
    font-size: 11.5px;
    line-height: 1.55;
    color: var(--dim);
  }

  .languages {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
  }

  .language {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 12px 14px;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: var(--surface-2);
    transition: border-color 160ms ease, background 160ms ease;
  }

  .language:hover {
    border-color: var(--line-strong);
  }

  .language.active {
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }

  .language .native {
    font-size: 13px;
    color: var(--text);
  }

  .language.active .native {
    color: var(--accent);
  }

  .language .region {
    font-size: 10px;
    color: var(--dim);
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 12px 0;
    border-top: 1px solid var(--line);
  }

  .row:first-of-type {
    border-top: 0;
  }

  .label {
    font-size: 12.5px;
    color: var(--text);
  }

  .sub {
    margin-top: 3px;
    max-width: 360px;
    font-size: 11px;
    line-height: 1.5;
    color: var(--dim);
  }

  .swatches {
    display: flex;
    gap: 10px;
  }

  .swatch {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 2px solid transparent;
    background: var(--swatch);
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.25);
    transition: transform 140ms ease, border-color 140ms ease;
  }

  .swatch:hover {
    transform: scale(1.1);
  }

  .swatch.active {
    border-color: var(--text);
    transform: scale(1.12);
  }

  .select {
    min-width: 160px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line-strong);
    background: var(--surface-2);
    font-size: 12px;
  }

  .facts {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px 24px;
    margin: 0;
  }

  .facts div {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }

  .facts dt {
    font-size: 11px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--dim);
  }

  .facts dd {
    margin: 0;
    font-size: 11px;
    color: var(--muted);
    text-align: right;
    overflow-wrap: anywhere;
  }

  .about {
    max-width: 560px;
  }

  .about-actions {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .version {
    font-size: 11px;
    color: var(--dim);
  }

  @media (max-width: 900px) {
    .settings {
      grid-template-columns: minmax(0, 1fr);
    }

    .languages {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
