<script lang="ts">
  import { onMount } from 'svelte';
  import * as ipc from './ipc';
  import { t } from './i18n.svelte';
  import type { AudioStream } from './types';

  let { onerror }: { onerror: (error: unknown) => void } = $props();

  let list = $state<AudioStream[]>([]);
  let loaded = $state(false);
  // A slider being dragged must not be yanked back by the 1.5 s poll.
  let dragging = $state(false);

  const players = $derived(list.filter((s) => s.playback));
  const recorders = $derived(list.filter((s) => !s.playback));

  async function refresh() {
    if (dragging) return;
    try {
      list = await ipc.streams();
      loaded = true;
    } catch (error) {
      onerror(error);
    }
  }

  onMount(() => {
    refresh();
    const id = setInterval(refresh, 1500);
    return () => clearInterval(id);
  });

  async function setVolume(stream: AudioStream, value: number) {
    stream.volume = value;
    try {
      list = await ipc.setStreamVolume(stream.id, value);
    } catch (error) {
      onerror(error);
      refresh();
    }
  }

  async function toggleMute(stream: AudioStream) {
    const muted = !stream.muted;
    stream.muted = muted;
    try {
      list = await ipc.setStreamMute(stream.id, muted);
    } catch (error) {
      onerror(error);
      refresh();
    }
  }

  const percent = (volume: number) => `${Math.round(volume * 100)}%`;
</script>

<div class="streams scroll">
  <div class="grid">
    <section class="card">
      <div class="card-header">
        <div class="card-title">{t('streams.players')}</div>
        <span class="pill" class:ok={players.length > 0} class:warn={players.length === 0}>
          <span class="dot"></span>
          {t(players.length === 1 ? 'streams.app_one' : 'streams.app_many', {
            count: players.length,
          })}
        </span>
      </div>
      <p class="copy">{t('streams.players_copy')}</p>

      {#if !loaded}
        <p class="empty">{t('streams.reading')}</p>
      {:else if players.length === 0}
        <p class="empty">{t('streams.empty_players')}</p>
      {:else}
        <ul class="rows">
          {#each players as stream (stream.id)}
            <li class="row" class:muted={stream.muted}>
              <div class="meta">
                <span class="app">{stream.app}</span>
                <span class="title">{stream.title}</span>
              </div>
              <button
                class="mute"
                class:on={stream.muted}
                onclick={() => toggleMute(stream)}
                aria-pressed={stream.muted}
                aria-label={t(stream.muted ? 'streams.unmute_app' : 'streams.mute_app', {
                  app: stream.app,
                })}
              >
                {stream.muted ? t('streams.muted') : t('streams.mute')}
              </button>
              <div class="level">
                <input
                  type="range"
                  min="0"
                  max="1.5"
                  step="0.01"
                  value={stream.volume}
                  onpointerdown={() => (dragging = true)}
                  onpointerup={() => (dragging = false)}
                  oninput={(e) => (stream.volume = Number(e.currentTarget.value))}
                  onchange={(e) => {
                    dragging = false;
                    setVolume(stream, Number(e.currentTarget.value));
                  }}
                  aria-label={t('streams.volume_for', { app: stream.app })}
                />
                <span class="value mono">{percent(stream.volume)}</span>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="card">
      <div class="card-header">
        <div class="card-title">{t('streams.recorders')}</div>
        <span class="pill" class:ok={recorders.length > 0} class:warn={recorders.length === 0}>
          <span class="dot"></span>
          {t(recorders.length === 1 ? 'streams.app_one' : 'streams.app_many', {
            count: recorders.length,
          })}
        </span>
      </div>
      <p class="copy">{t('streams.recorders_copy')}</p>

      {#if !loaded}
        <p class="empty">{t('streams.reading')}</p>
      {:else if recorders.length === 0}
        <p class="empty">{t('streams.empty_recorders_hint')}</p>
      {:else}
        <ul class="rows">
          {#each recorders as stream (stream.id)}
            <li class="row" class:muted={stream.muted}>
              <div class="meta">
                <span class="app">{stream.app}</span>
                <span class="title">{stream.title}</span>
              </div>
              <button
                class="mute"
                class:on={stream.muted}
                onclick={() => toggleMute(stream)}
                aria-pressed={stream.muted}
                aria-label={t(stream.muted ? 'streams.unmute_app' : 'streams.mute_app', {
                  app: stream.app,
                })}
              >
                {stream.muted ? t('streams.muted') : t('streams.mute')}
              </button>
              <div class="level">
                <input
                  type="range"
                  min="0"
                  max="1.5"
                  step="0.01"
                  value={stream.volume}
                  onpointerdown={() => (dragging = true)}
                  onpointerup={() => (dragging = false)}
                  oninput={(e) => (stream.volume = Number(e.currentTarget.value))}
                  onchange={(e) => {
                    dragging = false;
                    setVolume(stream, Number(e.currentTarget.value));
                  }}
                  aria-label={t('streams.volume_for', { app: stream.app })}
                />
                <span class="value mono">{percent(stream.volume)}</span>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  </div>

  <section class="card note-card">
    <div class="card-header"><div class="card-title">{t('streams.about')}</div></div>
    <p class="note">{t('streams.about_hint')}</p>
  </section>
</div>

<style>
  .streams {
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
    align-items: start;
  }

  .copy {
    margin: 0 0 12px;
    font-size: 12.5px;
    color: var(--muted);
    line-height: 1.55;
  }

  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 170px;
    align-items: center;
    gap: 12px;
    padding: 10px 0;
    border-top: 1px solid var(--line);
  }

  .row:first-child {
    border-top: none;
  }

  .row.muted .meta {
    opacity: 0.5;
  }

  .meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .app {
    font-size: 12.5px;
    font-weight: 550;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .title {
    font-size: 11px;
    color: var(--dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mute {
    font-size: 11px;
    font-weight: 550;
    padding: 5px 10px;
    border-radius: 7px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    color: var(--dim);
    transition: color 0.15s ease, border-color 0.15s ease, background 0.15s ease;
  }

  .mute:hover {
    color: var(--muted);
  }

  .mute.on {
    color: #ff9b86;
    border-color: rgba(255, 155, 134, 0.35);
    background: rgba(255, 155, 134, 0.1);
  }

  .level {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .level input {
    flex: 1;
    min-width: 0;
    height: 3px;
  }

  .value {
    font-size: 10.5px;
    color: var(--muted);
    min-width: 52px;
    text-align: right;
  }

  .empty {
    margin: 6px 0 2px;
    font-size: 12px;
    color: var(--dim);
    line-height: 1.6;
    border-left: 2px solid var(--accent-line);
    padding-left: 10px;
  }

  .note-card {
    margin-bottom: 4px;
  }

  .note {
    margin: 0;
    font-size: 11.5px;
    color: var(--dim);
    line-height: 1.6;
  }


  @media (max-width: 900px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
