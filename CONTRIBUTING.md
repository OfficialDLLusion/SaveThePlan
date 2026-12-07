# Contributing to SaveThePlan

<p align="center">
  <a href="https://www.dllusion.com"><img src="assets/dllusion-badge.svg" alt="Studio DLLusion www.dllusion.com .keng" height="32" /></a>
</p>

<p align="center">
  <img src="assets/dllusion-divider.svg" alt="" width="100%" />
</p>

**SaveThePlan** is built by **.keng** at **Studio DLLusion** ([www.dllusion.com](https://www.dllusion.com)) as free noncommercial software. Pull requests that improve stability, security, or usability are welcome.

## Ground Rules

1. **Offline Only**: No cloud calls, no telemetry, and no weakening of the Tauri Content Security Policy or path guards.
2. **Honest Security**: Back every security or storage change with offline unit tests and clear wording.
3. **Keep Attribution Intact**: Never alter [LICENSE](LICENSE), [NOTICE](NOTICE), or the **DLLusion / .keng** header at the top of source files.
4. **Noncommercial Sharing**: All contributions are shared under the PolyForm Noncommercial License 1.0.0.

## Pull Requests

1. Fork [OfficialDLLusion/SaveThePlan](https://github.com/OfficialDLLusion/SaveThePlan).
2. Run the local checks before opening a pull request:
   ```bash
   npm run build:plugin
   npm run frontend:build
   npm run backend:test
   ```
3. Do not commit `target/`, `node_modules/`, `dist/`, or private vault data.

## Bug Reports

* Share clear steps to reproduce, your Windows 10 or 11 version, and what you expected to happen.
* Never attach personal vault databases or private notes to public issues.
