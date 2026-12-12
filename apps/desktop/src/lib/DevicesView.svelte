<script lang="ts">
  import * as ipc from './ipc';
  import LevelMeter from './LevelMeter.svelte';
  import { t } from './i18n.svelte';
  import type { Meters, MonitorConfig, MonitorMode, Snapshot, ToneShape } from './types';

  let {
    snap,
    meters,
    onupdate,
    onerror,
  }: {
    snap: Snapshot;
    meters: Meters;
    onupdate: (snapshot: Snapshot) => void;
    onerror: (error: unknown) => void;
  } = $props();

  const MODES: { id: MonitorMode; labelKey: string; hintKey: string }[] = [
    { id: 'off', labelKey: 'devices.mode.off', hintKey: 'devices.mode.off.hint' },
    { id: 'loopback', labelKey: 'devices.mode.monitor', hintKey: 'devices.mode.monitor.hint' },
    { id: 'tone', labelKey: 'devices.mode.test', hintKey: 'devices.mode.test.hint' },
  ];

  const SHAPES: { id: ToneShape; labelKey: string }[] = [
    { id: 'sine', labelKey: 'devices.shape.sine' },
    { id: 'pink', labelKey: 'devices.shape.pink' },
    { id: 'white', labelKey: 'devices.shape.white' },
  ];

  let busy = $state(false);

  async function guard(action: () => Promise<Snapshot>) {
    busy = true;
    try {
      onupdate(await action());
    } catch (error) {
      onerror(error);
    } finally {
      busy = false;
    }
  }

  const patch = (partial: Partial<MonitorConfig>) =>
    guard(() => ipc.setMonitor({ ...snap.monitor, ...partial }));

  const pickMic = (value: string) =>
    guard(() => ipc.setMicSource(value === 'default' ? null : value));

  const micValue = $derived(snap.status.mic ?? 'default');

  const sourceOptions = $derived.by(() => {
    const list = snap.sources;
    if (micValue !== 'default' && !list.some((d) => d.name === micValue)) {
      return [
        {
          name: micValue,
          description: t('devices.not_present', { name: micValue }),
          sink: false,
          monitor: false,
          default: false,
        },
        ...list,
      ];
    }
    return list;
  });

  const modeHint = $derived(
    t(MODES.find((m) => m.id === snap.monitor.mode)?.hintKey ?? 'devices.mode.off.hint'),
  );
</script>

<div class="devices scroll">
  <div class="grid">
    <section class="card">
      <div class="card-header">
        <div class="card-title">{t('devices.mic')}</div>
        <span class="pill" class:ok={snap.status.mic !== null} class:warn={snap.status.mic === null}>
          <span class="dot"></span>
          {snap.status.mic ? t('devices.pinned') : t('devices.system_default')}
        </span>
      </div>

      <p class="copy">{t('devices.mic_copy')}</p>

      <label class="field">
        <span>{t('devices.input_device')}</span>
        <select value={micValue} onchange={(e) => pickMic(e.currentTarget.value)} disabled={busy}>
          <option value="default">{t('devices.system_default')}</option>
          {#each sourceOptions as device}
            <option value={device.name}>
              {device.description}{device.monitor ? ' (monitor)' : ''}
            </option>
          {/each}
        </select>
      </label>

      <LevelMeter
        label={t('devices.input_level')}
        left={meters.mic_l}
        right={meters.mic_r}
      />

      <p class="hintline">{t('devices.mic_hintline')}</p>
    </section>

    <section class="card">
      <div class="card-header">
        <div class="card-title">{t('devices.speaker')}</div>
        <span class="pill" class:ok={snap.monitor.mode !== 'off'} class:warn={snap.monitor.mode === 'off'}>
          <span class="dot"></span>
          {snap.monitor.mode === 'off'
            ? t('devices.silent')
            : snap.monitor.mode === 'tone'
              ? t('devices.test_signal')
              : t('devices.monitoring')}
        </span>
      </div>

      <p class="copy">{t('devices.speaker_copy')}</p>

      <label class="field">
        <span>{t('devices.output_device')}</span>
        <select
          value={snap.monitor.device ?? 'default'}
          onchange={(e) => patch({ device: e.currentTarget.value === 'default' ? null : e.currentTarget.value })}
          disabled={busy}
        >
          <option value="default">{t('devices.system_default')}</option>
          {#each snap.sinks as device}
            <option value={device.name}>{device.description}</option>
          {/each}
        </select>
      </label>

      <div class="segmented" role="group" aria-label={t('devices.speaker_mode')}>
        {#each MODES as mode}
          <button
            class:active={snap.monitor.mode === mode.id}
            onclick={() => patch({ mode: mode.id })}
            disabled={busy}
          >
            {t(mode.labelKey)}
          </button>
        {/each}
      </div>
      <p class="mode-hint">{modeHint}</p>

      <div class="split">
        <label class="field">
          <span>{t('devices.level')}</span>
          <div class="slider-row">
            <input
              type="range"
              min="0"
              max="1.5"
              step="0.01"
              value={snap.monitor.gain}
              onchange={(e) => patch({ gain: Number(e.currentTarget.value) })}
              aria-label={t('devices.monitor_gain')}
            />
            <span class="mono value">{(snap.monitor.gain * 100).toFixed(0)}%</span>
          </div>
        </label>
      </div>

      {#if snap.monitor.mode === 'tone'}
        <div class="tone">
          <div class="segmented small" role="group" aria-label={t('devices.test_waveform')}>
            {#each SHAPES as shape}
              <button
                class:active={snap.monitor.shape === shape.id}
                onclick={() => patch({ shape: shape.id })}
                disabled={busy}
              >
                {t(shape.labelKey)}
              </button>
            {/each}
          </div>
          <label class="field inline">
            <span>{t('devices.frequency')}</span>
            <div class="freq">
              <input
                type="number"
                min="20"
                max="20000"
                step="10"
                value={snap.monitor.frequency}
                onchange={(e) => patch({ frequency: Number(e.currentTarget.value) || 440 })}
                aria-label={t('devices.tone_frequency')}
              />
              <span class="mono unit">Hz</span>
            </div>
          </label>
        </div>
      {/if}

      <LevelMeter
        label={t('devices.output_level')}
        left={meters.peak_l}
        right={meters.peak_r}
      />
    </section>
  </div>

  <section class="card flow-card">
    <div class="card-header"><div class="card-title">{t('devices.signal_path')}</div></div>
    <div class="flow">
      <span class="node">{t('devices.flow_mic')}</span>
      <span class="arrow">→</span>
      <span class="node">{t('devices.preamp')}</span>
      <span class="arrow">→</span>
      <span class="node">{t('devices.flow_eq')}</span>
      <span class="arrow">→</span>
      <span class="node">{t('devices.output_gain')}</span>
      <span class="arrow">→</span>
      <span class="node accent">{t('devices.sonora_out')}</span>
      <span class="arrow tail">↳ {t('devices.flow_pads')}</span>
    </div>
    <p class="note">{t('devices.test_note')}</p>
  </section>
</div>

<style>
  .devices {
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    padding-right: 4px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }

  .copy {
    margin: 0 0 14px;
    font-size: 12.5px;
    color: var(--muted);
    line-height: 1.55;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-bottom: 14px;
    font-size: 11px;
    color: var(--dim);
  }

  .field.inline {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0;
  }

  select,
  input[type='number'] {
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: 9px;
    padding: 8px 10px;
    color: var(--text);
    font-size: 12px;
    font-family: inherit;
    min-width: 0;
  }

  select:focus-visible,
  input:focus-visible {
    outline: 1px solid var(--accent-line);
    border-color: var(--accent-line);
  }

  .segmented {
    display: inline-flex;
    padding: 3px;
    gap: 2px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    margin-bottom: 6px;
  }

  .segmented button {
    padding: 6px 14px;
    border-radius: 7px;
    font-size: 11.5px;
    font-weight: 550;
    color: var(--dim);
    transition: background 0.15s ease, color 0.15s ease;
  }

  .segmented button:hover {
    color: var(--muted);
  }

  .segmented button.active {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .segmented.small button {
    padding: 5px 11px;
    font-size: 11px;
  }

  .mode-hint {
    margin: 0 0 12px;
    font-size: 11.5px;
    color: var(--dim);
  }

  .slider-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .slider-row input {
    flex: 1;
    height: 3px;
  }

  .value {
    font-size: 11px;
    color: var(--text);
    min-width: 38px;
    text-align: right;
  }

  .tone {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 10px 12px;
    margin-bottom: 14px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.18);
  }

  .tone .segmented {
    margin-bottom: 0;
  }

  .freq {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .freq input {
    width: 84px;
    font-family: var(--mono, ui-monospace, monospace);
  }

  .unit {
    font-size: 11px;
    color: var(--dim);
  }

  .hintline {
    margin: 14px 0 0;
    font-size: 11px;
    color: var(--dim);
    line-height: 1.5;
    border-left: 2px solid var(--accent-line);
    padding-left: 10px;
  }

  .flow-card {
    margin-bottom: 4px;
  }

  .flow {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    font-size: 11.5px;
  }

  .node {
    padding: 5px 11px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    color: var(--muted);
  }

  .node.accent {
    border-color: var(--accent-line);
    background: var(--accent-soft);
    color: var(--accent);
  }

  .arrow {
    color: var(--dim);
  }

  .arrow.tail {
    margin-left: 4px;
    font-size: 11px;
    color: var(--dim);
  }

  .note {
    margin: 12px 0 0;
    font-size: 11.5px;
    color: var(--dim);
    line-height: 1.55;
  }

  @media (max-width: 900px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
