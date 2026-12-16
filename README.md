# Windows App Auditor

A fast, zero-background-process Windows desktop utility built in Rust (`eframe`/`egui`) that audits all installed desktop (Win32) and Microsoft Store (UWP) applications from A to Z on demand.

## Features

- **Zero Background Overhead:** Scans your system only when launched—no background services or tray daemons consuming RAM.
- **Unified A–Z Discovery:** Merges 64-bit/32-bit Windows Registry (`Uninstall` keys) and Microsoft Store (`Appx`) packages into one searchable table.
- **Installation & Usage Forensics:**
  - **Installed On:** Reads Registry `InstallDate` with automatic fallback to install directory creation timestamps.
  - **Last Used:** Detects currently active processes and scans `C:\Windows\Prefetch` against real executables inside each app's install folder.
  - **Session Duration:** Displays live uptime for currently running applications.
  - **Uninstall History:** Maintains a local snapshot (`app_history.json`) to detect and timestamp removed applications across scans.
  - **Disk Size & Metadata:** Calculates folder disk usage (MB), publisher, version, and install path with one-click folder navigation.
- **Interactive GUI:** Sortable columns, status filters (`All`, `Running`, `Installed`, `Uninstalled`), Dark/Light theme toggle, and one-click CSV export (`app_audit_report.csv`).

## Requirements

- **OS:** Windows 10 or Windows 11 (x64)
- **Permissions:** Running as **Administrator** is recommended so the scanner can read `C:\Windows\Prefetch` for historical `Last Used` timestamps.
- **Build Toolchain (if building from source):** Rust & Cargo (Edition 2021+)

## Quick Start

### Option 1: Download Prebuilt Binary
1. Go to the **Releases** page and download `app_auditor.exe`.
2. Place `app_auditor.exe` in a dedicated folder (e.g., `D:\Tools\AppAuditor\`) so it can store its local `app_history.json` snapshot alongside the executable.
3. Right-click `app_auditor.exe` → **Run as administrator**.

### Option 2: Build from Source
```powershell
git clone https://github.com
cd windows-app-auditor
cargo build --release
```
The compiled binary will be generated at `target\release\app_auditor.exe`.

## Project Structure

```text
├── Cargo.toml        # Dependencies (eframe, egui_extras, winreg, sysinfo, chrono, serde)
├── src/
│   ├── main.rs       # Native desktop GUI, sorting, filtering, and theme toggle
│   ├── models.rs     # Data structures and date/duration formatters
│   ├── scanner.rs    # Process matching, Prefetch correlation, and snapshot diffing
│   └── sources.rs    # Windows Registry, Appx Store, directory sizing, and CSV export
```

## License

This project is licensed under the MIT License — see the [LICENSE](LICENSE) file for details.
