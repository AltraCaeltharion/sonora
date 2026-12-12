<script lang="ts">
  import { onMount } from 'svelte';
  import * as ipc from './ipc';
  import { comboFromEvent, hotkeyCapture, markTriggered, padTrigger } from './hotkeys.svelte';
  import { t } from './i18n.svelte';
  import type { Snapshot, SoundPad } from './types';

  let {
    snap,
    onupdate,
    onerror,
  }: {
    snap: Snapshot;
    onupdate: (snapshot: Snapshot) => void;
    onerror: (error: unknown) => void;
  } = $props();

  const SLOT_COLORS = ['#c3f53f', '#5eead4', '#7dd3fc', '#c4b5fd', '#fca5a5', '#fcd34d'];

  let importing = $state(false);
  let volumes = $state<Record<number, number>>({});

  const capturing = $derived(hotkeyCapture.padId);

  async function guard(action: () => Promise<Snapshot>) {
    try {
      onupdate(await action());
    } catch (error) {
      onerror(error);
    }
  }

  onMount(() => {
    // Capture phase so the global playback handler in App never sees the
    // keypress that is being assigned to a pad.
    function onKey(event: KeyboardEvent) {
      const id = hotkeyCapture.padId;
      if (id === null) return;
      event.preventDefault();
      event.stopPropagation();

      if (event.key === 'Escape') {
        hotkeyCapture.padId = null;
        return;
      }
      if (event.key === 'Backspace' || event.key === 'Delete') {
        hotkeyCapture.padId = null;
        guard(() => ipc.setPadHotkey(id, null));
        return;
      }
      const combo = comboFromEvent(event);
      if (!combo) return;
      hotkeyCapture.padId = null;
      guard(() => ipc.setPadHotkey(id, combo));
    }
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      // Leaving the tab mid-capture must not leave the global handler blocked.
      hotkeyCapture.padId = null;
    };
  });

  function toggleCapture(pad: SoundPad) {
    hotkeyCapture.padId = capturing === pad.id ? null : pad.id;
  }

  async function addSounds() {
    importing = true;
    try {
      const paths = await ipc.pickSoundFiles();
      if (paths.length) onupdate(await ipc.importSounds(paths));
    } catch (error) {
      onerror(error);
    } finally {
      importing = false;
    }
  }

  async function play(pad: SoundPad) {
    markTriggered(pad.id);
    try {
      await ipc.playPad(pad.id);
    } catch (error) {
      onerror(error);
    }
  }

  async function remove(pad: SoundPad) {
    await guard(() => ipc.removePad(pad.id));
  }

  function formatDuration(seconds: number) {
    if (!seconds) return '—';
    const m = Math.floor(seconds / 60);
    const s = seconds % 60;
    return m > 0 ? `${m}:${s.toFixed(0).padStart(2, '0')}` : `${s.toFixed(1)}s`;
  }

  const isFlashing = (id: number) => padTrigger.id === id && padTrigger.at > Date.now() - 420;

  async function stopEverything() {
    try {
      await ipc.stopAll();
    } catch (error) {
      onerror(error);
    }
  }
</script>

<div class="soundboard">
  <div class="toolbar">
    <div class="left">
      <div class="card-title">{t('soundboard.title')}</div>
      <p class="hint">
        {t(snap.pads.length === 1 ? 'soundboard.count_one' : 'soundboard.count_other', {
          count: snap.pads.length,
        })}
        · {t('soundboard.hint', { node: snap.status.sink })}
        {t('soundboard.hotkey_hint')}
      </p>
    </div>
    <div class="actions">
      <button class="btn ghost" onclick={stopEverything}>■ {t('soundboard.stop_all')}</button>
      <button class="btn accent" onclick={addSounds} disabled={importing}>
        {importing ? t('soundboard.importing') : `+ ${t('soundboard.add')}`}
      </button>
    </div>
  </div>

  {#if snap.pads.length === 0}
    <div class="empty card">
      <div class="empty-icon">♪</div>
      <h2>{t('soundboard.empty_title')}</h2>
      <p>{t('soundboard.empty_hint')}</p>
      <button class="btn accent" onclick={addSounds} disabled={importing}>
        {t('soundboard.add_first')}
      </button>
    </div>
  {:else}
    <div class="grid scroll">
      {#each snap.pads as pad}
        {@const color = SLOT_COLORS[pad.slot % SLOT_COLORS.length]}
        {@const volume = volumes[pad.id] ?? pad.volume}
        <div class="pad" class:flash={isFlashing(pad.id)} style="--accent-pad: {color}">
          <button
            class="hit-area"
            onclick={() => play(pad)}
            aria-label={t('soundboard.play', { name: pad.name })}
          >
            <span class="badge mono">{formatDuration(pad.duration_s)}</span>
            <span class="name">{pad.name}</span>
            <span class="path mono">{pad.path.split('/').pop()}</span>
          </button>
          <div class="foot">
            <input
              type="range"
              min="0"
              max="1.5"
              step="0.01"
              value={volume}
              oninput={(e) => (volumes = { ...volumes, [pad.id]: Number(e.currentTarget.value) })}
              onchange={(e) => guard(() => ipc.setPadVolume(pad.id, Number(e.currentTarget.value)))}
              aria-label={t('soundboard.pad_volume')}
            />
            <button
              class="key"
              class:listening={capturing === pad.id}
              onclick={() => toggleCapture(pad)}
              aria-label={t(pad.hotkey ? 'soundboard.change_shortcut_for' : 'soundboard.set_shortcut_for', {
                name: pad.name,
              })}
              title={t(pad.hotkey ? 'soundboard.change_shortcut' : 'soundboard.bind_shortcut')}
            >
              {capturing === pad.id ? '…' : (pad.hotkey ?? t('soundboard.key'))}
            </button>
            <button
              class="remove"
              onclick={() => remove(pad)}
              aria-label={t('soundboard.remove', { name: pad.name })}
            >×</button>
          </div>
        </div>
      {/each}

      <button class="pad add" onclick={addSounds} disabled={importing}>
        <span class="plus">+</span>
        <span>{t('soundboard.add')}</span>
      </button>
    </div>
  {/if}
</div>

<style>
  .soundboard {
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100%;
    min-height: 0;
  }

  .toolbar {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }

  .hint {
    margin: 4px 0 0;
    font-size: 12px;
    color: var(--dim);
  }

  .actions {
    display: flex;
    gap: 8px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(196px, 1fr));
    gap: 12px;
    align-content: start;
    overflow-y: auto;
    padding-right: 4px;
    min-height: 0;
  }

  .pad {
    position: relative;
    display: flex;
    flex-direction: column;
    border-radius: var(--radius);
    border: 1px solid var(--line);
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    overflow: hidden;
    transition: border-color 0.15s ease, transform 0.12s ease, box-shadow 0.2s ease;
    min-height: 118px;
  }

  .pad::before {
    content: '';
    position: absolute;
    inset: 0 0 auto 0;
    height: 2px;
    background: var(--accent-pad);
    opacity: 0.55;
  }

  .pad:hover {
    border-color: var(--line-strong);
    transform: translateY(-1px);
  }

  .pad.flash {
    border-color: var(--accent-pad);
    box-shadow: 0 0 0 1px var(--accent-pad), 0 8px 26px -14px var(--accent-pad);
  }

  .hit-area {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 14px 14px 8px;
    text-align: left;
    width: 100%;
  }

  .badge {
    font-size: 10px;
    color: var(--dim);
    background: var(--surface-3);
    border-radius: 999px;
    padding: 2px 7px;
    margin-bottom: 6px;
  }

  .name {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }

  .path {
    font-size: 10.5px;
    color: var(--dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }

  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px 11px;
    border-top: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.18);
  }

  .foot input {
    height: 3px;
    flex: 1;
    min-width: 0;
  }

  .key {
    font-family: var(--mono, ui-monospace, monospace);
    font-size: 9.5px;
    line-height: 1;
    color: var(--muted);
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 4px 6px;
    background: var(--surface-3);
    max-width: 62px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: none;
  }

  .key:hover {
    color: var(--accent);
    border-color: var(--accent-line);
  }

  .key.listening {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--accent-soft);
    animation: key-pulse 1s ease-in-out infinite;
  }

  @keyframes key-pulse {
    50% {
      opacity: 0.45;
    }
  }

  .remove {
    color: var(--dim);
    font-size: 15px;
    line-height: 1;
    padding: 2px 4px;
    border-radius: 6px;
  }

  .remove:hover {
    color: var(--danger);
    background: rgba(255, 122, 122, 0.1);
  }

  .pad.add {
    align-items: center;
    justify-content: center;
    gap: 6px;
    border-style: dashed;
    background: transparent;
    color: var(--dim);
    font-size: 12.5px;
    min-height: 118px;
  }

  .pad.add:hover {
    color: var(--accent);
    border-color: var(--accent-line);
    background: var(--accent-soft);
    transform: none;
  }

  .pad.add::before {
    display: none;
  }

  .plus {
    font-size: 22px;
    line-height: 1;
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
    border-style: dashed;
  }

  .empty h2 {
    margin: 0;
    font-size: 17px;
  }

  .empty p {
    margin: 0;
    max-width: 380px;
    color: var(--dim);
    font-size: 12.5px;
  }

  .empty-icon {
    width: 54px;
    height: 54px;
    border-radius: 16px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 24px;
    border: 1px solid var(--accent-line);
  }
</style>
