#!/usr/bin/env python3
"""Generate the Qt Linguist catalogues for the Qt front-end.

The source of truth until the Tauri application is removed is the Svelte
dictionary in `apps/desktop/src/lib/i18n.svelte.ts`. Every message is emitted
with the fixed context `Sonora`, because QML calls `qsTranslate("Sonora", …)`.

The catalogue is deduplicated by English source string: `qsTranslate` is keyed
by source text, not by the old dictionary key. If two keys share an English
string but disagree on a translation, the alphabetically first key wins and a
warning is printed.

Run from anywhere:

    python3 apps/desktop-qt/scripts/gen-i18n.py

The `.ts` files are committed; `lrelease` turns them into `.qm` during the CMake
build. Re-run this script only when the Svelte dictionary or SUPPLEMENTAL
changes.
"""

from __future__ import annotations

import json
import re
import sys
from collections import defaultdict
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
APP = HERE.parent
REPO = APP.parent.parent
SVELTE = REPO / "apps" / "desktop" / "src" / "lib" / "i18n.svelte.ts"
OUT = APP / "i18n"

LANGS = ("en", "id", "ja", "es")

# Strings that do not exist in the Svelte dictionary yet. They are specific to
# the stage-F1 shell.
SUPPLEMENTAL = {
    "page.pending": {
        "en": "In progress",
        "id": "Sedang dikerjakan",
        "ja": "作業中",
        "es": "En curso",
    },
    "page.effects.pending": {
        "en": "The equalizer, filter chain and plugin editors arrive in stage F3. "
        "The audio engine is already running behind this page.",
        "id": "Equalizer, rantai filter, dan editor plugin akan hadir pada tahap F3. "
        "Mesin audio sudah berjalan di balik halaman ini.",
        "ja": "イコライザー、フィルターチェーン、プラグインエディターはステージ F3 で追加されます。"
        "オーディオエンジンはこのページの背後で既に動作しています。",
        "es": "El ecualizador, la cadena de filtros y los editores de plugins llegan en la etapa F3. "
        "El motor de audio ya está funcionando detrás de esta página.",
    },
    "page.soundboard.pending": {
        "en": "The pad grid, drag-and-drop import and shortcuts arrive in stage F7.",
        "id": "Grid pad, impor seret-lepas, dan pintasan akan hadir pada tahap F7.",
        "ja": "パッドグリッド、ドラッグ＆ドロップ読み込み、ショートカットはステージ F7 で追加されます。",
        "es": "La cuadrícula de pads, la importación por arrastre y los atajos llegan en la etapa F7.",
    },
    "page.devices.pending": {
        "en": "Device selection, monitoring and test tones arrive in stage F7, "
        "after the mode-aware engine model.",
        "id": "Pemilihan perangkat, pemantauan, dan nada uji hadir pada tahap F7, "
        "setelah model mesin sadar-mode.",
        "ja": "デバイス選択、モニタリング、テストトーンは、モード対応エンジンモデルの後に"
        "ステージ F7 で追加されます。",
        "es": "La selección de dispositivos, la monitorización y los tonos de prueba llegan en la etapa F7, "
        "tras el modelo de motor por modos.",
    },
    "page.streams.pending": {
        "en": "Per-app players and recorders arrive in stage F7, once the shared bus model is in place.",
        "id": "Pemutar dan perekam per aplikasi hadir pada tahap F7, setelah model bus bersama siap.",
        "ja": "アプリごとのプレイヤーとレコーダーは、共有バスモデルの後にステージ F7 で追加されます。",
        "es": "Los reproductores y grabadores por aplicación llegan en la etapa F7, "
        "cuando el modelo de bus compartido esté listo.",
    },
    "page.routing.pending": {
        "en": "Live node diagnostics and routing helpers arrive in stage F7, "
        "wired to the real PipeWire graph.",
        "id": "Diagnostik node dan bantuan routing hadir pada tahap F7, "
        "terhubung ke graf PipeWire sungguhan.",
        "ja": "ライブノード診断とルーティング補助は、実際の PipeWire グラフに接続され、"
        "ステージ F7 で追加されます。",
        "es": "Los diagnósticos de nodos en vivo y las ayudas de enrutamiento llegan en la etapa F7, "
        "conectados al grafo real de PipeWire.",
    },
    "settings.about_qt": {
        "en": "Sonora is a PipeWire effects chain and soundboard written in Rust, "
        "with a Qt 6 interface.",
        "id": "Sonora adalah rantai efek dan soundboard PipeWire yang ditulis dalam Rust, "
        "dengan antarmuka Qt 6.",
        "ja": "Sonora は Rust で書かれた PipeWire のエフェクトチェーンとサウンドボードで、"
        "Qt 6 インターフェースを備えています。",
        "es": "Sonora es una cadena de efectos y un soundboard de PipeWire escrito en Rust, "
        "con una interfaz Qt 6.",
    },
    "settings.platform": {
        "en": "Platform",
        "id": "Platform",
        "ja": "プラットフォーム",
        "es": "Plataforma",
    },
    "settings.qt_version": {
        "en": "Qt version",
        "id": "Versi Qt",
        "ja": "Qt バージョン",
        "es": "Versión de Qt",
    },
    "ui.home": {
        "en": 'Home',
        "id": 'Beranda',
        "ja": 'ホーム',
        "es": 'Inicio',
    },
    "ui.settings": {
        "en": 'Settings',
        "id": 'Pengaturan',
        "ja": '設定',
        "es": 'Ajustes',
    },
    "ui.help": {
        "en": 'Help',
        "id": 'Bantuan',
        "ja": 'ヘルプ',
        "es": 'Ayuda',
    },
    "ui.running": {
        "en": 'Running',
        "id": 'Berjalan',
        "ja": '実行中',
        "es": 'En ejecución',
    },
    "ui.stopped": {
        "en": 'Stopped',
        "id": 'Berhenti',
        "ja": '停止',
        "es": 'Detenido',
    },
    "ui.connecting": {
        "en": 'Connecting',
        "id": 'Menghubungkan',
        "ja": '接続中',
        "es": 'Conectando',
    },
    "ui.restarting": {
        "en": 'Restarting',
        "id": 'Memulai ulang',
        "ja": '再起動中',
        "es": 'Reiniciando',
    },
    "ui.on": {
        "en": 'On',
        "id": 'Aktif',
        "ja": 'オン',
        "es": 'Activado',
    },
    "ui.latency": {
        "en": 'Latency',
        "id": 'Latensi',
        "ja": 'レイテンシ',
        "es": 'Latencia',
    },
    "ui.kernel": {
        "en": 'Kernel',
        "id": 'Kernel',
        "ja": 'カーネル',
        "es": 'Núcleo',
    },
    "ui.license": {
        "en": 'License',
        "id": 'Lisensi',
        "ja": 'ライセンス',
        "es": 'Licencia',
    },
    "ui.preset": {
        "en": 'Preset',
        "id": 'Preset',
        "ja": 'プリセット',
        "es": 'Preset',
    },
    "ui.bands": {
        "en": 'bands',
        "id": 'band',
        "ja": 'バンド',
        "es": 'bandas',
    },
    "ui.modules": {
        "en": 'Modules',
        "id": 'Modul',
        "ja": 'モジュール',
        "es": 'Módulos',
    },
    "ui.system_info": {
        "en": 'System info',
        "id": 'Info sistem',
        "ja": 'システム情報',
        "es": 'Información del sistema',
    },
    "ui.desktop_env": {
        "en": 'Desktop environment',
        "id": 'Lingkungan desktop',
        "ja": 'デスクトップ環境',
        "es": 'Entorno de escritorio',
    },
    "ui.os": {
        "en": 'Operating system',
        "id": 'Sistem operasi',
        "ja": 'オペレーティングシステム',
        "es": 'Sistema operativo',
    },
    "ui.current_preset": {
        "en": 'Current preset',
        "id": 'Preset saat ini',
        "ja": '現在のプリセット',
        "es": 'Preset actual',
    },
    "ui.extra_modules": {
        "en": 'Extra modules',
        "id": 'Modul tambahan',
        "ja": '追加モジュール',
        "es": 'Módulos adicionales',
    },
    "ui.audio_engine": {
        "en": 'Audio Engine',
        "id": 'Mesin audio',
        "ja": 'オーディオエンジン',
        "es": 'Motor de audio',
    },
    "ui.audio_devices": {
        "en": 'Audio Devices',
        "id": 'Perangkat audio',
        "ja": 'オーディオデバイス',
        "es": 'Dispositivos de audio',
    },
    "ui.active_effects": {
        "en": 'Active effects',
        "id": 'Efek aktif',
        "ja": 'アクティブなエフェクト',
        "es": 'Efectos activos',
    },
    "ui.audio_visualization": {
        "en": 'Audio visualization',
        "id": 'Visualisasi audio',
        "ja": 'オーディオの可視化',
        "es": 'Visualización de audio',
    },
    "ui.quick_actions": {
        "en": 'Quick actions',
        "id": 'Aksi cepat',
        "ja": 'クイックアクション',
        "es": 'Acciones rápidas',
    },
    "ui.ready_to_play": {
        "en": 'Ready to play',
        "id": 'Siap dimainkan',
        "ja": '再生準備完了',
        "es": 'Listo para reproducir',
    },
    "ui.no_pads": {
        "en": 'No pads yet',
        "id": 'Belum ada pad',
        "ja": 'パッドはまだありません',
        "es": 'Aún no hay pads',
    },
    "ui.audio_setup": {
        "en": 'Audio setup',
        "id": 'Pengaturan audio',
        "ja": 'オーディオ設定',
        "es": 'Configuración de audio',
    },
    "ui.getting_started": {
        "en": 'Getting started',
        "id": 'Memulai',
        "ja": 'はじめに',
        "es": 'Primeros pasos',
    },
    "ui.troubleshooting": {
        "en": 'Troubleshooting',
        "id": 'Pemecahan masalah',
        "ja": 'トラブルシューティング',
        "es": 'Solución de problemas',
    },
    "ui.help_guides": {
        "en": 'Help and guides',
        "id": 'Bantuan dan panduan',
        "ja": 'ヘルプとガイド',
        "es": 'Ayuda y guías',
    },
    "ui.guides_current": {
        "en": 'Guides for the current build',
        "id": 'Panduan untuk versi ini',
        "ja": '現在のビルドのガイド',
        "es": 'Guías para esta versión',
    },
    "ui.tagline": {
        "en": 'Feel the Sound. Control It.',
        "id": 'Rasakan Suaranya. Kendalikan.',
        "ja": '音を感じ、操る。',
        "es": 'Siente el sonido. Contrólalo.',
    },
    "ui.app_about": {
        "en": 'Sonora is a PipeWire effects chain and soundboard written in Rust, with a Qt 6 interface.',
        "id": 'Sonora adalah rantai efek dan soundboard PipeWire yang ditulis dalam Rust, dengan antarmuka Qt 6.',
        "ja": 'Sonora は Rust で書かれた PipeWire のエフェクトチェーンとサウンドボードで、Qt 6 インターフェースを備えています。',
        "es": 'Sonora es una cadena de efectos y un soundboard de PipeWire escrito en Rust, con una interfaz Qt 6.',
    },
    "ui.hint_home": {
        "en": 'Audio workspace overview',
        "id": 'Ringkasan ruang kerja audio',
        "ja": 'オーディオワークスペースの概要',
        "es": 'Resumen del espacio de trabajo de audio',
    },
    "ui.hint_effects": {
        "en": 'Process and enhance your audio with powerful effects',
        "id": 'Proses dan tingkatkan audio Anda dengan efek yang kuat',
        "ja": '強力なエフェクトで音声を加工・強化',
        "es": 'Procesa y mejora tu audio con efectos potentes',
    },
    "ui.hint_soundboard": {
        "en": 'Play your favorite sounds anytime',
        "id": 'Mainkan suara favorit Anda kapan saja',
        "ja": 'お気に入りの音をいつでも再生',
        "es": 'Reproduce tus sonidos favoritos en cualquier momento',
    },
    "ui.hint_devices": {
        "en": 'Manage your audio devices and routing',
        "id": 'Kelola perangkat audio dan routing Anda',
        "ja": 'オーディオデバイスとルーティングを管理',
        "es": 'Gestiona tus dispositivos de audio y el enrutamiento',
    },
    "ui.hint_settings": {
        "en": 'Configure SONORA to your liking',
        "id": 'Sesuaikan SONORA sesuai keinginan Anda',
        "ja": 'SONORA を好みに合わせて設定',
        "es": 'Configura SONORA a tu gusto',
    },
    "ui.hint_about": {
        "en": 'Version, license and runtime information',
        "id": 'Versi, lisensi, dan informasi runtime',
        "ja": 'バージョン、ライセンス、実行時情報',
        "es": 'Versión, licencia e información de ejecución',
    },
    "ui.repo_pending": {
        "en": 'Public repository links will appear here once the project has a remote.',
        "id": 'Tautan repositori publik akan muncul di sini setelah proyek memiliki remote.',
        "ja": '公開リポジトリへのリンクは、プロジェクトにリモートが設定されるとここに表示されます。',
        "es": 'Los enlaces al repositorio público aparecerán aquí cuando el proyecto tenga un remoto.',
    },
    "ui.help_intro": {
        "en": 'Short, practical notes for the current Qt build. The migration plan tracks what is still on the way.',
        "id": 'Catatan singkat dan praktis untuk versi Qt saat ini. Rencana migrasi melacak apa yang masih dalam proses.',
        "ja": '現在の Qt ビルド向けの短く実用的なメモ。移行計画で進行中の項目を確認できます。',
        "es": 'Notas breves y prácticas para esta versión de Qt. El plan de migración muestra lo que aún está en camino.',
    },
    "ui.help_start": {
        "en": 'Sonora runs beside PipeWire. Start the application, wait for the engine pill to read Running, then open Effects or Soundboard. Your existing applications keep using their normal devices.',
        "id": 'Sonora berjalan berdampingan dengan PipeWire. Jalankan aplikasi, tunggu pil mesin bertuliskan Berjalan, lalu buka Efek atau Papan Suara. Aplikasi Anda yang ada tetap memakai perangkat normalnya.',
        "ja": 'Sonora は PipeWire と並行して動作します。アプリを起動し、エンジンのピルが「実行中」になるのを待ってから、エフェクトまたはサウンドボードを開きます。既存のアプリは通常のデバイスを使い続けます。',
        "es": 'Sonora se ejecuta junto a PipeWire. Inicia la aplicación, espera a que la píldora del motor diga En ejecución y luego abre Efectos o Soundboard. Tus aplicaciones existentes siguen usando sus dispositivos normales.',
    },
    "ui.help_audio": {
        "en": 'The engine captures your microphone and publishes sonora.effects.input and sonora.effects.output. Pick Sonora as the microphone in your chat application to hear the processed voice.',
        "id": 'Mesin menangkap mikrofon Anda dan memublikasikan sonora.effects.input dan sonora.effects.output. Pilih Sonora sebagai mikrofon di aplikasi chat Anda untuk mendengar suara yang telah diproses.',
        "ja": 'エンジンはマイクをキャプチャし、sonora.effects.input と sonora.effects.output を公開します。チャットアプリで Sonora をマイクとして選択すると、処理後の声が聞こえます。',
        "es": 'El motor captura tu micrófono y publica sonora.effects.input y sonora.effects.output. Elige Sonora como micrófono en tu aplicación de chat para escuchar la voz procesada.',
    },
    "ui.help_effects": {
        "en": 'The Output chain shapes what other applications receive; the Input chain shapes your own microphone. Bypass All compares the processed signal with the dry one. The full editor arrives in stage F3.',
        "id": 'Rantai Output membentuk apa yang diterima aplikasi lain; rantai Input membentuk mikrofon Anda sendiri. Bypass All membandingkan sinyal yang diproses dengan sinyal kering. Editor lengkap hadir pada tahap F3.',
        "ja": '出力チェーンは他のアプリが受け取る音を、入力チェーンは自分のマイクを整えます。Bypass All は処理後の信号と原音を比較します。完全なエディターはステージ F3 で追加されます。',
        "es": 'La cadena de salida da forma a lo que reciben otras aplicaciones; la cadena de entrada da forma a tu micrófono. Bypass All compara la señal procesada con la seca. El editor completo llega en la etapa F3.',
    },
    "ui.help_soundboard": {
        "en": 'Pads play short clips into the same processed bus, so listeners hear them with the same effects as your voice. Import WAV, MP3, OGG or FLAC files. The pad grid and editor arrive in stage F7.',
        "id": 'Pad memutar klip pendek ke bus yang sama, sehingga pendengar mendengarnya dengan efek yang sama seperti suara Anda. Impor berkas WAV, MP3, OGG, atau FLAC. Grid pad dan editor hadir pada tahap F7.',
        "ja": 'パッドは短いクリップを同じバスに再生するため、聞き手にはあなたの声と同じエフェクトで届きます。WAV、MP3、OGG、FLAC をインポートできます。パッドグリッドとエディターはステージ F7 で追加されます。',
        "es": 'Los pads reproducen clips cortos en el mismo bus, así que los oyentes los escuchan con los mismos efectos que tu voz. Importa archivos WAV, MP3, OGG o FLAC. La cuadrícula de pads y el editor llegan en la etapa F7.',
    },
    "ui.help_trouble": {
        "en": 'If the pill reads Stopped, check that PipeWire is running and that the Sonora nodes exist in pw-cli ls Node. The last engine error is shown in Preferences → Advanced.',
        "id": 'Jika pil bertuliskan Berhenti, pastikan PipeWire berjalan dan node Sonora ada di pw-cli ls Node. Kesalahan mesin terakhir ditampilkan di Preferensi → Lanjutan.',
        "ja": '「停止」と表示される場合は、PipeWire が動作していて Sonora ノードが pw-cli ls Node に存在するか確認してください。最後のエンジンエラーは設定 → 詳細に表示されます。',
        "es": 'Si la píldora dice Detenido, comprueba que PipeWire esté en ejecución y que los nodos de Sonora existan en pw-cli ls Node. El último error del motor se muestra en Preferencias → Avanzado.',
    },
    "ui.buffer_pending": {
        "en": 'Buffer size and latency are not reported by the engine yet.',
        "id": 'Ukuran buffer dan latensi belum dilaporkan oleh mesin.',
        "ja": 'バッファサイズとレイテンシはまだエンジンから報告されていません。',
        "es": 'El motor aún no informa el tamaño del búfer ni la latencia.',
    },
    "ui.presets_pending": {
        "en": 'Named presets and preset files arrive with the preset store in stage F3.',
        "id": 'Preset bernama dan berkas preset hadir bersama penyimpanan preset pada tahap F3.',
        "ja": '名前付きプリセットとプリセットファイルは、ステージ F3 のプリセットストアで追加されます。',
        "es": 'Los presets con nombre y los archivos de preset llegan con el almacén de presets en la etapa F3.',
    },
    "ui.export_pending": {
        "en": 'Preset export arrives with the preset store in stage F3.',
        "id": 'Ekspor preset hadir bersama penyimpanan preset pada tahap F3.',
        "ja": 'プリセットのエクスポートは、ステージ F3 のプリセットストアで追加されます。',
        "es": 'La exportación de presets llega con el almacén de presets en la etapa F3.',
    },
    "ui.import_pending": {
        "en": 'Preset import arrives with the preset store in stage F3.',
        "id": 'Impor preset hadir bersama penyimpanan preset pada tahap F3.',
        "ja": 'プリセットのインポートは、ステージ F3 のプリセットストアで追加されます。',
        "es": 'La importación de presets llega con el almacén de presets en la etapa F3.',
    },
}


# --- New UI strings (stage F1 pages) -------------------------------------
NEW_UI_STRINGS = {
    "A custom background for the window arrives with the decoration stage. The theme cards already change the full palette.": (
        "Latar khusus untuk jendela hadir pada tahap dekorasi. Kartu tema sudah mengubah seluruh palet.",
        "ウィンドウ専用の背景はデコレーションステージで追加されます。テーマカードはすでにパレット全体を変更します。",
        "Un fondo personalizado para la ventana llega con la etapa de decoración. Las tarjetas de tema ya cambian toda la paleta.",
    ),
    "A global bypass is not available in the engine yet.": (
        "Bypass global belum tersedia di mesin.",
        "グローバルバイパスはまだエンジンにありません。",
        "El bypass global aún no está disponible en el motor.",
    ),
    "A global bypass switch is not exposed by the engine yet; disable modules individually on the Effects page.": (
        "Sakelar bypass global belum diekspos oleh mesin; nonaktifkan modul satu per satu di halaman Efek.",
        "グローバルバイパススイッチはまだエンジンから公開されていません。エフェクトページでモジュールを個別に無効にしてください。",
        "El motor aún no expone un interruptor de bypass global; desactiva los módulos individualmente en la página Efectos.",
    ),
    "Accent": ("Aksen", "アクセント", "Acento"),
    "Add pad": ("Tambah pad", "パッドを追加", "Añadir pad"),
    "Add sound pad": ("Tambah pad suara", "サウンドパッドを追加", "Añadir pad de sonido"),
    "Additional module": ("Modul tambahan", "追加モジュール", "Módulo adicional"),
    "Adjust window transparency level": (
        "Atur tingkat transparansi jendela",
        "ウィンドウの透明度を調整",
        "Ajusta el nivel de transparencia de la ventana",
    ),
    "Advanced": ("Lanjutan", "詳細", "Avanzado"),
    "All": ("Semua", "すべて", "Todo"),
    "Animations": ("Animasi", "アニメーション", "Animaciones"),
    "Application streams": ("Aliran aplikasi", "アプリケーションストリーム", "Flujos de aplicaciones"),
    "Audio": ("Audio", "オーディオ", "Audio"),
    "Audio devices and routing": (
        "Perangkat dan routing audio",
        "オーディオデバイスとルーティング",
        "Dispositivos de audio y enrutamiento",
    ),
    "Audio files": ("Berkas audio", "オーディオファイル", "Archivos de audio"),
    "Background blur needs a compositor hook that is not connected yet.": (
        "Blur latar membutuhkan kait kompositor yang belum tersambung.",
        "背景のぼかしには、まだ接続されていないコンポジタフックが必要です。",
        "El desenfoque de fondo necesita un enlace del compositor que aún no está conectado.",
    ),
    "Blur effect": ("Efek blur", "ぼかし効果", "Efecto de desenfoque"),
    "Buffer size": ("Ukuran buffer", "バッファサイズ", "Tamaño del búfer"),
    "Bypass all": ("Bypass semua", "すべてバイパス", "Bypass total"),
    "Captured by the effects chain": (
        "Ditangkap oleh rantai efek",
        "エフェクトチェーンで取り込み",
        "Capturado por la cadena de efectos",
    ),
    "Chain loaded": ("Rantai dimuat", "チェーン読み込み済み", "Cadena cargada"),
    "Clean and minimal": ("Bersih dan minimal", "クリーンでミニマル", "Limpio y minimalista"),
    "Clean and modern": ("Bersih dan modern", "クリーンでモダン", "Limpio y moderno"),
    "Click, then press a combination": (
        "Klik, lalu tekan kombinasi",
        "クリックして組み合わせを押す",
        "Haz clic y pulsa una combinación",
    ),
    "Current language": ("Bahasa saat ini", "現在の言語", "Idioma actual"),
    "Custom": ("Kustom", "カスタム", "Personalizado"),
    "Customize soundboard shortcuts": (
        "Sesuaikan pintasan soundboard",
        "サウンドボードのショートカットをカスタマイズ",
        "Personaliza los atajos del soundboard",
    ),
    "DC blocker": ("Pemblokir DC", "DC ブロッカー", "Bloqueador de CC"),
    "DSP and processing options": (
        "Opsi DSP dan pemrosesan",
        "DSP と処理オプション",
        "Opciones de DSP y procesamiento",
    ),
    "Dark": ("Gelap", "ダーク", "Oscuro"),
    "Delete pad": ("Hapus pad", "パッドを削除", "Eliminar pad"),
    "Device selection and monitoring live on the Devices page.": (
        "Pemilihan perangkat dan monitoring ada di halaman Perangkat.",
        "デバイスの選択とモニタリングはデバイスページにあります。",
        "La selección de dispositivos y la monitorización están en la página Dispositivos.",
    ),
    "Devices, routing and volume": (
        "Perangkat, routing, dan volume",
        "デバイス、ルーティング、音量",
        "Dispositivos, enrutamiento y volumen",
    ),
    "Disable transitions and meter animations": (
        "Nonaktifkan transisi dan animasi meter",
        "トランジションとメーターのアニメーションを無効にする",
        "Desactiva las transiciones y las animaciones de los medidores",
    ),
    "Drag a point or use the controls": (
        "Seret titik atau gunakan kontrol",
        "ポイントをドラッグするかコントロールを使用",
        "Arrastra un punto o usa los controles",
    ),
    "Elegant and stylish": ("Elegan dan bergaya", "エレガントでスタイリッシュ", "Elegante y con estilo"),
    "Enable smooth animations and transitions": (
        "Aktifkan animasi dan transisi halus",
        "滑らかなアニメーションとトランジションを有効にする",
        "Activa animaciones y transiciones suaves",
    ),
    "Engine error": ("Kesalahan mesin", "エンジンエラー", "Error del motor"),
    "Engine running": ("Mesin berjalan", "エンジン稼働中", "Motor en ejecución"),
    "Engine status": ("Status mesin", "エンジンの状態", "Estado del motor"),
    "Engine stopped": ("Mesin berhenti", "エンジン停止", "Motor detenido"),
    "FFT": ("FFT", "FFT", "FFT"),
    "Favorites": ("Favorit", "お気に入り", "Favoritos"),
    "Favourites are not stored by the engine yet; every pad is shown under All.": (
        "Favorit belum disimpan oleh mesin; semua pad ditampilkan di Semua.",
        "お気に入りはまだエンジンに保存されません。すべてのパッドは「すべて」に表示されます。",
        "El motor aún no guarda favoritos; todos los pads aparecen en Todo.",
    ),
    "File": ("Berkas", "ファイル", "Archivo"),
    "Follows the system setting": (
        "Mengikuti pengaturan sistem",
        "システム設定に従う",
        "Sigue la configuración del sistema",
    ),
    "Freeze": ("Bekukan", "フリーズ", "Congelar"),
    "Frequency response": ("Respons frekuensi", "周波数特性", "Respuesta de frecuencia"),
    "Global gains are applied to the live preset. Per-band editing lives on the Effects page.": (
        "Gain global diterapkan ke preset aktif. Pengeditan per band ada di halaman Efek.",
        "グローバルゲインはライブプリセットに適用されます。バンドごとの編集はエフェクトページにあります。",
        "Las ganancias globales se aplican al preset activo. La edición por banda está en la página Efectos.",
    ),
    "High pass": ("High pass", "ハイパス", "Paso alto"),
    "High shelf": ("High shelf", "ハイシェルフ", "Estante alto"),
    "Hotkey": ("Pintasan", "ホットキー", "Atajo"),
    "Hotkeys": ("Pintasan", "ホットキー", "Atajos"),
    "Import a pad on the Soundboard page to assign a hotkey.": (
        "Impor pad di halaman Soundboard untuk menetapkan pintasan.",
        "ホットキーを割り当てるにはサウンドボードページでパッドをインポートしてください。",
        "Importa un pad en la página Soundboard para asignar un atajo.",
    ),
    "Import a sound or pick a pad to edit its gain and hotkey.": (
        "Impor suara atau pilih pad untuk mengubah gain dan pintasannya.",
        "サウンドをインポートするか、パッドを選んでゲインとホットキーを編集してください。",
        "Importa un sonido o elige un pad para editar su ganancia y atajo.",
    ),
    "Input chain is shared": ("Rantai input dipakai bersama", "入力チェーンは共有されます", "La cadena de entrada es compartida"),
    "Last action": ("Aksi terakhir", "最後の操作", "Última acción"),
    "Light": ("Terang", "ライト", "Claro"),
    "Live PipeWire streams reported by the engine. Volume and mute are applied immediately.": (
        "Aliran PipeWire langsung dari mesin. Volume dan mute langsung diterapkan.",
        "エンジンが報告するライブ PipeWire ストリーム。音量とミュートはすぐに適用されます。",
        "Flujos PipeWire en vivo informados por el motor. El volumen y el silencio se aplican al instante.",
    ),
    "Loopback": ("Loopback", "ループバック", "Loopback"),
    "Low pass": ("Low pass", "ローパス", "Paso bajo"),
    "Low shelf": ("Low shelf", "ローシェルフ", "Estante bajo"),
    "Make SONORA yours": ("Jadikan SONORA milikmu", "SONORA を自分好みに", "Haz tuyo SONORA"),
    "Manage the modules and their order": (
        "Kelola modul dan urutannya",
        "モジュールと順序を管理",
        "Gestiona los módulos y su orden",
    ),
    "Master volume": ("Volume master", "マスター音量", "Volumen maestro"),
    "Medium": ("Sedang", "中", "Medio"),
    "Microphone": ("Mikrofon", "マイク", "Micrófono"),
    "Module": ("Modul", "モジュール", "Módulo"),
    "Monitor device": ("Perangkat monitor", "モニターデバイス", "Dispositivo de monitorización"),
    "Monitoring": ("Monitoring", "モニタリング", "Monitorización"),
    "Name": ("Nama", "名前", "Nombre"),
    "No": ("Tidak", "いいえ", "No"),
    "No application streams": ("Tidak ada aliran aplikasi", "アプリケーションストリームはありません", "No hay flujos de aplicaciones"),
    "No engine errors reported.": ("Tidak ada kesalahan mesin.", "エンジンエラーはありません。", "No hay errores del motor."),
    "No pad selected": ("Tidak ada pad dipilih", "パッドが選択されていません", "Ningún pad seleccionado"),
    "Not installed": ("Belum terpasang", "未インストール", "No instalado"),
    "No playback streams": ("Tidak ada aliran pemutaran", "再生ストリームはありません", "No hay flujos de reproducción"),
    "No recording streams": ("Tidak ada aliran rekaman", "録音ストリームはありません", "No hay flujos de grabación"),
    "Noise gate": ("Noise gate", "ノイズゲート", "Puerta de ruido"),
    "Not reported by the engine": ("Tidak dilaporkan oleh mesin", "エンジンから報告されません", "No lo informa el motor"),
    "Open at": ("Buka di", "起動時に開く", "Abrir en"),
    "Open devices": ("Buka perangkat", "デバイスを開く", "Abrir dispositivos"),
    "Open effects": ("Buka efek", "エフェクトを開く", "Abrir efectos"),
    "Pad hotkeys are stored with the preset. Global registration needs the shortcut service planned for stage F7.": (
        "Pintasan pad disimpan bersama preset. Pendaftaran global membutuhkan layanan pintasan yang direncanakan pada tahap F7.",
        "パッドのホットキーはプリセットと共に保存されます。グローバル登録にはステージ F7 で予定されているショートカットサービスが必要です。",
        "Los atajos de pad se guardan con el preset. El registro global necesita el servicio de atajos previsto para la etapa F7.",
    ),
    "Pad settings": ("Pengaturan pad", "パッド設定", "Ajustes del pad"),
    "Page shown when the window opens": (
        "Halaman yang ditampilkan saat jendela dibuka",
        "ウィンドウを開いたときに表示するページ",
        "Página que se muestra al abrir la ventana",
    ),
    "Peak hold": ("Tahan puncak", "ピークホールド", "Retención de picos"),
    "Peaking": ("Peaking", "ピーキング", "Pico"),
    "Performance and debugging": ("Performa dan debugging", "パフォーマンスとデバッグ", "Rendimiento y depuración"),
    "Play": ("Putar", "再生", "Reproducir"),
    "Play audio in another application to see it here.": (
        "Putar audio di aplikasi lain untuk melihatnya di sini.",
        "他のアプリで音声を再生するとここに表示されます。",
        "Reproduce audio en otra aplicación para verlo aquí.",
    ),
    "Play sounds on demand": ("Putar suara saat dibutuhkan", "必要なときにサウンドを再生", "Reproduce sonidos cuando quieras"),
    "Playback streams": ("Aliran pemutaran", "再生ストリーム", "Flujos de reproducción"),
    "Prevent clipping": ("Cegah clipping", "クリッピングを防止", "Evita la saturación"),
    "Preview": ("Pratinjau", "プレビュー", "Vista previa"),
    "Primary": ("Utama", "プライマリ", "Principal"),
    "Purple": ("Ungu", "パープル", "Púrpura"),
    "Q factor": ("Faktor Q", "Q ファクター", "Factor Q"),
    "Real equalizer response from the engine. FFT bins are not exposed yet.": (
        "Respons equalizer nyata dari mesin. Bin FFT belum diekspos.",
        "エンジンからの実際のイコライザー応答。FFT ビンはまだ公開されていません。",
        "Respuesta real del ecualizador del motor. Los bins FFT aún no se exponen.",
    ),
    "Recording streams": ("Aliran rekaman", "録音ストリーム", "Flujos de grabación"),
    "Reduced motion": ("Gerak dikurangi", "動きを減らす", "Movimiento reducido"),
    "Reset": ("Atur ulang", "リセット", "Restablecer"),
    "Reset interface": ("Atur ulang antarmuka", "インターフェースをリセット", "Restablecer interfaz"),
    "Search sound pads": ("Cari pad suara", "サウンドパッドを検索", "Buscar pads de sonido"),
    "Selected": ("Dipilih", "選択中", "Seleccionado"),
    "Set your preferred language": ("Atur bahasa pilihanmu", "好みの言語を設定", "Elige tu idioma preferido"),
    "Shape and enhance your sound": ("Bentuk dan perindah suaramu", "サウンドを形づくり磨く", "Da forma y realza tu sonido"),
    "Sink node": ("Node sink", "シンクノード", "Nodo sink"),
    "Smoothing": ("Penghalusan", "スムージング", "Suavizado"),
    "Sonora does not ship system pads; imported pads appear under All and Custom.": (
        "Sonora tidak menyertakan pad sistem; pad impor muncul di Semua dan Kustom.",
        "Sonora はシステムパッドを同梱していません。インポートしたパッドは「すべて」と「カスタム」に表示されます。",
        "Sonora no incluye pads de sistema; los pads importados aparecen en Todo y Personalizado.",
    ),
    "Source node": ("Node source", "ソースノード", "Nodo source"),
    "Start audio in another application and it will appear here.": (
        "Mulai audio di aplikasi lain dan akan muncul di sini.",
        "他のアプリで音声を開始するとここに表示されます。",
        "Inicia audio en otra aplicación y aparecerá aquí.",
    ),
    "System": ("Sistem", "システム", "Sistema"),
    "The accent is used for active states, meters and the engine pill.": (
        "Aksen digunakan untuk status aktif, meter, dan pil mesin.",
        "アクセントはアクティブ状態、メーター、エンジンピルに使われます。",
        "El acento se usa en estados activos, medidores y la píldora del motor.",
    ),
    "The brick-wall limiter protects the virtual microphone from clipping. Threshold and release are applied to the live chain.": (
        "Limiter brick-wall melindungi mikrofon virtual dari clipping. Threshold dan release diterapkan ke rantai aktif.",
        "ブリックウォールリミッターは仮想マイクをクリッピングから守ります。しきい値とリリースはライブチェーンに適用されます。",
        "El limitador de pared protege al micrófono virtual de la saturación. El umbral y la liberación se aplican a la cadena activa.",
    ),
    "The engine currently runs one chain for the virtual microphone. A separate input chain is tracked for stage F3.": (
        "Mesin saat ini menjalankan satu rantai untuk mikrofon virtual. Rantai input terpisah dijadwalkan pada tahap F3.",
        "現在エンジンは仮想マイク用に 1 本のチェーンを実行します。個別の入力チェーンはステージ F3 で対応予定です。",
        "El motor ejecuta actualmente una cadena para el micrófono virtual. Una cadena de entrada separada está prevista para la etapa F3.",
    ),
    "The engine does not report FFT bins yet.": (
        "Mesin belum melaporkan bin FFT.",
        "エンジンはまだ FFT ビンを報告していません。",
        "El motor aún no informa bins FFT.",
    ),
    "Hotkeys play pads while the Sonora window has focus; global registration arrives with the shortcut service in stage F7.": (
        "Pintasan memutar pad saat jendela Sonora memiliki fokus; pendaftaran global hadir bersama layanan pintasan pada tahap F7.",
        "ホットキーは Sonora ウィンドウにフォーカスがある間パッドを再生します。グローバル登録はステージ F7 のショートカットサービスで追加されます。",
        "Los atajos reproducen pads mientras la ventana de Sonora tiene el foco; el registro global llega con el servicio de atajos en la etapa F7.",
    ),
    "The interface changes immediately. Technical node names stay in English.": (
        "Antarmuka berubah seketika. Nama node teknis tetap dalam bahasa Inggris.",
        "インターフェースはすぐに変わります。技術的なノード名は英語のままです。",
        "La interfaz cambia de inmediato. Los nombres técnicos de nodos permanecen en inglés.",
    ),
    "Theme": ("Tema", "テーマ", "Tema"),
    "Theme, style and interface": ("Tema, gaya, dan antarmuka", "テーマ、スタイル、インターフェース", "Tema, estilo e interfaz"),
    "This module is hosted by PipeWire. Enable it in the chain list; parameters keep the values stored in the preset.": (
        "Modul ini dihosting oleh PipeWire. Aktifkan di daftar rantai; parameter memakai nilai yang tersimpan di preset.",
        "このモジュールは PipeWire がホストします。チェーン一覧で有効にしてください。パラメータはプリセットに保存された値を使います。",
        "PipeWire aloja este módulo. Actívalo en la lista de cadena; los parámetros conservan los valores guardados en el preset.",
    ),
    "Transparency": ("Transparansi", "透明度", "Transparencia"),
    "Unassigned": ("Belum ditetapkan", "未割り当て", "Sin asignar"),
    "Volume": ("Volume", "音量", "Volumen"),
    "Wallpaper": ("Latar", "壁紙", "Fondo"),
    "Wallpaper is not part of this build": (
        "Latar bukan bagian dari build ini",
        "壁紙はこのビルドには含まれません",
        "El fondo no forma parte de esta compilación",
    ),
    "Where the processed signal is auditioned": (
        "Tempat sinyal yang diproses didengarkan",
        "処理済み信号を試聴する場所",
        "Donde se escucha la señal procesada",
    ),
    "Yes": ("Ya", "はい", "Sí"),
    "active": ("aktif", "アクティブ", "activos"),
}
for _index, (_english, _langs) in enumerate(NEW_UI_STRINGS.items()):
    SUPPLEMENTAL[f"ui.new.{_index:03d}"] = {
        "en": _english,
        "id": _langs[0],
        "ja": _langs[1],
        "es": _langs[2],
    }


def unescape(text: str) -> str:
    out: list[str] = []
    i = 0
    mapping = {"n": "\n", "t": "\t", "\\": "\\", "'": "'", '"': '"'}
    while i < len(text):
        char = text[i]
        if char == "\\" and i + 1 < len(text):
            nxt = text[i + 1]
            if nxt in mapping:
                out.append(mapping[nxt])
                i += 2
                continue
            if nxt == "u" and i + 5 < len(text):
                out.append(chr(int(text[i + 2 : i + 6], 16)))
                i += 6
                continue
        out.append(char)
        i += 1
    return "".join(out)


def parse_table(source: str, lang: str) -> dict[str, str]:
    body = re.search(rf"const {lang}: Table = \{{(.*?)\n\}};", source, re.S)
    if not body:
        raise SystemExit(f"could not find the `{lang}` table in {SVELTE}")
    pairs = re.findall(
        r"'((?:[^'\\]|\\.)*)'\s*:\s*'((?:[^'\\]|\\.)*)'", body.group(1), re.S
    )
    return {unescape(key): unescape(value) for key, value in pairs}


def main() -> int:
    if not SVELTE.is_file():
        raise SystemExit(f"missing Svelte dictionary: {SVELTE}")
    source = SVELTE.read_text(encoding="utf-8")
    tables = {lang: parse_table(source, lang) for lang in LANGS}

    messages: dict[str, dict[str, str]] = {}
    keys_by_source: dict[str, list[str]] = defaultdict(list)
    for key, english in tables["en"].items():
        keys_by_source[english].append(key)

    for english, keys in keys_by_source.items():
        keys = sorted(keys)
        entry = {"en": english}
        for lang in LANGS[1:]:
            values = {tables[lang].get(key, english) for key in keys}
            if len(values) > 1:
                print(
                    f"warning: conflicting {lang} translations for {english!r} "
                    f"({', '.join(keys)}); using {keys[0]}",
                    file=sys.stderr,
                )
            entry[lang] = tables[lang].get(keys[0], english)
        messages[english] = entry

    for key, entry in SUPPLEMENTAL.items():
        if entry["en"] in messages:
            print(
                f"warning: supplemental {key} duplicates existing source {entry['en']!r}",
                file=sys.stderr,
            )
            continue
        messages[entry["en"]] = entry

    OUT.mkdir(parents=True, exist_ok=True)
    ordered = sorted(messages.items(), key=lambda item: item[0].lower())
    for lang in LANGS:
        path = OUT / f"sonora_{lang}.ts"
        lines = [
            '<?xml version="1.0" encoding="utf-8"?>',
            "<!DOCTYPE TS>",
            f'<TS version="2.1" language="{lang}" sourcelanguage="en">',
            "<context>",
            "    <name>Sonora</name>",
        ]
        for english, entry in ordered:
            if lang != "en" and entry.get(lang, english) == english:
                # Untranslated (identical) strings still need an entry so the
                # catalogue has a complete, stable shape.
                pass
            lines.append("    <message>")
            lines.append(f"        <source>{escape(english)}</source>")
            lines.append(
                f"        <translation>{escape(entry.get(lang, english))}</translation>"
            )
            lines.append("    </message>")
        lines += ["</context>", "</TS>", ""]
        path.write_text("\n".join(lines), encoding="utf-8")
        print(f"wrote {path.relative_to(REPO)} ({len(ordered)} messages)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
