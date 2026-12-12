<script lang="ts">
  import {
    BAND_KINDS,
    type BandKind,
    type ExtraEffect,
    type ExtraKind,
    type Preset,
    type Snapshot,
  } from './types';
  import * as ipc from './ipc';
  import { untrack } from 'svelte';
  import EqCurve from './EqCurve.svelte';
  import Knob from './Knob.svelte';
  import { t } from './i18n.svelte';

  let {
    snap,
    onupdate,
    onerror,
  }: {
    snap: Snapshot;
    onupdate: (snapshot: Snapshot) => void;
    onerror: (error: unknown) => void;
  } = $props();

  let selected = $state(4);
  let draft = $state<Preset>(untrack(() => $state.snapshot(snap.preset) as Preset));
  let syncKey = '';

  $effect(() => {
    const key = JSON.stringify(snap.preset);
    if (key !== syncKey) {
      syncKey = key;
      draft = $state.snapshot(snap.preset) as Preset;
    }
  });

  const current = $derived(draft.bands[selected] ?? draft.bands[0]);
  const selectedSupportsGain = $derived(
    current ? BAND_KINDS.find((k) => k.value === current.kind)?.gain ?? false : false,
  );

  async function guard(action: () => Promise<Snapshot>) {
    try {
      onupdate(await action());
    } catch (error) {
      onerror(error);
    }
  }

  function commitBand(index: number) {
    const band = draft.bands[index];
    if (!band) return;
    guard(() => ipc.setBand(index, $state.snapshot(band)));
  }

  function setKind(kind: BandKind) {
    const band = draft.bands[selected];
    if (!band) return;
    band.kind = kind;
    if (kind === 'high_pass' || kind === 'low_pass') band.gain_db = 0;
    commitBand(selected);
  }

  function toggleBand(index: number) {
    const band = draft.bands[index];
    if (!band) return;
    band.enabled = !band.enabled;
    commitBand(index);
  }

  function formatFreq(freq: number) {
    return freq >= 1000 ? `${(freq / 1000).toFixed(1)}k` : `${Math.round(freq)}`;
  }

  // -- extra effects -------------------------------------------------------

  interface ParamSpec {
    key: keyof ExtraEffect;
    labelKey: string;
    min: number;
    max: number;
    step: number;
    unit: string;
    digits: number;
  }

  interface EffectMeta {
    labelKey: string;
    badge: string;
    params: ParamSpec[];
    summary: (effect: ExtraEffect) => string;
  }

  const EFFECTS: Record<ExtraKind, EffectMeta> = {
    gain: {
      labelKey: 'fx.gain',
      badge: 'G',
      params: [
        { key: 'gain_db', labelKey: 'fx.level', min: -24, max: 12, step: 0.5, unit: 'dB', digits: 1 },
      ],
      summary: (effect) => `${effect.gain_db > 0 ? '+' : ''}${effect.gain_db.toFixed(1)} dB`,
    },
    convolver: {
      labelKey: 'fx.convolver',
      badge: 'IR',
      params: [
        { key: 'gain_db', labelKey: 'fx.level', min: -24, max: 12, step: 0.5, unit: 'dB', digits: 1 },
      ],
      summary: (effect) => `${effect.gain_db > 0 ? '+' : ''}${effect.gain_db.toFixed(1)} dB`,
    },
    compressor: {
      labelKey: 'fx.compressor',
      badge: 'C',
      params: [
        { key: 'threshold_db', labelKey: 'fx.threshold', min: -60, max: 0, step: 1, unit: 'dB', digits: 0 },
        { key: 'ratio', labelKey: 'fx.ratio', min: 1, max: 20, step: 0.5, unit: ':1', digits: 1 },
        { key: 'attack_ms', labelKey: 'fx.attack', min: 0.1, max: 200, step: 0.5, unit: 'ms', digits: 1 },
        { key: 'release_ms', labelKey: 'fx.release', min: 1, max: 1000, step: 5, unit: 'ms', digits: 0 },
      ],
      summary: (effect) => `${effect.threshold_db.toFixed(0)} dB · ${effect.ratio.toFixed(1)}:1`,
    },
    limiter: {
      labelKey: 'fx.limiter',
      badge: 'L',
      params: [
        { key: 'threshold_db', labelKey: 'fx.ceiling', min: -24, max: 0, step: 0.5, unit: 'dB', digits: 1 },
        { key: 'release_ms', labelKey: 'fx.release', min: 1, max: 1000, step: 5, unit: 'ms', digits: 0 },
      ],
      summary: (effect) => `${effect.threshold_db.toFixed(1)} dB`,
    },
    reverb: {
      labelKey: 'fx.reverb',
      badge: 'RV',
      params: [
        { key: 'decay_s', labelKey: 'fx.decay', min: 0.4, max: 15, step: 0.1, unit: 's', digits: 1 },
        { key: 'room_size', labelKey: 'fx.room', min: 0, max: 5, step: 0.1, unit: '', digits: 1 },
        { key: 'mix', labelKey: 'fx.wet', min: 0, max: 1, step: 0.01, unit: '', digits: 2 },
      ],
      summary: (effect) =>
        `${effect.decay_s.toFixed(1)} s · ${Math.round(effect.mix * 100)}% ${t('fx.wet')}`,
    },
    noise_gate: {
      labelKey: 'fx.gate',
      badge: 'NG',
      params: [
        { key: 'threshold_db', labelKey: 'fx.open', min: -70, max: 0, step: 1, unit: 'dB', digits: 0 },
        { key: 'release_ms', labelKey: 'fx.release', min: 10, max: 1000, step: 10, unit: 'ms', digits: 0 },
      ],
      summary: (effect) => `${effect.threshold_db.toFixed(0)} dB`,
    },
    dc_block: {
      labelKey: 'fx.dc',
      badge: 'DC',
      params: [],
      summary: () => t('fx.always_on'),
    },
  };

  interface CatalogItem {
    nameKey: string;
    descKey: string;
    kind: ExtraKind | null;
  }

  const CATALOG: CatalogItem[] = [
    { nameKey: 'fx.gain', descKey: 'fx.gain.desc', kind: 'gain' },
    { nameKey: 'fx.convolver', descKey: 'fx.convolver.desc', kind: 'convolver' },
    { nameKey: 'fx.compressor', descKey: 'fx.compressor.desc', kind: 'compressor' },
    { nameKey: 'fx.limiter', descKey: 'fx.limiter.desc', kind: 'limiter' },
    { nameKey: 'fx.reverb', descKey: 'fx.reverb.desc', kind: 'reverb' },
    { nameKey: 'fx.gate', descKey: 'fx.gate.desc', kind: 'noise_gate' },
    { nameKey: 'fx.dc', descKey: 'fx.dc.desc', kind: 'dc_block' },
    { nameKey: 'fx.deesser', descKey: 'fx.deesser.desc', kind: null },
    { nameKey: 'fx.bass', descKey: 'fx.bass.desc', kind: null },
    { nameKey: 'fx.loudness', descKey: 'fx.loudness.desc', kind: null },
    { nameKey: 'fx.denoise', descKey: 'fx.denoise.desc', kind: null },
    { nameKey: 'fx.pitch', descKey: 'fx.pitch.desc', kind: null },
    { nameKey: 'fx.stereo', descKey: 'fx.stereo.desc', kind: null },
    { nameKey: 'fx.voice', descKey: 'fx.voice.desc', kind: null },
  ];

  let pickerOpen = $state(false);
  let query = $state('');

  const visibleCatalog = $derived(
    CATALOG.filter((item) =>
      t(item.nameKey).toLowerCase().includes(query.trim().toLowerCase()),
    ),
  );

  function openPicker() {
    query = '';
    pickerOpen = true;
  }

  function closePicker() {
    pickerOpen = false;
  }

  function focusOnMount(node: HTMLInputElement) {
    node.focus();
  }

  async function addEffect(kind: ExtraKind) {
    closePicker();
    await guard(() => ipc.addEffect(kind));
  }

  function toggleEffect(effect: ExtraEffect) {
    effect.enabled = !effect.enabled;
    guard(() => ipc.setEffectEnabled(effect.id, effect.enabled));
  }

  function commitEffectGain(effect: ExtraEffect, db: number) {
    effect.gain_db = db;
    guard(() => ipc.setEffectGain(effect.id, db));
  }

  async function removeEffect(effect: ExtraEffect) {
    await guard(() => ipc.removeEffect(effect.id));
  }

  async function chooseImpulse(effect: ExtraEffect) {
    try {
      const path = await ipc.pickImpulse();
      if (!path) return;
      await guard(() => ipc.setEffectIr(effect.id, path));
    } catch (error) {
      onerror(error);
    }
  }

  function basename(path: string) {
    return path.split('/').pop() ?? path;
  }

  function effectMeta(effect: ExtraEffect) {
    return EFFECTS[effect.kind];
  }

  function commitEffectParam(effect: ExtraEffect, key: keyof ExtraEffect, value: number) {
    (effect[key] as number) = value;
    guard(() => ipc.setEffectParam(effect.id, key, value));
  }

  let limiterBusy = $state(false);

  function commitLimiter(patch: Partial<Preset['limiter']>) {
    const limiter = { ...draft.limiter, ...patch };
    draft.limiter = limiter;
    limiterBusy = true;
    guard(() => ipc.setLimiter(limiter)).finally(() => (limiterBusy = false));
  }
</script>

<div class="effects">
  <div class="main-col">
    <section class="card eq-card">
      <div class="card-header">
        <div>
          <div class="card-title">{t('effects.equalizer')}</div>
          <div class="sub">
            {t('effects.bands_active', {
              active: draft.bands.filter((b) => b.enabled).length,
              total: draft.bands.length,
            })}
          </div>
        </div>
        <div class="readout">
          <span class="mono">{formatFreq(current?.freq ?? 0)} Hz</span>
          <span class="sep">·</span>
          <span class="mono gain" class:none={!selectedSupportsGain}>
            {selectedSupportsGain && (current?.gain_db ?? 0) > 0 ? '+' : ''}{(current?.gain_db ?? 0).toFixed(1)} dB
          </span>
          <span class="sep">·</span>
          <span class="mono">Q {(current?.q ?? 1).toFixed(2)}</span>
        </div>
      </div>

      <div class="canvas">
        <EqCurve bind:preset={draft} bind:selected oncommit={commitBand} rate={snap.status.sample_rate || 48000} />
      </div>

      <div class="bands">
        {#each draft.bands as band, index}
          <button
            class="band-chip"
            class:selected={selected === index}
            class:off={!band.enabled}
            onclick={() => (selected = index)}
            ondblclick={() => toggleBand(index)}
            title={t('effects.double_click')}
          >
            <span class="chip-freq mono">{formatFreq(band.freq)}</span>
            <span class="chip-gain mono">{band.gain_db > 0 ? '+' : ''}{band.gain_db.toFixed(0)}</span>
          </button>
        {/each}
      </div>
    </section>

    <section class="card rack-card">
      <div class="card-header">
        <div>
          <div class="card-title">{t('effects.extra')}</div>
          <div class="sub">
            {draft.extras.length === 0
              ? t('effects.extra_hint')
              : t('effects.active_of', {
                  active: draft.extras.filter((effect) => effect.enabled).length,
                  total: draft.extras.length,
                })}
          </div>
        </div>
        <button class="add-effect" onclick={openPicker}>
          <span class="plus">+</span>
          {t('effects.add_effect')}
        </button>
      </div>

      {#if draft.extras.length === 0}
        <p class="rack-empty">{t('effects.rack_empty')}</p>
      {:else}
        <ul class="rack">
          {#each draft.extras as effect (effect.id)}
            <li class="rack-row" class:off={!effect.enabled}>
              <span class="kind" class:conv={effect.kind === 'convolver'}>
                {effectMeta(effect).badge}
              </span>

              <div class="rack-name">
                <span class="name">{t(effectMeta(effect).labelKey)}</span>
                {#if effect.kind === 'convolver'}
                  <button class="ir" onclick={() => chooseImpulse(effect)}>
                    {effect.ir ? basename(effect.ir) : t('effects.choose_ir')}
                  </button>
                {/if}
              </div>

              <div class="rack-params">
                {#each effectMeta(effect).params as param (param.key)}
                  <label class="param">
                    <span class="param-label">{t(param.labelKey)}</span>
                    <input
                      type="range"
                      min={param.min}
                      max={param.max}
                      step={param.step}
                      value={Number(effect[param.key] ?? 0)}
                      oninput={(e) =>
                        ((effect[param.key] as number) = Number(e.currentTarget.value))}
                      onchange={(e) =>
                        commitEffectParam(effect, param.key, Number(e.currentTarget.value))}
                      disabled={!effect.enabled}
                      aria-label={`${t(param.labelKey)} — ${t(effectMeta(effect).labelKey)}`}
                    />
                    <span class="value mono">
                      {Number(effect[param.key] ?? 0).toFixed(param.digits)}{param.unit}
                    </span>
                  </label>
                {/each}
                {#if effectMeta(effect).params.length === 0}
                  <span class="param-note">{effectMeta(effect).summary(effect)}</span>
                {/if}
              </div>

              <button
                class="switch"
                class:on={effect.enabled}
                onclick={() => toggleEffect(effect)}
                aria-label={`${t('effects.toggle')} ${t(effectMeta(effect).labelKey)}`}
              ></button>

              <button
                class="remove"
                onclick={() => removeEffect(effect)}
                aria-label={`${t('effects.remove')} ${t(effectMeta(effect).labelKey)}`}
                title={t('effects.remove')}
              >
                ×
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="card signal">
      <div class="card-header">
        <div class="card-title">{t('effects.signal_path')}</div>
        <span class="pill" class:ok={snap.status.chain_loaded} class:err={!snap.status.chain_loaded}>
          <span class="dot"></span>
          {snap.status.chain_loaded ? t('effects.chain_live') : t('effects.chain_offline')}
        </span>
      </div>

      <div class="nodes">
        <div class="node">
          <span class="node-name">{t('effects.input')}</span>
          <span class="node-detail mono">{snap.status.sink}</span>
        </div>
        <div class="link"></div>
        <div class="node accent">
          <span class="node-name">{t('effects.preamp')}</span>
          <span class="node-detail mono">{draft.preamp_db.toFixed(1)} dB</span>
        </div>
        <div class="link"></div>
        <div class="node accent">
          <span class="node-name">{t('effects.biquad')}</span>
          <span class="node-detail mono">
            {t('effects.nodes', { count: draft.bands.filter((b) => b.enabled).length })}
          </span>
        </div>
        {#each draft.extras.filter((effect) => effect.enabled) as effect (effect.id)}
          <div class="link"></div>
          <div class="node accent">
            <span class="node-name">{t(effectMeta(effect).labelKey)}</span>
            <span class="node-detail mono">{effectMeta(effect).summary(effect)}</span>
          </div>
        {/each}
        <div class="link"></div>
        <div class="node" class:disabled={!draft.limiter.enabled}>
          <span class="node-name">{t('effects.limiter')}</span>
          <span class="node-detail mono">
            {draft.limiter.enabled ? t('effects.pending') : t('effects.bypass')}
          </span>
        </div>
        <div class="link"></div>
        <div class="node">
          <span class="node-name">{t('effects.output')}</span>
          <span class="node-detail mono">{snap.status.source}</span>
        </div>
      </div>
      <p class="hint">{t('effects.graph_hint')}</p>
    </section>
  </div>

  <aside class="side-col">
    <section class="card">
      <div class="card-header"><div class="card-title">{t('effects.gain')}</div></div>
      <div class="knobs">
        <Knob
          bind:value={() => draft.preamp_db, (v) => (draft.preamp_db = v)}
          min={-24}
          max={12}
          step={0.5}
          label={t('effects.preamp')}
          oncommit={(v) => guard(() => ipc.setPreamp(v))}
        />
        <Knob
          bind:value={() => draft.output_gain_db, (v) => (draft.output_gain_db = v)}
          min={-24}
          max={12}
          step={0.5}
          label={t('effects.output')}
          oncommit={(v) => guard(() => ipc.setOutputGain(v))}
        />
        <div class="knob-note">
          <span class="mono">{(Math.pow(10, draft.preamp_db / 20) * 100).toFixed(0)}%</span>
          <span>{t('effects.effective_gain')}</span>
        </div>
      </div>
    </section>

    <section class="card">
      <div class="card-header">
        <div class="card-title">
          {t('effects.band', { number: selected + 1 })}
        </div>
        <button
          class="switch"
          class:on={current?.enabled}
          onclick={() => toggleBand(selected)}
          aria-label={t('effects.toggle_band')}
        ></button>
      </div>

      <div class="stack">
        <label class="field">
          <span class="field-label">{t('effects.shape')}</span>
          <select value={current?.kind} onchange={(e) => setKind(e.currentTarget.value as BandKind)}>
            {#each BAND_KINDS as kind}
              <option value={kind.value}>{kind.label}</option>
            {/each}
          </select>
        </label>

        <label class="field">
          <span class="field-label">{t('effects.frequency')}</span>
          <div class="inline">
            <input
              type="range"
              min="20"
              max="20000"
              step="1"
              value={Math.log10(current?.freq ?? 1000)}
              oninput={(e) => {
                const f = Math.pow(10, Number(e.currentTarget.value));
                if (current) current.freq = Math.round(f);
              }}
              onchange={() => commitBand(selected)}
            />
            <span class="value mono">{formatFreq(current?.freq ?? 0)} Hz</span>
          </div>
        </label>

        {#if selectedSupportsGain}
          <label class="field">
            <span class="field-label">{t('effects.level')}</span>
            <div class="inline">
              <input
                type="range"
                min="-18"
                max="18"
                step="0.1"
                value={current?.gain_db ?? 0}
                oninput={(e) => {
                  if (current) current.gain_db = Number(e.currentTarget.value);
                }}
                onchange={() => commitBand(selected)}
              />
              <span class="value mono">{(current?.gain_db ?? 0).toFixed(1)} dB</span>
            </div>
          </label>
        {/if}

        <label class="field">
          <span class="field-label">{t('effects.q_resonance')}</span>
          <div class="inline">
            <input
              type="range"
              min="0.3"
              max="8"
              step="0.01"
              value={current?.q ?? 1}
              oninput={(e) => {
                if (current) current.q = Number(e.currentTarget.value);
              }}
              onchange={() => commitBand(selected)}
            />
            <span class="value mono">{(current?.q ?? 1).toFixed(2)}</span>
          </div>
        </label>
      </div>
    </section>

    <section class="card">
      <div class="card-header">
        <div class="card-title">{t('effects.limiter')}</div>
        <button
          class="switch"
          class:on={draft.limiter.enabled}
          onclick={() => commitLimiter({ enabled: !draft.limiter.enabled })}
          aria-label={t('effects.toggle_limiter')}
        ></button>
      </div>
      <div class="stack" class:dim={!draft.limiter.enabled}>
        <label class="field">
          <span class="field-label">{t('fx.threshold')}</span>
          <div class="inline">
            <input
              type="range"
              min="-12"
              max="0"
              step="0.5"
              value={draft.limiter.threshold_db}
              oninput={(e) => (draft.limiter.threshold_db = Number(e.currentTarget.value))}
              onchange={() => commitLimiter({})}
              disabled={!draft.limiter.enabled}
            />
            <span class="value mono">{draft.limiter.threshold_db.toFixed(1)} dB</span>
          </div>
        </label>
        <label class="field">
          <span class="field-label">{t('fx.release')}</span>
          <div class="inline">
            <input
              type="range"
              min="20"
              max="500"
              step="10"
              value={draft.limiter.release_ms}
              oninput={(e) => (draft.limiter.release_ms = Number(e.currentTarget.value))}
              onchange={() => commitLimiter({})}
              disabled={!draft.limiter.enabled}
            />
            <span class="value mono">{draft.limiter.release_ms.toFixed(0)} ms</span>
          </div>
        </label>
        <p class="hint tiny">{t('effects.limiter_hint')}</p>
      </div>
    </section>
  </aside>
</div>

{#if pickerOpen}
  <div class="scrim">
    <div
      class="picker"
      role="dialog"
      aria-modal="true"
      aria-label={t('effects.add_effect')}
      tabindex="-1"
    >
      <div class="picker-head">
        <input
          class="search"
          bind:value={query}
          placeholder={t('effects.picker_search')}
          aria-label={t('effects.picker_search')}
          use:focusOnMount
        />
        <button class="picker-close" onclick={closePicker} aria-label={t('app.close')}>×</button>
      </div>

      <ul class="picker-list">
        {#each visibleCatalog as item (item.nameKey)}
          <li class="pick-row" class:disabled={!item.kind}>
            <div class="pick-info">
              <span class="pick-name">{t(item.nameKey)}</span>
              <span class="pick-desc">{t(item.descKey)}</span>
            </div>
            <button
              class="pick-add"
              disabled={!item.kind}
              onclick={() => item.kind && addEffect(item.kind)}
              aria-label={`${t('effects.add_effect')} — ${t(item.nameKey)}`}
            >
              +
            </button>
          </li>
        {/each}
      </ul>

      <p class="picker-foot">{t('effects.picker_note')}</p>
    </div>
  </div>
{/if}

<svelte:window
  onkeydown={(event) => {
    if (event.key === 'Escape' && pickerOpen) closePicker();
  }}
/>

<style>
  .effects {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 296px;
    gap: 16px;
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    align-content: start;
    grid-auto-rows: max-content;
    padding-right: 4px;
    scrollbar-width: thin;
    scrollbar-color: var(--surface-3) transparent;
  }

  .main-col {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 0;
  }

  .side-col {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .eq-card {
    display: flex;
    flex-direction: column;
    min-height: 400px;
  }

  .sub {
    font-size: 12px;
    color: var(--dim);
    margin-top: 2px;
  }

  .readout {
    display: flex;
    white-space: nowrap;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--muted);
    background: var(--surface);
    border: 1px solid var(--line);
    padding: 6px 11px;
    border-radius: 999px;
  }

  .readout .gain {
    color: var(--accent);
  }

  .readout .gain.none {
    color: var(--dim);
    text-decoration: line-through;
  }

  .readout .sep {
    color: #333d46;
  }

  .canvas {
    flex: 1;
    min-height: 230px;
    margin: 0 -4px;
  }

  .bands {
    display: grid;
    grid-template-columns: repeat(10, minmax(0, 1fr));
    gap: 6px;
    margin-top: 12px;
  }

  .band-chip {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
    padding: 7px 2px;
    border-radius: 9px;
    border: 1px solid var(--line);
    background: var(--surface);
    transition: all 0.14s ease;
  }

  .band-chip:hover {
    border-color: var(--line-strong);
    background: var(--surface-3);
  }

  .band-chip.selected {
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }

  .band-chip.off {
    opacity: 0.38;
  }

  .chip-freq {
    font-size: 10.5px;
    color: var(--muted);
  }

  .band-chip.selected .chip-freq {
    color: var(--accent);
  }

  .chip-gain {
    font-size: 10px;
    color: var(--dim);
  }

  .signal {
    flex: none;
  }

  .nodes {
    display: flex;
    align-items: stretch;
    gap: 0;
  }

  .node {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 9px 11px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--line);
  }

  .node.accent {
    border-color: var(--accent-line);
    background: var(--accent-soft);
  }

  .node.disabled {
    opacity: 0.4;
  }

  .node-name {
    font-size: 11px;
    color: var(--muted);
    white-space: nowrap;
  }

  .node-detail {
    font-size: 10.5px;
    color: var(--dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .node.accent .node-name {
    color: var(--accent);
  }

  .link {
    width: 14px;
    align-self: center;
    height: 1px;
    background: var(--line-strong);
  }

  .hint {
    margin: 12px 0 0;
    font-size: 11.5px;
    color: var(--dim);
    line-height: 1.5;
  }

  .hint.tiny {
    margin: 2px 0 0;
    font-size: 11px;
  }

  .knobs {
    display: flex;
    justify-content: space-around;
    align-items: center;
    gap: 8px;
  }

  .knob-note {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 10.5px;
    color: var(--dim);
    max-width: 74px;
  }

  .knob-note .mono {
    font-size: 15px;
    color: var(--text);
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .stack.dim {
    opacity: 0.45;
  }

  .inline {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .inline .value {
    font-size: 11px;
    color: var(--muted);
    min-width: 62px;
    text-align: right;
  }
  .add-effect {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 550;
    color: var(--text);
    padding: 7px 12px 7px 10px;
    border-radius: 9px;
    border: 1px solid var(--accent-line);
    background: var(--accent-soft);
    transition: background 0.15s ease, border-color 0.15s ease;
  }

  .add-effect:hover {
    background: var(--accent-soft-strong, rgba(160, 240, 44, 0.16));
    border-color: var(--accent);
  }

  .add-effect .plus {
    color: var(--accent);
    font-size: 15px;
    line-height: 1;
  }

  .rack {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .rack-row {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) 34px 24px;
    grid-template-areas:
      'badge name switch remove'
      'badge params switch remove';
    align-items: center;
    column-gap: 12px;
    row-gap: 7px;
    padding: 10px 0;
    border-top: 1px solid var(--line);
  }

  .rack-row:first-child {
    border-top: none;
  }

  .rack-row.off .rack-name,
  .rack-row.off .rack-params {
    opacity: 0.45;
  }

  .kind {
    grid-area: badge;
    align-self: start;
    margin-top: 2px;
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.02em;
    color: var(--accent);
    background: var(--accent-soft);
    border: 1px solid var(--accent-line);
  }

  .kind.conv {
    color: #8fd0ff;
    background: rgba(110, 180, 255, 0.1);
    border-color: rgba(110, 180, 255, 0.3);
  }

  .rack-name {
    grid-area: name;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    min-width: 0;
  }

  .rack-name .name {
    font-size: 12.5px;
    color: var(--text);
  }

  .ir {
    max-width: 100%;
    font-size: 10.5px;
    color: var(--dim);
    padding: 3px 7px;
    border-radius: 6px;
    border: 1px dashed var(--line-strong);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ir:hover {
    color: var(--muted);
    border-color: var(--accent-line);
  }

  .rack-params {
    grid-area: params;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 18px;
    min-width: 0;
  }

  .param {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }

  .param-label {
    font-size: 10px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--dim);
  }

  .param input {
    width: 84px;
    height: 3px;
  }

  .param .value {
    min-width: 52px;
    font-size: 10.5px;
    color: var(--muted);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .param-note {
    font-size: 10.5px;
    color: var(--dim);
  }

  .rack-row .switch {
    grid-area: switch;
  }

  .remove {
    grid-area: remove;
    color: var(--dim);
    font-size: 16px;
    line-height: 1;
    border-radius: 6px;
    padding: 2px 4px;
  }

  .remove:hover {
    color: #ff9b86;
  }

  .rack-empty {
    margin: 4px 0 2px;
    font-size: 11.5px;
    color: var(--dim);
    line-height: 1.55;
    border-left: 2px solid var(--accent-line);
    padding-left: 10px;
  }

  .scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: grid;
    place-items: center;
    padding: 24px;
    background: rgba(3, 5, 3, 0.62);
    backdrop-filter: blur(5px);
  }

  .picker {
    width: min(460px, 100%);
    max-height: min(72vh, 620px);
    display: flex;
    flex-direction: column;
    border-radius: 16px;
    border: 1px solid var(--line-strong);
    background: var(--panel, #0f1310);
    box-shadow: 0 30px 80px -30px rgba(0, 0, 0, 0.9);
    overflow: hidden;
  }

  .picker-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 14px 12px;
    border-bottom: 1px solid var(--line);
  }

  .search {
    flex: 1;
    height: 38px;
    border-radius: 9px;
    border: 1px solid var(--accent-line);
    background: var(--surface);
    color: var(--text);
    padding: 0 12px;
    font-size: 13px;
  }

  .search:focus {
    outline: none;
    border-color: var(--accent);
  }

  .picker-close {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    border: 1px solid var(--line);
    color: var(--muted);
    font-size: 18px;
    line-height: 1;
  }

  .picker-close:hover {
    color: var(--text);
    background: var(--surface-3);
  }

  .picker-list {
    list-style: none;
    margin: 0;
    padding: 6px 8px;
    overflow-y: auto;
  }

  .pick-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 8px;
    border-radius: 10px;
  }

  .pick-row:hover {
    background: var(--surface);
  }

  .pick-row.disabled:hover {
    background: transparent;
  }

  .pick-info {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .pick-name {
    font-size: 13px;
    color: var(--text);
  }

  .pick-row.disabled .pick-name {
    color: var(--dim);
  }

  .pick-desc {
    font-size: 11px;
    color: var(--dim);
    line-height: 1.4;
  }

  .pick-add {
    width: 30px;
    height: 30px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 8px;
    border: 1px solid var(--line-strong);
    background: var(--surface-2);
    color: var(--muted);
    font-size: 17px;
    line-height: 1;
  }

  .pick-add:not(:disabled):hover {
    color: #0a0f02;
    background: var(--accent);
    border-color: var(--accent);
  }

  .pick-add:disabled {
    opacity: 0.28;
    cursor: not-allowed;
  }

  .picker-foot {
    margin: 0;
    padding: 11px 16px 14px;
    border-top: 1px solid var(--line);
    font-size: 10.5px;
    color: var(--dim);
    line-height: 1.5;
  }

  @media (max-width: 900px) {
    .effects {
      grid-template-columns: minmax(0, 1fr);
    }

    .side-col {
      flex-direction: row;
      flex-wrap: wrap;
      align-items: flex-start;
    }

    .side-col > :global(.card) {
      flex: 1 1 250px;
    }

    .nodes {
      flex-wrap: wrap;
      gap: 6px;
    }

    .link {
      display: none;
    }

    .node {
      flex: 1 1 120px;
    }
  }
</style>
