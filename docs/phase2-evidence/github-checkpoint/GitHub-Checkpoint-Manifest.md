# SONORA — GitHub Checkpoint Manifest (Phase 2.1–2.3.1)

**Branch:** `feat/qt-ui`  
**Remote:** `origin` → `git@github.com:AltraCaeltharion/sonora.git`  
**Remote branch:** `origin/feat/qt-ui`  
**HEAD sebelum checkpoint:** `87bad015390ef99893a1b8a226fce7c868db9668`  
**Commit message:** `feat(app): checkpoint session architecture through phase 2.3.1`  
**Tanggal:** 19 Desember 2026  
**Label bukti:** `VERIFIED` = dijalankan/diamati langsung; `PARTIALLY VERIFIED` = sebagian; `NOT VERIFIED` = belum diuji.

## 1. Tujuan checkpoint

Menyimpan implementasi dan evidence SONORA Phase 2.1, 2.2, 2.3, dan 2.3.1 ke `origin/feat/qt-ui` sebagai satu commit checkpoint yang dapat direview. Phase 2.4 tidak dimulai pada sesi ini.

## 2. Verifikasi preflight — `VERIFIED`

| Pemeriksaan | Hasil |
| --- | --- |
| Branch | `feat/qt-ui` |
| HEAD | `87bad015390ef99893a1b8a226fce7c868db9668` |
| Remote `origin` | `git@github.com:AltraCaeltharion/sonora.git` |
| `origin/feat/qt-ui` | `87bad015390ef99893a1b8a226fce7c868db9668` |
| Divergence lokal vs remote | `0 0` sebelum checkpoint |
| Perubahan remote baru | tidak ada setelah `git fetch origin` |
| Backup Phase 1.6 | tidak disentuh |

## 3. Klasifikasi file final (114 file)

| Kelompok | Jumlah file | Catatan |
| --- | ---: | --- |
| Phase 2.1 — Domain Model | 14 | `Cargo.toml`, `Cargo.lock` root dialokasikan ke Phase 2.2; core files + evidence 2.1 |
| Phase 2.2 — Storage | 33 | root `Cargo.toml`/`Cargo.lock`, `crates/store/**`, evidence 2.2 |
| Phase 2.3 — App/Session | 32 | `crates/app/**` termasuk perubahan Phase 2.3.1 di dalamnya, evidence 2.3 |
| Phase 2.3.1 — Non-blocking startup | 12 | `docs/phase2-evidence/phase2.3.1/**`; kode startup ada di `crates/app/**` |
| Phase 2.0 & historical evidence | 18 | `docs/phase1-evidence/**`, `docs/phase2-evidence/**` Phase 2.0 |
| Checkpoint documentation | 5 | 3 Markdown + laporan DOCX/PDF |
| **Total** | **114** | 4 tracked modified + 105 untracked + 5 dokumen checkpoint |

## 4. Daftar lengkap file final

Daftar berikut adalah rencana staging aktual (path per-path, tanpa `git add -A`) yang mencakup seluruh file Phase 2.1–2.3.1 dan 5 dokumen checkpoint:

```text
Cargo.lock
Cargo.toml
crates/app/Cargo.toml
crates/app/src/commands.rs
crates/app/src/dispatcher.rs
crates/app/src/engine_adapter.rs
crates/app/src/error.rs
crates/app/src/lib.rs
crates/app/src/lifecycle.rs
crates/app/src/session.rs
crates/app/src/startup.rs
crates/app/src/state.rs
crates/app/src/validation.rs
crates/app/tests/commands.rs
crates/app/tests/common/mod.rs
crates/app/tests/lifecycle.rs
crates/app/tests/persistence.rs
crates/app/tests/startup.rs
crates/app/tests/startup_async.rs
crates/app/tests/validation.rs
crates/core/Cargo.toml
crates/core/src/domain.rs
crates/core/src/lib.rs
crates/core/tests/fixtures/legacy-preset-all-kinds.json
crates/core/tests/fixtures/legacy-preset-default.json
crates/core/tests/fixtures/legacy-preset-no-extras.json
crates/core/tests/phase2_1_domain.rs
crates/store/Cargo.toml
crates/store/src/atomic_write.rs
crates/store/src/backup.rs
crates/store/src/config.rs
crates/store/src/error.rs
crates/store/src/lib.rs
crates/store/src/migration.rs
crates/store/src/paths.rs
crates/store/src/preset_store.rs
crates/store/src/validation.rs
crates/store/tests/atomic_write.rs
crates/store/tests/backup_restore.rs
crates/store/tests/common/mod.rs
crates/store/tests/corruption_recovery.rs
crates/store/tests/fixtures/legacy-config-v0-all-kinds.json
crates/store/tests/fixtures/legacy-config-v0-minimal.json
crates/store/tests/fixtures/legacy-config-v0-no-extras.json
crates/store/tests/fixtures/legacy-config-v0-out-of-range.json
crates/store/tests/fixtures/legacy-config-v0-unknown-fields.json
crates/store/tests/legacy_migration.rs
crates/store/tests/paths.rs
crates/store/tests/unknown_fields.rs
docs/phase1-evidence/about.png
docs/phase1-evidence/devices.png
docs/phase1-evidence/effects.png
docs/phase1-evidence/help.png
docs/phase1-evidence/home.png
docs/phase1-evidence/qmllint.txt
docs/phase1-evidence/settings.png
docs/phase1-evidence/soundboard-pad.png
docs/phase1-evidence/soundboard.png
docs/phase2-evidence/P2.0-Architecture-Diagrams.md
docs/phase2-evidence/P2.0-PipeWire-Spike.md
docs/phase2-evidence/P2.0-Preset-Compatibility.md
docs/phase2-evidence/P2.0-Qt-Bridge-Audit.md
docs/phase2-evidence/P2.0-Tauri-Compatibility.md
docs/phase2-evidence/P2.0-Technical-Audit.md
docs/phase2-evidence/P2.0-Test-Results.md
docs/phase2-evidence/SONORA-Phase-2.0-Report.docx
docs/phase2-evidence/SONORA-Phase-2.0-Report.pdf
docs/phase2-evidence/github-checkpoint/GitHub-Checkpoint-Commit-Details.md
docs/phase2-evidence/github-checkpoint/GitHub-Checkpoint-Manifest.md
docs/phase2-evidence/github-checkpoint/GitHub-Checkpoint-Test-Results.md
docs/phase2-evidence/github-checkpoint/SONORA-GitHub-Checkpoint-Report.docx
docs/phase2-evidence/github-checkpoint/SONORA-GitHub-Checkpoint-Report.pdf
docs/phase2-evidence/phase2.1/P2.1-Architecture-Decisions.md
docs/phase2-evidence/phase2.1/P2.1-Domain-Model.md
docs/phase2-evidence/phase2.1/P2.1-Legacy-Compatibility.md
docs/phase2-evidence/phase2.1/P2.1-Preset-Versioning.md
docs/phase2-evidence/phase2.1/P2.1-Test-Results.md
docs/phase2-evidence/phase2.1/SONORA-Phase-2.1-Report.docx
docs/phase2-evidence/phase2.1/SONORA-Phase-2.1-Report.pdf
docs/phase2-evidence/phase2.2/P2.2-Architecture-Decisions.md
docs/phase2-evidence/phase2.2/P2.2-Backup-and-Atomic-Write.md
docs/phase2-evidence/phase2.2/P2.2-Config-Versioning.md
docs/phase2-evidence/phase2.2/P2.2-Corruption-Recovery.md
docs/phase2-evidence/phase2.2/P2.2-Legacy-Migration.md
docs/phase2-evidence/phase2.2/P2.2-Store-Architecture.md
docs/phase2-evidence/phase2.2/P2.2-Test-Results.md
docs/phase2-evidence/phase2.2/SONORA-Phase-2.2-Report.docx
docs/phase2-evidence/phase2.2/SONORA-Phase-2.2-Report.pdf
docs/phase2-evidence/phase2.3.1/P2.3.1-Architecture-Decision.md
docs/phase2-evidence/phase2.3.1/P2.3.1-Command-Before-Ready-Policy.md
docs/phase2-evidence/phase2.3.1/P2.3.1-Git-Status.md
docs/phase2-evidence/phase2.3.1/P2.3.1-Shutdown-Race-Test-Results.md
docs/phase2-evidence/phase2.3.1/P2.3.1-Startup-Lifecycle-Diagram.md
docs/phase2-evidence/phase2.3.1/P2.3.1-Startup-Result-API.md
docs/phase2-evidence/phase2.3.1/P2.3.1-Test-Results.md
docs/phase2-evidence/phase2.3.1/P2.3.1-Thread-Ownership-Evidence.md
docs/phase2-evidence/phase2.3.1/SONORA-Phase-2.3.1-Report.docx
docs/phase2-evidence/phase2.3.1/SONORA-Phase-2.3.1-Report.pdf
docs/phase2-evidence/phase2.3.1/assets/diagram-1-worker-startup-flow.png
docs/phase2-evidence/phase2.3.1/assets/diagram-2-thread-ownership.png
docs/phase2-evidence/phase2.3/P2.3-Architecture-Decisions.md
docs/phase2-evidence/phase2.3/P2.3-Architecture.md
docs/phase2-evidence/phase2.3/P2.3-Commands-and-Coalescing.md
docs/phase2-evidence/phase2.3/P2.3-Persistence-and-Migration.md
docs/phase2-evidence/phase2.3/P2.3-Risks-and-Readiness.md
docs/phase2-evidence/phase2.3/P2.3-Session-Lifecycle.md
docs/phase2-evidence/phase2.3/P2.3-Test-Results.md
docs/phase2-evidence/phase2.3/P2.3-Validation-Contract.md
docs/phase2-evidence/phase2.3/SONORA-Phase-2.3-Report.docx
docs/phase2-evidence/phase2.3/SONORA-Phase-2.3-Report.pdf
docs/phase2-evidence/phase2.3/assets/diagram-1-architecture.png
docs/phase2-evidence/phase2.3/assets/diagram-2-startup-flow.png
docs/phase2-evidence/phase2.3/assets/diagram-3-command-lifecycle.png
docs/phase2-evidence/phase2.3/assets/diagram-4-persistence-migration.png
```

## 5. File utama per fase

- **Phase 2.1:** `crates/core/src/domain.rs`, `crates/core/tests/phase2_1_domain.rs`, fixture legacy preset, `docs/phase2-evidence/phase2.1/P2.1-Domain-Model.md`, laporan 2.1.
- **Phase 2.2:** `crates/store/src/{config,validation,migration,backup,atomic_write,paths,preset_store,error,lib}.rs`, test store, laporan 2.2.
- **Phase 2.3:** `crates/app/src/{session,dispatcher,commands,lifecycle,state,validation,engine_adapter,error,lib}.rs`, test commands/persistence/validation/lifecycle/startup, laporan 2.3.
- **Phase 2.3.1:** `crates/app/src/startup.rs`, `crates/app/tests/startup_async.rs`, sesuaian `crates/app/src/{session,lifecycle,lib,error}.rs`, evidence `docs/phase2-evidence/phase2.3.1/**`, laporan 2.3.1.
- **Checkpoint:** 3 Markdown ini, `SONORA-GitHub-Checkpoint-Report.docx`, `SONORA-GitHub-Checkpoint-Report.pdf`.

## 6. Integritas dan keamanan — `VERIFIED`

- Tidak ada file sensitif (`.env`, `*.pem`, `*.key`, `id_rsa`, `id_ed25519`) di antara file checkpoint.
- Tidak ada credential/token umum terdeteksi pada scan konten teks.
- Tidak ada `target/`, `node_modules/`, cache build, file sementara, atau konfigurasi pengguna yang di-stage; semuanya di-ignore `.gitignore`.
- Binary yang disertakan hanya PNG diagram/evidence, DOCX, dan PDF laporan yang memang diminta.
- Tidak ada file backup Phase 1.6 yang diubah.

## 7. Status pasca-commit/push

Manifest ini dibuat sebelum commit agar menjadi bagian checkpoint. SHA commit baru dan hasil verifikasi push tidak dapat ditanam ke dalam dirinya sendiri; nilai final diverifikasi dengan `git rev-parse HEAD`, `git rev-parse origin/feat/qt-ui`, `git status -sb`, dan `git log -5 --oneline --decorate` setelah push serta dilaporkan pada ringkasan akhir checkpoint.
