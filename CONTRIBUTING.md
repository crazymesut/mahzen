# Contributing to Mahzen

Thanks for your interest in Mahzen. Bug reports, ideas, translations and pull requests are all welcome.

By taking part in this project you agree to follow its [Code of Conduct](CODE_OF_CONDUCT.md).

## Reporting a bug or asking for a feature

Open an [issue](https://github.com/crazymesut/mahzen/issues). For a bug, please include:

- your system and its version (for example macOS 15.2, Windows 11, Ubuntu 24.04),
- the Mahzen version (shown in Settings),
- which Docker engine you use (Colima, OrbStack, Docker Desktop, Rancher Desktop or plain Docker on Linux),
- what you did, what you expected and what happened instead.

Do not report security problems in a public issue. See [SECURITY.md](SECURITY.md).

## Setting up

You need Rust (stable), Node 22 and pnpm 10. On Linux, also the [system libraries for Tauri](https://v2.tauri.app/start/prerequisites/#linux).

```sh
pnpm install
pnpm tauri dev      # run the app in development mode
```

To see the interface in a browser with sample data, without Tauri, run `pnpm dev` and open `http://localhost:1420/`. Add `?lang=en` or `?lang=tr`, `?engine=off`, `?view=settings` or `?view=logs`.

The [Development](README.md#development) section of the README describes how the project is laid out.

## Before opening a pull request

Run the same checks as CI. A pull request into `main` runs them on macOS, Windows and Linux.

```sh
pnpm check
pnpm build
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
```

## Conventions

- **Code is in English.** Identifiers, comments, commit messages and log output are written in English.
- **Interface text comes from the locale files.** Never write user-facing text in the code. Add a key to `src/locales/en.json` and `src/locales/tr.json`; if you only speak one of the two languages, say so in the pull request and the text will be translated before merge.
- **The app follows the system language** and falls back to English.
- **Platform-specific code** goes in `src-tauri/src/platform/`, not in the shared modules.
- Keep a pull request to one change. Small, focused pull requests are reviewed faster.

## Adding a language

Copy `src/locales/en.json` to a new file named after the language code (for example `de.json`), translate the values, and register the language in `src/lib/i18n.svelte.ts` and `src-tauri/src/i18n.rs`.

## Pull requests

1. Fork the repository and create a branch from `main`.
2. Make your change and run the checks above.
3. Open a pull request that explains what changes and why. Screenshots help for interface changes.

Releases are made by the maintainer; you do not need to change version numbers.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
