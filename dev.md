# Skulli — Developer Setup & Dev Mode Guide

This guide explains how to set up your environment, run **Skulli** in development mode, execute tests, and build installers for **Windows**, **macOS**, and **Linux (`.deb`)**.

---

## 1. Prerequisites

| Tool | Version | Notes |
| --- | --- | --- |
| **Node.js** | 22+ | Comes with `npm` |
| **Rust** | stable | Install via [rustup.rs](https://rustup.rs) |

### Platform System Libraries

- **Linux (Ubuntu / Debian)**:
  ```bash
  sudo apt-get update
  sudo apt-get install -y \
    libwebkit2gtk-4.1-dev \
    libappindicator3-dev \
    librsvg2-dev \
    libsecret-1-dev \
    patchelf
  ```
- **macOS**:
  ```bash
  xcode-select --install
  ```
- **Windows**:
  - Install **Visual Studio Build Tools** (Desktop development with C++ workload).
  - WebView2 Runtime is included on Windows 11 (and available via Microsoft's bootstrapper on Windows 10).

---

## 2. Project Structure

```text
skulli/
├── crates/skulli-core/     # All business logic, SQLite schema, migrations, rules & tests
│   ├── migrations/         # Versioned SQL migrations (0001..0003)
│   ├── src/                # Engine, auth, fees, M-Pesa, dashboards, comms, ops, cron, year-end
│   └── tests/              # Unit & integration tests (including workbook acceptance checks)
├── src-tauri/              # Tauri 2 desktop shell, typed IPC commands, OS keyring, icons
│   ├── src/lib.rs          # Command handlers & 60s EAT cron ticker
│   ├── tauri.conf.json     # Window size & Windows/macOS/Linux(.deb) bundle config
│   └── icons/              # App icons
├── src/                    # Angular frontend (standalone components, signals, strict TS, ECharts)
│   └── app/
│       ├── core/           # Models, Tauri API service, state, auth guard
│       ├── layout/         # Plum & copper sidebar shell
│       ├── shared/         # Reusable Apache ECharts component
│       └── features/       # Today, Dashboard, Learners, Classes, Teachers, Attendance,
│                           # Gradebook, Reports, Fees, Communications, Calendar, Settings,
│                           # Operations, Import, Login
├── docs/USER_GUIDE.md      # End-user guide
└── .github/workflows/      # Cross-platform installer release workflow
```

---

## 3. First-Time Setup

```bash
cd /path/to/school-management-sys/skulli
npm install
```

Rust crates are downloaded and compiled automatically on the first Cargo or Tauri command.

---

## 4. Running in Dev Mode

### Full Desktop App (Angular + Rust + SQLite)
```bash
cd skulli
NG_CLI_ANALYTICS=false npx tauri dev
```
This automatically:
1. Starts the Angular dev server (`npm start`) on `http://localhost:4200`.
2. Compiles `skulli-core` and `src-tauri` in debug mode.
3. Opens the native **Skulli** desktop window (`1366×768`) with live reload for Angular and Rust changes.

> **Tip**: Setting `NG_CLI_ANALYTICS=false` avoids Angular's interactive analytics prompt on fresh environments.

### Frontend Only (Optional UI Check)
```bash
cd skulli
NG_CLI_ANALYTICS=false npm start
```
*(Note: Tauri backend commands require the desktop window from `npx tauri dev`.)*

---

## 5. Testing & Verification

### Run All Rust Core Tests
```bash
cd skulli
cargo test -p skulli-core
```
This runs every rule test, workbook acceptance test (`School_Management.xlsm`), PDF/CSV/XLSX export checks, M-Pesa/Kenya helpers, dual dashboard RBAC checks, communications tests, backup/restore round-trip, cron scheduler, and year-end rollover tests.

### Check Tauri Native Crate
```bash
cd skulli
cargo check -p skulli
```

### Production Angular Build
```bash
cd skulli
NG_CLI_ANALYTICS=false npm run build
```

---

## 6. Building Installers

Configured in `src-tauri/tauri.conf.json`:

| Platform | Command | Output |
| --- | --- | --- |
| **Linux (`.deb`)** | `npx tauri build --bundles deb` | `src-tauri/target/release/bundle/deb/*.deb` |
| **Windows (NSIS / MSI)** | `npx tauri build --bundles nsis,msi` | `src-tauri/target/release/bundle/nsis/*.exe` & `msi/*.msi` |
| **macOS (DMG / App)** | `npx tauri build --bundles dmg,app` | `src-tauri/target/release/bundle/dmg/*.dmg` |

For automated builds across all three operating systems, push a version tag (e.g. `v0.1.0`) or manually run **Actions → Release Installers (Windows, macOS, Linux .deb)** defined in `.github/workflows/release-installers.yml`.

---

## 7. Troubleshooting

- **`javascriptcoregtk-4.1.pc` or `libsecret-1` not found on Linux**: Install the apt packages listed in Section 1.
- **`patchelf` missing during `.deb` bundling**: Run `sudo apt-get install -y patchelf`.
- **Where is the SQLite database stored?** In your OS app-data folder for identifier `com.skulli.app` (as `skulli.db`, with automatic/manual backups under `backups/`).
- **Where are API keys stored?** In the OS credential store / keyring under service name `com.skulli.app` (`mpesa_consumer_key`, `mpesa_consumer_secret`, `mpesa_passkey`, `smtp_password`, `whatsapp_api_token`, `sms_api_key`).
- **Demo Mode date**: When importing `School_Management.xlsm` as sample data, Skulli sets the simulated date to `2026-11-04` so dashboard and fee figures match the workbook acceptance checks. You can adjust or clear it under **Settings** or **Import & Demo Data**.
