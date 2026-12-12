<script lang="ts">
  import type { Snapshot } from './types';
  import { t } from './i18n.svelte';

  let { snap }: { snap: Snapshot } = $props();

  let copied = $state<string | null>(null);

  async function copy(text: string, key: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = key;
      setTimeout(() => {
        if (copied === key) copied = null;
      }, 1400);
    } catch {
      copied = null;
    }
  }

  const diagnostics = $derived([
    {
      label: t('routing.diag_engine'),
      ok: snap.status.running,
      detail: snap.status.running ? t('routing.running') : t('routing.stopped'),
    },
    {
      label: t('routing.diag_chain'),
      ok: snap.status.chain_loaded,
      detail: snap.status.chain_loaded ? t('routing.module_loaded') : t('routing.not_loaded'),
    },
    {
      label: t('routing.diag_rate'),
      ok: snap.status.sample_rate > 0,
      detail: snap.status.sample_rate ? `${snap.status.sample_rate} Hz` : '—',
    },
    {
      label: t('routing.diag_routes'),
      ok: snap.status.chain_loaded,
      detail: `${snap.status.sink} → ${snap.status.source}`,
    },
  ]);
</script>

<div class="routing scroll">
  <div class="devices">
    <section class="card device">
      <div class="device-head">
        <span class="kind">{t('routing.sink')}</span>
        <span class="pill ok"><span class="dot"></span>{t('routing.input')}</span>
      </div>
      <h2>Sonora Mic</h2>
      <p>{t('routing.mic_copy')}</p>
      <div class="code">
        <span class="mono">{snap.status.sink}</span>
        <button class="btn ghost icon" onclick={() => copy(`pactl set-default-sink ${snap.status.sink}`, 'sink')} title={t('routing.copy_command')}>
          {copied === 'sink' ? '✓' : '⧉'}
        </button>
      </div>
    </section>

    <section class="card device">
      <div class="device-head">
        <span class="kind">{t('routing.source')}</span>
        <span class="pill ok"><span class="dot"></span>{t('routing.output')}</span>
      </div>
      <h2>Sonora Output</h2>
      <p>{t('routing.out_copy')}</p>
      <div class="code">
        <span class="mono">{snap.status.source}</span>
        <button class="btn ghost icon" onclick={() => copy(`pactl set-default-source ${snap.status.source}`, 'source')} title={t('routing.copy_command')}>
          {copied === 'source' ? '✓' : '⧉'}
        </button>
      </div>
    </section>
  </div>

  <section class="card">
    <div class="card-header">
      <div class="card-title">{t('routing.diagnostics')}</div>
      <span class="pill" class:ok={snap.status.running && snap.status.chain_loaded} class:warn={snap.status.running && !snap.status.chain_loaded} class:err={!snap.status.running}>
        <span class="dot"></span>
        {snap.status.running && snap.status.chain_loaded
          ? t('routing.healthy')
          : snap.status.running
            ? t('routing.degraded')
            : t('routing.offline')}
      </span>
    </div>
    <ul class="diag">
      {#each diagnostics as row}
        <li>
          <span class="dot" class:ok={row.ok}></span>
          <span class="diag-label">{row.label}</span>
          <span class="diag-detail mono">{row.detail}</span>
        </li>
      {/each}
    </ul>
    {#if snap.status.error}
      <div class="error">
        <strong>{t('routing.last_error')}</strong>
        <span class="mono">{snap.status.error}</span>
      </div>
    {/if}
  </section>

  <section class="card">
    <div class="card-header"><div class="card-title">{t('routing.flow')}</div></div>
    <ol class="flow">
      <li>{t('routing.flow_1')}</li>
      <li>{t('routing.flow_2')}</li>
      <li>{t('routing.flow_3')}</li>
      <li>{t('routing.flow_4')}</li>
    </ol>
    <p class="note">{t('routing.flow_note')}</p>
  </section>
</div>

<style>
  .routing {
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    padding-right: 4px;
  }

  .devices {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }

  .device-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }

  .kind {
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--dim);
  }

  .device h2 {
    margin: 0 0 6px;
    font-size: 18px;
    letter-spacing: -0.01em;
  }

  .device p {
    margin: 0 0 14px;
    font-size: 12.5px;
    color: var(--muted);
    line-height: 1.55;
  }

  .code {
    display: flex;
    align-items: center;
    gap: 8px;
    background: #06080a;
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 7px 8px 7px 12px;
    font-size: 11.5px;
    color: var(--accent);
  }

  .code .mono {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .diag {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .diag li {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12.5px;
  }

  .diag .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--dim);
    flex: none;
  }

  .diag .dot.ok {
    background: var(--accent);
    box-shadow: 0 0 8px var(--accent);
  }

  .diag-label {
    color: var(--muted);
    min-width: 120px;
  }

  .diag-detail {
    margin-left: auto;
    font-size: 11.5px;
    color: var(--dim);
    text-align: right;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .error {
    margin-top: 14px;
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid rgba(255, 122, 122, 0.3);
    background: rgba(255, 122, 122, 0.08);
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
  }

  .error strong {
    color: var(--danger);
    font-weight: 600;
  }

  .flow {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .note {
    margin: 14px 0 0;
    font-size: 11.5px;
    color: var(--dim);
    line-height: 1.55;
    border-left: 2px solid var(--accent-line);
    padding-left: 12px;
  }
</style>
