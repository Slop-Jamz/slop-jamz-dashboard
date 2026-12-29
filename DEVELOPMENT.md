# Slop Jamz dashboard

One window that lists every public repo in https://github.com/Slop-Jamz and installs, opens, updates and removes them. Run `dist\Slop Jamz.exe`; nothing else to install.

- The list comes live from GitHub, so new repos appear without changing the dashboard.
- A repo installs from its newest release: an `.exe`, else a `.zip`, else an installer. A release without a Windows program (a mod, say) downloads all its files. A repo without releases downloads its source code.
- Everything goes to `Slop Jamz\<repo>` next to the exe (0.2.0 used `%USERPROFILE%\Slop Jamz`; those installs are moved over at start). Updates keep other files in that folder; an old source copy goes to the Recycle Bin.
- Downloads are checked against the size and SHA-256 GitHub publishes.
- The dashboard updates itself from https://github.com/Slop-Jamz/slop-jamz-dashboard (`src/update.rs`).
- Text is in Papyrus if a `Papyrus*.ttf` is next to the exe or installed in Windows, else in the bundled Macondo. Papyrus is a paid font: never bundle or publish it.

Build: `cargo build --release`, tests: `cargo test --release`. `SLOPJAMZ_API`, `SLOPJAMZ_UPDATE_URL` and `SLOPJAMZ_DIR` point a test at other servers and another folder. `src/catalog.rs` reads GitHub, `src/install.rs` handles files, `src/app.rs` is the window.
