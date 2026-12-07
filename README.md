<div align="center">

<img src="assets/dllusion-hero.svg" alt="SaveThePlan by Studio DLLusion and .keng" width="100%" />

<br /><br />

<a href="https://www.dllusion.com"><img src="assets/nav-website.svg" alt="Studio DLLusion Website" height="34" /></a>
&nbsp;
<a href="https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg"><img src="assets/nav-youtube.svg" alt="YouTube .keng" height="34" /></a>
&nbsp;
<a href="#download"><img src="assets/nav-download.svg" alt="Download Windows Setup" height="34" /></a>
&nbsp;
<a href="#architecture"><img src="assets/nav-architecture.svg" alt="Architecture" height="34" /></a>
&nbsp;
<a href="#security"><img src="assets/nav-security.svg" alt="Security" height="34" /></a>
&nbsp;
<a href="#build"><img src="assets/nav-build.svg" alt="Build From Source" height="34" /></a>
&nbsp;
<a href="LICENSE"><img src="assets/nav-license.svg" alt="PolyForm Noncommercial 1.0.0" height="34" /></a>

<br /><br />

<a href="https://www.dllusion.com"><img src="assets/dllusion-badge.svg" alt="Studio DLLusion www.dllusion.com .keng" height="32" /></a>

</div>

<p align="center">
  <img src="assets/dllusion-divider.svg" alt="" width="100%" />
</p>

# SaveThePlan

Built solo by **.keng** at **Studio DLLusion** ([www.dllusion.com](https://www.dllusion.com)). Free for everyone, never for sale or corporate profit.

**SaveThePlan** is an offline Windows workspace for stream notes, project planning, and floating desktop notes. No cloud accounts, no tracking, and no paywalls. Your work stays as plain files on your own drive.

<p align="center">
  <img src="assets/dllusion-bento.svg" alt="SaveThePlan Overview" width="100%" />
</p>

<p align="center">
  <img src="assets/dllusion-divider.svg" alt="" width="100%" />
</p>

<a id="download"></a>

## Download for Windows

Grab the installer directly from this repository and run it:

* **[Download SaveThePlanSetup.exe](https://github.com/OfficialDLLusion/SaveThePlan/raw/main/SaveThePlanSetup.exe)** (`2.36 MB` · [`SaveThePlanSetup.exe`](SaveThePlanSetup.exe))
* **System**: Windows 10 or Windows 11 (64 bit) with WebView2 Runtime (already included on Windows 11 and current Windows 10).
* **No Admin Rights Needed**: Installs into `%LOCALAPPDATA%\Programs\SaveThePlan` with Start Menu and optional Desktop shortcuts. Your local vault in `%LOCALAPPDATA%\SaveThePlan` stays untouched during updates or uninstall.
* **SmartScreen Tip**: This is a free community build without a paid corporate certificate. If Windows shows a prompt, click **More info** and **Run anyway**, or check the SHA256 hash below.
* **SHA256**: `576CBBAB76CC32F4E73AB8CBD6EA8087E40E56C0902301E9E3A1F1C0F0E058D1`

<p align="center">
  <img src="assets/dllusion-divider.svg" alt="" width="100%" />
</p>

## Screenshots

<p align="center">
  <img src="assets/screenshots/01-stream-workspace.png" alt="SaveThePlan Stream Workspace" width="100%" />
</p>

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/02-project-plan.png" alt="Project Plan Kanban Board" width="100%" /><br />
      <strong>Project Plan Board</strong><br />
      <sub>Custom columns, priority badges, inline editing, and optional second window</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/03-context-colors.png" alt="Channel Context and Type Colors" width="100%" /><br />
      <strong>Channel Context &amp; Type Colors</strong><br />
      <sub>Separate labels and custom hex colors for every text channel</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/04-project-overview.png" alt="Project Overview and Floating Notes" width="100%" /><br />
      <strong>Overview &amp; Floating Notes</strong><br />
      <sub>Live counters, Markdown overview, and pinned notes with Whiteboard plugin support</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/05-appearance-studio.png" alt="Appearance Studio" width="100%" /><br />
      <strong>34 Dark &amp; OLED Themes</strong><br />
      <sub>Eye friendly dark palettes per server or globally, plus fast UI zoom</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="assets/dllusion-divider.svg" alt="" width="100%" />
</p>

## What Is Inside

* **Local Files First**: Notes and tasks live as plain local files indexed by bundled SQLite FTS5 for instant `Ctrl + K` search.
* **Stream Channels**: Group channels into folders, link with `[[Channel]]` and `#Topic`, attach local files verified with BLAKE3, and push any note straight to your board.
* **Kanban Project Plan**: Each server has its own board with custom columns, priorities, and a separate plan window when you use two monitors.
* **Floating Notes & Whiteboard**: Keep small pinned note windows over other apps and load offline `.stpplugin` views such as the infinite Whiteboard.
* **Multi Drive Backups**: Incremental snapshots across local drives and USB sticks with full BLAKE3 hash checks.
* **34 Dark & OLED Designs & 12 Languages**: Custom themes per server, resizable sidebar, UI zoom, and 12 built in offline languages.

<p align="center">
  <img src="assets/dllusion-divider.svg" alt="" width="100%" />
</p>

<a id="architecture"></a>

## Architecture

<p align="center">
  <img src="assets/dllusion-architecture.svg" alt="SaveThePlan Architecture" width="100%" />
</p>

<a id="security"></a>

## Privacy & Security

* **Strict Offline Air Gap**: The Tauri v2 Content Security Policy blocks all external network traffic and telemetry.
* **Password Locks**: Optional Argon2id lock for the whole app, single servers, or private channels, paired with auto lock and a Privacy Veil when unfocused. Vault files stay readable on disk for durability; pair with Windows BitLocker for full disk encryption.
* **Screen & Clipboard Guard**: Optional Win32 capture shield (`SetWindowDisplayAffinity`) and automatic clipboard clearing.

<p align="center">
  <img src="assets/dllusion-divider.svg" alt="" width="100%" />
</p>

<a id="build"></a>

## Build From Source

Requires **Windows 10 or 11**, **Node.js 18+**, and **Rust 1.77+ (MSVC)**.

```bash
git clone https://github.com/OfficialDLLusion/SaveThePlan.git
cd SaveThePlan/frontend
npm ci
cd ..
npm run build:plugin
npm run frontend:build
npm run backend:test
npm run build:installer
```

<p align="center">
  <img src="assets/dllusion-divider.svg" alt="" width="100%" />
</p>

## Credits & License

<table>
  <thead>
    <tr>
      <th align="left">Role</th>
      <th align="left">Name</th>
      <th align="left">Link</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><strong>Studio</strong></td>
      <td><strong>DLLusion</strong></td>
      <td><a href="https://www.dllusion.com">www.dllusion.com</a></td>
    </tr>
    <tr>
      <td><strong>Founder &amp; Developer</strong></td>
      <td><strong>.keng</strong></td>
      <td><a href="https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg">Official YouTube Channel</a></td>
    </tr>
    <tr>
      <td><strong>Repository</strong></td>
      <td><strong>OfficialDLLusion</strong></td>
      <td><a href="https://github.com/OfficialDLLusion/SaveThePlan">github.com/OfficialDLLusion/SaveThePlan</a></td>
    </tr>
  </tbody>
</table>

> **Required Notice:**
> `Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)`
>
> Every copy, fork, or derivative work must keep the studio name **DLLusion**, the website **https://www.dllusion.com**, the author **.keng**, and the [official YouTube channel](https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg) intact under [LICENSE](LICENSE) and [NOTICE](NOTICE).

* **Updates**: See [PATCHNOTES.md](PATCHNOTES.md).
* **Contributing**: See [CONTRIBUTING.md](CONTRIBUTING.md).
* **License**: **PolyForm Noncommercial License 1.0.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

<br />

<p align="center">
  <img src="assets/dllusion-footer.svg" alt="The DLLusion Pledge" width="100%" />
</p>
