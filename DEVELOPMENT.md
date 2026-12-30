# Slop Jamz dashboard

One window that lists every public repo in https://github.com/Slop-Jamz and installs, opens, updates and removes them. Run `dist\Slop Jamz.exe`; nothing else to install.

- The list comes live from GitHub, so new repos appear without changing the dashboard.
- A repo installs from its newest release: an `.exe`, else a `.zip`, else an installer. A release without a Windows program (a mod, say) downloads all its files. A repo without releases downloads its source code.
- **Open** starts the program. Without one it opens the project's web page in the browser: an `.html` at the top named like the repo, or `index.html`. With neither, it opens the folder.
- Everything goes to `Slop Jamz\<repo>` next to the exe (0.2.0 used `%USERPROFILE%\Slop Jamz`; those installs are moved over at start). Updates keep other files in that folder; an old source copy goes to the Recycle Bin.
- Downloads are checked against the size and SHA-256 GitHub publishes.
- The dashboard updates itself from https://github.com/Slop-Jamz/slop-jamz-dashboard (`src/update.rs`).
- `installer/` is the setup program, made with [Inno Setup 7](https://jrsoftware.org/isinfo.php) (`installer/setup.iss`, built by `installer/build.ps1`). It carries one fixed version of the dashboard, so it downloads nothing and its size stays the same; the dashboard updates itself afterwards. Our own C# installer before it was taken for malware by Windows Defender. The 0.6.2 one of those relies on `--remove-installer` in `src/update.rs`. `/desktop=<folder>` points a test at another desktop folder.
- The list of repos is reused for an hour (`FRESH` in `src/install.rs`), as GitHub allows 60 lookups an hour per connection. GitHub is only asked at a start after that, or by the Refresh button.
- `src/window.rs` gives the window its size and position: 1920 by 1080 the first time (smaller if the screen is), afterwards as the user left it (`window` in the settings).
- `src/pointer.rs` makes the mouse pointers; `cursor` in the settings says which. `assets/pointer/make_pointer.py` painted Stingaling 2.0.
- `src/motion.rs` has the animations: the list's first appearance, the wheel's glide, cards coming into view, and menus. `animations` in the settings turns them off.
- `src/intro.rs` is the startup screen; the smoke is drawn in code. `skip_intro` in the settings turns it off.
- The cog holds the settings (kept in `Slop Jamz\.settings.json`). Size scales the whole window through egui's zoom. Fonts: Papyrus if a `Papyrus*.ttf` is next to the exe or installed, our own Stingaling 3.0 (the default without Papyrus), 2.0 (another capital H) and 1.0 (narrower) (all drawn by `assets/stingaling/make_font.py`) or plain Segoe UI. Papyrus is a paid font: never bundle or publish it.

Build: `cargo build --release`, tests: `cargo test --release`. `SLOPJAMZ_API`, `SLOPJAMZ_UPDATE_URL` and `SLOPJAMZ_DIR` point a test at other servers and another folder. `src/catalog.rs` reads GitHub, `src/install.rs` handles files, `src/fonts.rs` the settings (fonts and size), `src/app.rs` is the window.
