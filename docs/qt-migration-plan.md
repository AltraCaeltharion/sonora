# Sonora — Rencana Migrasi UI ke Qt 6 / QML

Status: **rencana, belum ada kode yang diubah.**
Tanggal: 12 Desember 2026
Keputusan pemilik proyek: UI pindah ke **Qt 6 + QML**; Rust tetap menjadi audio engine + DSP.

---

## 1. Ringkasan

Migrasi ini **bukan** penulisan ulang aplikasi. Yang diganti hanya lapisan presentasi:

```
SEKARANG                          TARGET
┌───────────────────────┐         ┌───────────────────────┐
│ Svelte 5 + TS (6.569  │         │ QML + Qt Quick        │
│ LOC) + Tauri IPC      │  ───▶   │ (ditulis baru)        │
├───────────────────────┤         ├───────────────────────┤
│ Tauri shell (343 LOC) │         │ cxx-qt bridge (baru)  │
├───────────────────────┤         ├───────────────────────┤
│ sonora-engine (Rust)  │  tetap  │ sonora-engine (Rust)  │
│ sonora-core   (Rust)  │  utuh   │ sonora-core   (Rust)  │
└───────────────────────┘         └───────────────────────┘
```

Diverifikasi di repo: `crates/core` dan `crates/engine` **tidak memiliki satu pun
dependensi Tauri** (grep `tauri` di `crates/` → kosong). Keduanya hanya memakai
`serde`, `pipewire`, `pipewire-sys`, `symphonia`, `crossbeam-queue`, `bytemuck`,
`thiserror`, `log`, `libc`.

Artinya: seluruh DSP, hosting `filter-chain`, routing PipeWire, soundboard,
persistensi, dan model data **dipertahankan 100 %**. Yang perlu dibangun ulang
adalah UI (6.569 LOC) dan shell IPC tipis (343 LOC) — diganti dengan bridge
terstruktur.

### Lingkungan yang sudah tersedia di mesin ini

| Komponen | Versi / status |
| --- | --- |
| Qt | **6.12.1** (`qt6-base`, `qt6-declarative`, `qt6-svg`, `qt6-graphs`, `qt6-multimedia`, `qt6-5compat`, `qt6-wayland`) |
| Kirigami | 6.32.0 + kirigami-addons 1.16.2 (opsional, tidak dijadikan dependensi inti) |
| CMake | 4.5.1 |
| Rust | workspace edition 2024, rust-version 1.87 |
| `cxx-qt` | 0.10.0 stabil (rilis Agustus 2026, upstream menyatakan dukungan "all Qt 6 versions") |
| `qmetaobject` | terakhir dirilis 2023 → **tidak dipilih** (tidak aktif) |
| crates.io | dapat diakses (`static.crates.io` → 200) |

Catatan: versi Qt 6.12 yang sangat baru perlu dibuktikan kompatibel dengan
`cxx-qt` 0.10 lewat spike F0, bukan diasumsikan.

---

## 2. Inventaris kondisi saat ini

### 2.1 Kode UI yang akan digantikan

| File | LOC | Isi |
| --- | --- | --- |
| `apps/desktop/src/lib/EffectsView.svelte` | 1.220 | EQ graph, rack efek, picker katalog, slider per jenis |
| `apps/desktop/src/lib/i18n.svelte.ts` | 1.180 | kamus 4 bahasa (EN/ID/JA/ES) |
| `apps/desktop/src/App.svelte` | 542 | rail navigasi, tab, routing halaman |
| `apps/desktop/src/lib/DevicesView.svelte` | 429 | perangkat, monitor, test tone |
| `apps/desktop/src/lib/SoundboardView.svelte` | 425 | pad, hotkey, volume, master |
| `apps/desktop/src/lib/SettingsView.svelte` | 345 | preferensi, bahasa, aksen, status engine |
| `apps/desktop/src/app.css` | 328 | token warna/layout |
| `apps/desktop/src/lib/StreamsView.svelte` | 322 | players/recorders per aplikasi |
| `apps/desktop/src/lib/mock.ts` | 303 | data palsu untuk mode browser (tidak dibawa) |
| `apps/desktop/src/lib/EqCurve.svelte` | 295 | kurva respons |
| `apps/desktop/src/lib/RoutingView.svelte` | 260 | routing node |
| `apps/desktop/src/lib/Knob.svelte` | 165 | knob drag |
| `apps/desktop/src/lib/ipc.ts` | 160 | 27 pembungkus command |
| `apps/desktop/src/lib/dsp.ts` | 143 | perhitungan kurva di klien |
| `apps/desktop/src/lib/types.ts` | 124 | tipe payload |
| `apps/desktop/src/lib/hotkeys.svelte.ts` | 98 | global hotkey pad |
| `apps/desktop/src/lib/prefs.svelte.ts` | 88 | persistensi preferensi (localStorage) |
| `apps/desktop/src/lib/LevelMeter.svelte` | 88 | meter L/R |
| `apps/desktop/src/lib/Logo.svelte` | 47 | logo SVG |

### 2.2 Shell IPC yang akan digantikan

`apps/desktop/src-tauri/src/lib.rs` — 343 baris, 27 command, mendefinisikan
`Snapshot`, `Meters`, dan seluruh handler. Tauri plugin yang dipakai hanya
`dialog` (file picker) dan `core:default`.

### 2.3 Yang dipertahankan tanpa perubahan

- `crates/core` — `Preset`, `EqBand`, `ExtraKind`/`ExtraEffect`, `SoundPad`,
  `EngineStatus`, `Meters`, `MonitorConfig`, `AudioStream`, `AudioDevice`,
  clamping parameter, default per jenis efek.
- `crates/engine` — `audio.rs` (RT callback, chunk-size yang benar, soundboard
  mixing), `dsp.rs` (RBJ biquad + kurva), `filterchain.rs` (graph stereo,
  Calf LV2, LSP gate, builtin gain/convolver/dcblock, deteksi bundle),
  `sound.rs` (decode symphonia), persistensi `config.json`.
- `crates/engine/examples/{pad_probe,engine_probe,chain_probe}.rs` — probe
  validasi headless, dipakai sebagai regression test selama migrasi.
- Aset merek di `../sonora logo/`, `../sonora preview/`, serta ikon di
  `apps/desktop/src-tauri/icons/` (dipakai ulang untuk AppImage/Flatpak).
- Format konfigurasi pengguna `$XDG_CONFIG_HOME/sonora/config.json`.

### 2.4 Yang dipensiunkan setelah parity

Svelte/Vite/Tauri: `apps/desktop/src/**`, `package.json`, `pnpm-lock.yaml`,
`vite.config.ts`, `tsconfig.json`, `src-tauri/**`, `dist/`, `node_modules/`.
**Tidak dihapus sebelum** aplikasi Qt lulus checklist parity (bagian 10).

---

## 3. Pilihan bridge Rust ↔ Qt

Tiga kandidat, dievaluasi berdasarkan kebutuhan: QObject dengan property
reaktif, model list, signal lintas thread, dan paket distribusi.

| Kandidat | Kelebihan | Kekurangan | Putusan |
| --- | --- | --- | --- |
| **cxx-qt 0.10** | Dukungan resmi KDAB, tipe QObject/QML otomatis, `qt_thread().queue()` untuk marshal ke UI thread, terpelihara (rilis 2026), integrasi CMake/QML module | Perlu build C++ (CMake + corrosion), kurva belajar makro `#[qobject]`/`#[qsignal]` | **Pilihan utama** |
| `qmetaobject` | Tanpa langkah C++ | Tidak ada rilis sejak 2023, Qt 6.12 belum tentu didukung | Cadangan darurat |
| Bridge manual (C ABI + QObject C++) | Kontrol penuh, dependensi minimal | Banyak kode boilerplate, rawan bug ownership/thread | Fallback kedua |

**Aturan:** bridge hanya boleh mengekspos operasi tingkat-domain
(`setParam`, `moveEffect`, `playPad`), bukan pointer ke struct internal engine.
Semua tipe yang menyeberang harus `Send + 'static` atau disalin.

### Gerbang F0 (wajib lulus sebelum UI ditulis)

Spike minimal yang membuktikan:
1. `cxx-qt` 0.10 + Qt 6.12.1 + CMake 4.5.1 saling build di mesin ini.
2. Aplikasi menampilkan QML window dan memanggil `engine.status()`.
3. Sebuah signal dari worker thread (bukan UI thread) sampai ke QML dan
   mengubah teks — membuktikan `qt_thread().queue()` aman.
4. Meter nyata dari engine tampil di QML (bukan angka palsu).
5. Binary hasil build berjalan di sesi Wayland **dan** X11.

Jika F0 gagal karena Qt 6.12 terlalu baru: opsi berurutan — (a) pin `cxx-qt`
versi lain, (b) pakai Qt 6.8 LTS dari container/toolchain untuk build,
(c) fallback bridge manual. Keputusan diambil setelah ada bukti, bukan dugaan.

---

## 4. Arsitektur target

### 4.1 Struktur direktori

```
apps/
  desktop/                # Tauri + Svelte — dibekukan, tetap build sampai parity
  desktop-qt/             # aplikasi baru
    CMakeLists.txt        # driver build (qt_add_qml_module, deployment)
    Cargo.toml            # bin crate: cxx-qt, cxx-qt-lib, sonora-engine/core
    build.rs              # cxx-qt-build
    src/
      main.rs             # QGuiApplication, register QML types, load Main.qml
      bridge/engine.rs    # EngineController
      bridge/chain.rs     # ChainController + EffectListModel
      bridge/pads.rs      # PadController + PadListModel
      bridge/streams.rs   # StreamController + StreamListModel
      bridge/presets.rs   # PresetController (F5)
      bridge/spectrum.rs  # SpectrumController (F6)
      bridge/i18n.rs      # Translator (jika opsi runtime dipilih)
    qml/
      Main.qml
      shell/{Sidebar.qml, PageHeader.qml, StatusPill.qml}
      pages/{EffectsPage.qml, SoundboardPage.qml, DevicesPage.qml,
             StreamsPage.qml, RoutingPage.qml, SettingsPage.qml}
      effects/{ModeTabs.qml, ChainList.qml, EffectRow.qml, EffectPicker.qml,
               PluginEditor.qml, editors/*.qml, SpectrumAnalyzer.qml}
      components/{Panel.qml, Knob.qml, LevelMeter.qml, EqCurve.qml,
                  Slider.qml, Toggle.qml, Select.qml, MeterBar.qml}
      theme/{Theme.qml (singleton), Type.qml (singleton)}
```

### 4.2 Model thread

```
UI thread (Qt)                 Worker bridge (std thread)          Audio (PipeWire/RT)
────────────────               ───────────────────────────         ────────────────────
QML property bindings  ◀──signal──  meter poller 30–60 Hz   ◀──atomic── peak/level
QML invokable call     ──queue──▶   parameter coalescer     ──command──▶ filter graph rebuild
                                    preset/config writer               (debounced)
```

Aturan yang tidak boleh dilanggar:

- **Tidak ada** panggilan engine dari getter QML atau binding (bisa memblokir UI
  dan audio mutex). Semua data untuk UI adalah salinan ter-cache di bridge.
- Perubahan parameter dari slider di-*coalesce* (nilai terakhir menang,
  ~16–33 ms). Saat ini setiap perubahan memicu rebuild graph; tanpa coalescing,
  drag slider berisiko putus audio.
- `Engine::start()`, load LV2, dan tulis config **selalu** di worker thread.
- Rebuild graph saat drag boleh ditunda sampai `released`, tetapi nilai DSP
  harus diterapkan tanpa menunggu — diuji dengan `pad_probe`.

### 4.3 Pembagian kontroler QML (pemetaan 27 command + tambahan)

| Kontroler | Command lama yang diserap | Properti/ signal baru |
| --- | --- | --- |
| `EngineController` | `snapshot`, `meters`, `set_master`, `set_mic_source`, `set_monitor`, `apply_preset`, `eq_curve` | `status`, `sampleRate`, `bufferSize`, `latency`, `metersChanged`, `chainLoaded` |
| `ChainController` | `set_band`, `set_preamp`, `set_output_gain`, `set_limiter`, `set_preset_name`, `add_effect`, `remove_effect`, `set_effect_enabled`, `set_effect_gain`, `set_effect_param`, `set_effect_ir` | per mode: `bands`, `extras` (model), `bypassed`, **baru**: `moveEffect`, `resetEffect`, `duplicateEffect` |
| `PadController` | `import_sounds`, `play_pad`, `stop_all`, `remove_pad`, `set_pad_volume`, `set_pad_hotkey` | `pads` (model), `master`, `playing` |
| `StreamController` | `streams`, `set_stream_volume`, `set_stream_mute` | `streams` (model), `muteChanged` |
| `DeviceController` | `set_mic_source`, `set_monitor`, `apply_preset` (devices/monitor) | `outputs`, `inputs`, `micMeters` |
| `PresetController` (baru) | — | `presets`, `save/load/rename/delete/import/export` |
| `SpectrumController` (baru) | — | `bins`, `peakHold`, `freeze`, `source` |

`Snapshot` tidak lagi dikirim utuh setiap perubahan. Sebagai gantinya:
list model dengan role (`name`, `kind`, `enabled`, `params`) + property skalar.
Ini menghilangkan pola "render ulang seluruh halaman saat satu parameter
berubah" yang dilarang spesifikasi §14.

### 4.4 Build & packaging

- CMake sebagai driver aplikasi Qt (agar `qt_add_qml_module`, `qmllint`,
  `qmlcachegen`, dan `linuxdeploy` bekerja wajar); Cargo tetap membangun
  `sonora-core`/`sonora-engine` lewat `corrosion`.
- QML dikompilasi ke resource (`qt_add_qml_module`), bukan file lepas, supaya
  distribusi tidak bergantung pada path.
- AppImage: `linuxdeploy` + `linuxdeploy-plugin-qt`, glibc target mengikuti
  baseline distro tertua yang didukung (didokumentasikan, bukan diasumsikan).
- Flatpak: runtime `org.kde.Platform` (Qt 6), permission minimal:
  `--socket=pipewire`, `--filesystem=xdg-config/sonora:create`,
  `--filesystem=xdg-data/sonora:create`, portal untuk file dialog.
- Lisensi: Sonora GPL-3.0-or-later; Qt **LGPLv3 dengan dynamic linking**
  (AppImage/Flatpak memenuhi syarat relink). Jangan static-link Qt.

---

## 5. Peta UI: Svelte → QML

| Svelte sekarang | QML target | Catatan |
| --- | --- | --- |
| `App.svelte` | `Main.qml` + `shell/Sidebar.qml` | rail + halaman; state halaman di `StackLayout`/`Loader`, bukan destruktif |
| `EffectsView.svelte` | `pages/EffectsPage.qml` + `effects/*` | dipecah; header, tab mode, chain, editor, monitor |
| `EqCurve.svelte` | `components/EqCurve.qml` (Canvas) | kurva dari biquad nyata; tetap dihitung engine (`curve()`), bukan digambar dekoratif |
| `Knob.svelte` | `components/Knob.qml` | drag + keyboard + wheel; aksesibilitas |
| `LevelMeter.svelte` | `components/LevelMeter.qml` | data dari signal meter, animasi decay di QML |
| `SoundboardView` | `pages/SoundboardPage.qml` | grid pad, drag-drop file lewat `DropArea` |
| `DevicesView` | `pages/DevicesPage.qml` | kombinasi device + monitor |
| `StreamsView` | `pages/StreamsPage.qml` | model stream, bukan polling penuh |
| `RoutingView` | `pages/RoutingPage.qml` | node graph sederhana (Canvas), data PipeWire nyata |
| `SettingsView` | `pages/SettingsPage.qml` | bahasa, aksen, reduce-motion, start tab, info engine |
| `app.css` tokens | `theme/Theme.qml` | palet baru §6 |
| `mock.ts` | — | tidak dibawa; pratinjau UI memakai engine nyata |
| `hotkeys.svelte.ts` | `bridge/hotkeys.rs` | X11: XGrabKey; Wayland: `org.freedesktop.portal.GlobalShortcuts` bila tersedia, jika tidak ditandai *unavailable* |

---

## 6. Design system QML (Minimalist Professional)

Token dari spesifikasi, menggantikan palet lama:

| Token | Nilai |
| --- | --- |
| `bg` | `#111318` |
| `surface` | `#181B22` |
| `panel` | `#1D2129` |
| `accent` | `#A6F542` |
| `text` | `#F2F4F5` |
| `textMuted` | `#9299A5` |
| `border` | `#2B303A` |

- Satu `Theme.qml` singleton (warna, radius 10–12 px, spacing 4/8/12/16/24,
  durasi animasi 120–180 ms, easing standar).
- **Qt Quick Controls dengan style kustom**, bukan Kirigami — agar inti tidak
  bergantung pada Plasma (syarat §12) dan agar identitas visual milik Sonora.
  Kirigami hanya boleh dipakai sebagai komponen opsional, bukan fondasi.
- Tipografi: sans-serif sistem (Inter bila terpasang), dua tingkat: 13 px label,
  20–24 px judul; tidak ada font dekoratif.
- Fokus keyboard terlihat jelas (ring aksen 2 px), target klik ≥ 32 px.

---

## 7. Internasionalisasi

Dua opsi, diputuskan di F1 setelah uji cepat:

**A. Qt native (disarankan).** Skrip sekali jalan mengekstrak kamus
`i18n.svelte.ts` (1.180 baris, 4 bahasa) menjadi `sonora_en.ts`,
`sonora_id.ts`, `sonora_ja.ts`, `sonora_es.ts`; UI memakai `qsTr()`. Qt
memancarkan `LanguageChange` sehingga binding teks otomatis diperbarui saat
`QTranslator` diganti. Tidak ada penerjemahan ulang manual.

**B. Runtime dictionary.** `Translator` QObject memuat JSON yang sama dan
mengekspos `QVariantMap` per halaman. Lebih cepat dibuat, tetapi setiap binding
harus bergantung pada properti `language` agar reaktif — mudah salah.

Risiko A: pemetaan kunci bertingkat → konteks `.ts` harus konsisten. Diuji
dengan membandingkan jumlah string (harus 4 × N) dan pemeriksaan `lrelease`.

---

## 8. Tahapan migrasi

Setiap tahap diakhiri build + test + laporan; tahap berikutnya tidak dimulai
bila ada masalah kritis (sesuai §15).

### F0 — Spike bridge (gerbang arsitektur)
- Build `apps/desktop-qt` minimal: window QML, `EngineController` dengan
  `status()` dan signal meter dari worker thread.
- Uji Wayland + X11, ukur startup dan dampak ke audio.
- **Output:** keputusan final cxx-qt vs fallback + catatan build.

**Hasil F0 (12 Desember 2026): LULUS.** `apps/desktop-qt` terbangun dengan
cxx-qt 0.10 + Qt 6.12.1 + CMake 4.5.1; status nyata (chain loaded, 48 kHz,
sink/source) dan meter nyata (puncak soundboard 0,10–0,44; tampil 33–57 %)
terverifikasi di Wayland dan X11. `clippy`, `qmllint`, `cargo test` (10/10)
bersih; aplikasi Tauri tetap dapat di-build. Rincian: `apps/desktop-qt/README.md`.
Temuan teknis yang memengaruhi F1:

- Nama properti QML harus camelCase lewat `cxx_name`; CXX-Qt tidak mengonversi
  otomatis dan sempat "menambal" QML secara diam-diam.
- Rust `staticlib` tidak membawa flag link native; CMake harus menambahkan
  PipeWire lewat pkg-config.
- QML di-embed saat build (`target/cxxqt`); edit QML saja kadang tidak memicu
  build ulang lintas profil — `touch build.rs` bila perlu.

### F1 — Design system + shell
- `Theme`, `Type`, komponen dasar (Panel, Slider, Toggle, Knob, LevelMeter,
  Select, Tooltip, EmptyState/ErrorState).
- Sidebar + 6 halaman kosong dengan status jelas (bukan tombol mati).
- i18n 4 bahasa aktif; preferensi (aksen, reduce-motion, bahasa) persisten
  lewat `QSettings` atau file config yang sama.

### F2 — Fondasi model & engine (wajib sebelum tab mode)
- `Mode { Input, Output, Players, Recorders }` + `Workspace` berisi chain per
  mode; migrasi `config.json` lama → skema berversi (`version: 1`).
- `filterchain.rs` menerima nama node per mode; engine mampu memuat instance
  filter-chain per mode yang didukung.
- Preset berversi di `$XDG_DATA_HOME/sonora/presets/<mode>/`.
- Pembagian nyata: Input = chain mic; Output = chain sistem + monitor;
  Players = satu shared bus; Recorders = memakai hasil Output tanpa chain
  sendiri (ditampilkan dengan penjelasan, bukan kontrol palsu).
- Test: migrasi config, roundtrip preset, isolasi state antar mode.

### F3 — Halaman Effects (paritas fungsional)
- Header (status engine, sample rate, buffer/latency nyata atau "n/a"),
  tab mode, chain list, add/remove/enable, picker dengan alasan nyata.
- Reorder drag-and-drop → `moveEffect` → rebuild graph, dengan uji audio
  tidak putus (probe).
- Bypass chain, reset, duplicate.

### F4 — Plugin editor
- Editor per jenis (EQ grafik + band, Compressor, Limiter, Gate,
  Reverb/Convolver, Gain, DC Blocker) memakai parameter DSP yang benar-benar
  ada. Plugin tanpa DSP tidak diberi editor.
- Validasi nilai di engine (`set_param` sudah meng-clamp) + umpan balik UI.

### F5 — Preset manager + monitoring
- Save/load/rename/delete/import/export, terpisah per mode, format berversi.
- Level meter, clip latch, status engine, latency/buffer.

### F6 — Spectrum analyzer nyata
- Tap audio pada input dan output chain → ring buffer lock-free.
- FFT (`rustfft`) di worker, 20 Hz–20 kHz log, 30 fps, smoothing, peak hold,
  freeze, skala dB.
- Render dengan `QQuickItem` + `QSGGeometryNode` (bukan Canvas per frame),
  downsampling ke ±256 bin.
- Tanpa tap/FFT aktif, panel menampilkan *unavailable* — tidak ada animasi
  pengganti.

### F7 — Paritas layar lain
- Soundboard (pad, hotkey, drop file, master), Devices/Monitor, Streams,
  Routing, Settings — dipindahkan setelah Effects stabil.

### F8 — Kompatibilitas & packaging
- Uji Wayland + X11, KDE/GNOME/XFCE, PipeWire versi berbeda.
- AppImage (glibc baseline + dependensi terdokumentasi) dan Flatpak
  (`--socket=pipewire`, permission minimal) diuji di sandbox.

### F9 — Pensiunkan Tauri
- Hapus `apps/desktop` setelah checklist parity lulus dan persetujuan pemilik.
- README, CI, dan dokumentasi diperbarui.

Bobot relatif: F0–F2 ≈ 25 %, F3–F5 ≈ 35 %, F6 ≈ 15 %, F7 ≈ 15 %, F8–F9 ≈ 10 %.
Tidak ada estimasi tanggal yang dikarang; progres dilaporkan per tahap.

---

## 9. Risiko dan mitigasi

| # | Risiko | Dampak | Mitigasi |
| --- | --- | --- | --- |
| 1 | `cxx-qt` 0.10 tidak cocok dengan Qt 6.12.1 | Blokir total | Spike F0 sebelum UI; fallback bridge manual; jangan menulis UI dulu |
| 2 | Dua UI dirawat bersamaan (Svelte + QML) | Perubahan ganda, bug divergen | Bekukan fitur Svelte; hanya perbaikan kritis; engine satu sumber |
| 3 | Panggilan engine memblokir UI/audio | UI beku, audio drop | Worker thread + cache + coalescing; larangan getter memanggil engine; uji probe |
| 4 | Rebuild graph saat drag slider | Audio putus/klik | Terapkan nilai real-time, rebuild ditunda/debounce; ukur dengan `pad_probe` |
| 5 | Model satu-chain dipaksakan ke 4 tab | UI palsu | F2 mendahului F3; mode tanpa dukungan backend ditandai |
| 6 | Migrasi config merusak preset pengguna | Kehilangan data | Skema berversi + backup `.bak` + test roundtrip dengan config nyata |
| 7 | Konversi i18n ke `.ts` kehilangan string | Teks kosong | Skrip + verifikasi jumlah kunci; fallback opsi runtime dictionary |
| 8 | Rendering spectrum membebani CPU/GPU | Audio crackle | QSG geometry, 30 fps, 256 bin, larangan alokasi per frame |
| 9 | Packaging Qt (AppImage/Flatpak) | Tidak bisa distribusi | Diuji sejak F1 (bukan hanya F8); linuxdeploy-plugin-qt; runtime KDE |
| 10 | Wayland membatasi global hotkey | Fitur pad berkurang | Portal `GlobalShortcuts`; jika tidak ada, tandai *unavailable* per sesi |
| 11 | Qt LGPL compliance | Masalah lisensi | Dynamic linking, tanpa static Qt, dokumentasi lisensi |
| 12 | Kehilangan iterasi cepat browser (HMR) | Desain lebih lambat | `qml` runtime + reload, screenshot terotomasi, komponen kecil |
| 13 | `EffectsView` 1.220 baris terlanjur diporting apa adanya | Utang teknis | Pecah sejak F3 (header/tab/chain/editor/monitor) |
| 14 | Regresi fitur saat port layar | Fitur hilang tanpa sadar | Checklist parity per layar + uji manual tercatat |

---

## 10. Definisi "migrasi selesai" (checklist parity)

Baru boleh menghapus Tauri jika semua terpenuhi:

- [ ] Efek: tambah/hapus/urutkan/enable/bypass/reset/duplikat bekerja, urutan DSP = urutan tampilan.
- [ ] Input dan Output chain independen; state tidak saling mereset.
- [ ] Tab Players/Recorders menampilkan perilaku nyata (shared bus / turunan Output), tanpa kontrol palsu.
- [ ] EQ 10 band: grafik dari biquad nyata, perubahan langsung terdengar.
- [ ] 7 modul aktif + entri redup beralasan; tidak ada tombol mati.
- [ ] Preset: simpan/muat/rename/hapus/import/export, berversi, terpisah per mode.
- [ ] Spectrum analyzer dari FFT audio nyata; freeze dan peak hold bekerja.
- [ ] Soundboard: import, play, hotkey, volume, master; audio tidak pecah.
- [ ] Devices/Monitor, Streams, Routing, Settings berfungsi seperti versi Svelte.
- [ ] Level meter, clip indicator, status engine, sample rate, buffer/latency nyata.
- [ ] 4 bahasa berfungsi dan persisten.
- [ ] Build bersih (`cargo clippy`, `cargo test`, `qmllint`), tanpa warning kritis.
- [ ] Berjalan di Wayland dan X11; AppImage terbangun dan diuji; Flatpak diuji.
- [ ] Tidak ada data pengguna hilang saat upgrade dari versi Tauri.

---

## 11. Yang tetap berstatus Planned / Unavailable

Agar tidak ada klaim berlebih, fitur berikut **tidak** dikerjakan di F0–F5 dan
akan ditandai jelas di UI:

- Preset plugin per-plugin (bukan per-chain).
- Autotune, Harmonizer, Pitch Shift, Voice Suppressor, Deep Noise Remover,
  Echo Canceller, Crosstalk Canceller, Maximizer, Multiband Compressor/Gate,
  Level Meter sebagai plugin terpisah — katalog tetap redup dengan alasan.
- Chain terpisah untuk Recorders (tidak didukung model PipeWire saat ini).
- Autostart/tray, tema terang, sinkronisasi preset cloud.

---

## 12. Keputusan yang masih terbuka

1. **Bridge:** setujui `cxx-qt` sebagai jalur utama dengan fallback manual bila
   F0 gagal? (rekomendasi: ya)
2. **Build driver:** CMake untuk aplikasi Qt (rekomendasi) vs Cargo murni.
3. **i18n:** opsi A (`.ts`, rekomendasi) vs B (dictionary runtime).
4. **Nasib aplikasi Tauri:** dibekukan sampai parity (rekomendasi) vs dihapus
   lebih awal.
5. **Branch kerja:** `feat/qt-ui` (rekomendasi) vs langsung di `main`.

Setelah kelima poin ini disetujui, pekerjaan dimulai dari **F0 (spike)** —
belum menyentuh UI atau engine inti.
