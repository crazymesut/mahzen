# Mahzen

**Your Docker. One click away.**

**English** · [Türkçe](README.tr.md)

Mahzen runs your Docker engine and containers from the menu bar. Start or stop the engine with one switch, see your compose projects at a glance, read logs, open a shell, and free up disk space without opening a terminal or a heavy dashboard.

It works on macOS, Windows and Linux, in English and Turkish.

<p align="center">
  <img src="docs/images/en-panel-light.png" width="320" alt="Mahzen panel, light theme">
  &nbsp;&nbsp;
  <img src="docs/images/en-panel-dark.png" width="320" alt="Mahzen panel, dark theme">
</p>

## Why Mahzen?

- **No Docker Desktop needed.** Mahzen works with whatever engine you already use: Colima, OrbStack, Docker Desktop, Rancher Desktop or plain Docker on Linux. It looks for a socket that answers, not for a particular app.
- **Small and quick.** It is a native app of about 8 MB built with Tauri, not a browser bundle. It sits in the menu bar and opens in an instant with a click or **⌥⌘D**.
- **Built around compose.** Containers are grouped by compose project. You can start, restart or stop a whole project with one click and see at a glance how many of its containers run.
- **The details you look up every day.** Ports with a link that opens in the browser, Traefik domains, network and IP, the compose file, the `docker exec` command, and live CPU and memory use.
- **Logs from a whole project in one window.** Lines from every service are merged in time order and colored by service, with regex search and a level filter.
- **A shell in your own terminal.** Exec opens Terminal, iTerm2, Ghostty, Warp, Windows Terminal, gnome-terminal, konsole or kitty, whichever you choose.
- **Disk clean-up you can trust.** Unused and dangling images are marked, images in use are never deleted, and before a clean-up you see how many images go and how much space you get back.
- **Tells you when something breaks.** You can get a notification when a container stops on its own with an error.

## Contents

- [Install](#install)
- [First run](#first-run)
- [Using Mahzen](#using-mahzen)
- [Settings](#settings)
- [How the engine is found](#how-the-engine-is-found)
- [Troubleshooting](#troubleshooting)
- [Uninstall](#uninstall)
- [Development](#development)
- [Making a release](#making-a-release)

## Install

Download the files from the [latest release](https://github.com/crazymesut/mahzen/releases/latest). `SHA256SUMS.txt` next to them lets you check a download with `shasum -a 256 -c SHA256SUMS.txt` (macOS) or `sha256sum -c SHA256SUMS.txt` (Linux).

### macOS (11 Big Sur or later)

The same app runs on Apple silicon and Intel Macs. Mahzen is not notarized by Apple, so the easiest way to install it is Homebrew: it opens without any warning.

#### With Homebrew (recommended)

```sh
# Add the Mahzen tap and install the app
brew tap crazymesut/mahzen https://github.com/crazymesut/mahzen
brew install --cask crazymesut/mahzen/mahzen

# Start it
open -a Mahzen
```

Homebrew installs the app only if the download matches the SHA256 checksum in the cask, which each release updates. It then clears the download flag for you, so macOS does not ask anything on the first launch.

#### By hand

1. Download `Mahzen-macos.zip` and `SHA256SUMS.txt` from the [latest release](https://github.com/crazymesut/mahzen/releases/latest).
2. Check the zip with `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`. It should print `Mahzen-macos.zip: OK`.
3. Open the zip and move `Mahzen.app` to the Applications folder.
4. Allow it once with **Open Anyway**, as described below.

#### Opening it the first time ("Open Anyway")

An app downloaded by hand that is not notarized is blocked on its first launch. You only need to allow it once; Mahzen's own updates do not ask again.

1. Double-click `Mahzen.app`. macOS says it could not verify that Mahzen is free of malware. Click **Done** (**OK** on older versions). Do not move it to the Bin.
2. Open **System Settings › Privacy & Security** and scroll down to **Security**. It says Mahzen was blocked. Click **Open Anyway**.
3. Confirm with your password or Touch ID, then click **Open Anyway** once more.

On macOS 14 Sonoma and earlier, you can also right-click (or Control-click) `Mahzen.app`, choose **Open**, then **Open** again in the dialog. macOS 15 Sequoia removed this shortcut; use the steps above.

There is no need to turn Gatekeeper off (`spctl --master-disable`).

#### If it still does not open

If macOS says Mahzen "is damaged and can't be opened", or the app quits as soon as it starts, **Open Anyway** does not help. Run these commands instead:

```sh
# Quit Mahzen if it is running, and give it a moment to close
osascript -e 'quit app "Mahzen"'; sleep 3

# Clear the download flags and sign the app again on this Mac
xattr -cr /Applications/Mahzen.app
codesign --force --deep --sign - /Applications/Mahzen.app

# Check: prints "valid on disk" and "satisfies its Designated Requirement"
codesign --verify --deep --strict --verbose=1 /Applications/Mahzen.app

open -a Mahzen
```

If `xattr` answers `Operation not permitted`, macOS is still checking the app after its first launch: wait a few seconds and run it again.

#### After installing

To see which version is installed:

```sh
mdls -name kMDItemVersion /Applications/Mahzen.app
```

Mahzen has no Dock icon. Look for the cube in the menu bar, or press **⌘⌥D**. It updates itself: when a new release is out, it shows a notification and an **Update** button at the top of the panel, so there is no need for `brew upgrade`.

### Windows (10 or 11)

Download the `.exe` installer (or the `.msi`) and run it. Mahzen works with Docker Desktop or Rancher Desktop, through the `//./pipe/docker_engine` pipe. The panel shortcut is **Ctrl+Alt+D**.

### Linux

Download the package for your system:

| System | Package | Install |
| --- | --- | --- |
| Debian, Ubuntu | `.deb` | `sudo apt install ./Mahzen_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Mahzen-*.rpm` |
| openSUSE | `.rpm` | `sudo zypper install --allow-unsigned-rpm ./Mahzen-*.rpm` |
| Any | `.AppImage` | `chmod +x Mahzen_*.AppImage && ./Mahzen_*.AppImage` |

- On Linux, clicking the tray icon does not open the panel. Open it from the icon's menu (**Open panel**) or with **Ctrl+Alt+D**.
- GNOME hides tray icons by default. Install the [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/) extension. Ubuntu ships with it already.
- When Docker runs as a system service, starting or stopping it asks for your password (`pkexec systemctl`).
- The `.deb` and `.rpm` packages pull in what they need (WebKitGTK, GTK and the tray library); there is nothing else to install. The AppImage carries WebKitGTK and GTK itself and takes the graphics and font libraries (X11, Wayland, OpenGL, fontconfig) from the system, which every desktop has. It does not need `libfuse2`, but it does need the `fusermount` command. Most desktops have it; if the AppImage stops with `No suitable fusermount binary found`, install FUSE 3 or run it without FUSE:

  ```sh
  sudo apt install fuse3        # Debian, Ubuntu
  sudo dnf install fuse3        # Fedora
  sudo zypper install fuse3     # openSUSE

  # or, without FUSE:
  ./Mahzen_*.AppImage --appimage-extract-and-run
  ```

## First run

1. Start Mahzen. The cube appears in the menu bar (the tray on Windows and Linux).
2. Click it, or press **⌥⌘D** (**Ctrl+Alt+D** on Windows and Linux).
3. If your engine already runs, the card at the top shows **Running**, the engine version and the socket in use, and your containers are listed below.
4. If the engine is off, turn on the switch. Mahzen runs the start command of your provider, for example `colima start`. The switch shows a waiting state until the engine answers.

<p align="center">
  <img src="docs/images/en-engine-off.png" width="320" alt="Engine off">
</p>

To close the panel, press **Esc**, click **Close**, or click anywhere else. **Quit** asks before it closes the app.

## Using Mahzen

### Containers

- Containers are grouped by compose project; containers outside compose are under **Standalone**. The badge next to a group shows running/total.
- **Running** shows only running containers, **All** shows every container. Each launch starts with **Running** and all groups collapsed.
- The search box matches container names, images and port numbers (`5432` or `:5432`). Groups with a match open by themselves.
- Group buttons start, restart or stop the whole project. Row buttons open logs, open a shell, and start or stop one container.
- **Stop all** in the footer stops every running container after asking.
- Port chips open `localhost:<port>` in the browser. Ports that do not speak HTTP (databases, Redis and the like) copy the address instead.

### Container details

Click a container's name to open its details.

<p align="center">
  <img src="docs/images/en-detail.png" width="360" alt="Container details">
</p>

- How long it has been running, and **Logs**, **Exec**, **Restart** and **Stop** buttons.
- The `docker exec` command, ready to copy.
- Ports and addresses, with buttons to open and copy them. Domains from Traefik labels are listed too, with `https` when the router uses TLS.
- CPU and memory use, updated live. Stats flow only while the details are open.
- Networks with their IP addresses, and the compose file of the project.

### Logs

**Logs** opens a separate window with the last 500 lines and then follows new ones as they come. For a container in a compose project, the window shows the whole project with one tab per service, and starts on the container you picked.

<p align="center">
  <img src="docs/images/en-logs.png" width="640" alt="Log window">
</p>

- **All** shows every service in one time-ordered stream, each with its own color.
- The search box takes a regular expression; **Warning** and **Error** filter by level.
- **Clear** empties the window, **Copy** copies the lines on screen, **Save to file** writes them to a file.
- **Timestamps** shows or hides the time, **Follow** keeps the newest line in view.
- The stream stops when you close the window.

### Exec (shell)

**Exec** opens a shell in the container, in the terminal you chose in Settings. With the **Auto** shell it starts `bash` and falls back to `sh` when the image has no bash. The button is disabled, with the reason in its tooltip, when the container is not running. Exec needs the `docker` command-line tool on your machine.

### Images

<p align="center">
  <img src="docs/images/en-images.png" width="360" alt="Images grouped by compose project">
</p>

- Images are grouped by the compose project of the containers that use them, then **Standalone** and **Unused**. An image used by several projects is listed under each of them, marked **in 2 projects**.
- The header shows the number of images and their total size, each image counted once.
- **unused** means no container uses the image; **dangling** means it has no tag left (an old build or pull).
- The bin icon deletes an image after asking. Images that containers still use are not deleted.
- **Clean up unused** shows how many images it will remove and how much space it frees, then removes every unused image after you confirm.

## Settings

Open Settings with the sliders button in the panel header.

<p align="center">
  <img src="docs/images/en-settings.png" width="640" alt="Settings window">
</p>

- **Language:** System (default), English or Türkçe.
- **Launch at login**, **Show running count on the icon** and **Notify when a container crashes** (a crash is a container that stops with an error code without anyone asking it to).
- **Panel shortcut:** click and press the keys you want. Backspace removes the shortcut, Esc cancels.
- **Terminal (exec)** and **Shell:** where exec opens and which shell it starts.
- **Docker Engine:** every known socket with its state. Pick the provider the switch controls; click the selected one again to go back to automatic. Its start and stop commands fill in by themselves and you can replace them with your own.

Settings are saved as `settings.json` in the app data folder (`~/Library/Application Support/net.mesutkurt.mahzen` on macOS).

## How the engine is found

Mahzen does not check which engine is installed. It tries these addresses in order and uses the first one that answers, checking again every 3 seconds:

1. `DOCKER_HOST`
2. `~/.colima/default/docker.sock`
3. `~/.orbstack/run/docker.sock`
4. `~/.docker/run/docker.sock`
5. `/var/run/docker.sock`

Windows uses `npipe:////./pipe/docker_engine`. Linux also tries `$XDG_RUNTIME_DIR/docker.sock` and `~/.docker/desktop/docker.sock`.

Default start and stop commands:

| Provider | Start | Stop |
| --- | --- | --- |
| Colima | `colima start` | `colima stop` |
| OrbStack | `orbctl start` | `orbctl stop` |
| Docker Desktop (macOS) | `open -a Docker` | quits Docker Desktop |
| Docker Desktop (Windows) | starts Docker Desktop | `docker desktop stop` |
| Rancher Desktop (Windows) | `rdctl start` | `rdctl shutdown` |
| Docker service (Linux) | `pkexec systemctl start docker` | `pkexec systemctl stop docker docker.socket` |
| Docker Desktop (Linux) | `systemctl --user start docker-desktop` | `systemctl --user stop docker-desktop` |

## Troubleshooting

- **"Off · no provider found"**: no socket answers and no known provider is installed. Start your engine yourself, or set its commands in Settings › Docker Engine.
- **The engine runs but Mahzen does not see it**: set `DOCKER_HOST` to its address, or check that the socket is one of the addresses above.
- **"Mahzen is damaged and can't be opened"** (macOS): the quarantine flag is still on. Run the commands under [If it still does not open](#if-it-still-does-not-open).
- **Exec does nothing**: install the `docker` command-line tool and check that the terminal chosen in Settings is installed.
- **No icon on Linux**: see the GNOME note under [Linux](#linux).

## Uninstall

- Homebrew: `brew uninstall --cask mahzen` (add `--zap` to remove settings too), then `brew untap crazymesut/mahzen`.
- macOS by hand: quit Mahzen, delete `Mahzen.app`, and optionally `~/Library/Application Support/net.mesutkurt.mahzen`.
- Windows: Settings › Apps › Mahzen › Uninstall.
- Linux: `sudo apt remove mahzen`, `sudo dnf remove mahzen` or `sudo zypper remove mahzen`, or delete the AppImage.

## Development

You need Rust (stable), Node 22 and pnpm 10. On Linux, also the [system libraries for Tauri](https://v2.tauri.app/start/prerequisites/#linux).

```sh
pnpm install
pnpm tauri dev      # run the app in development mode
pnpm check          # Svelte and TypeScript checks
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
```

To see the interface in a browser with sample data, without Tauri, run `pnpm dev` and open `http://localhost:1420/`. Add `?lang=en` or `?lang=tr`, `?engine=off`, `?view=settings` or `?view=logs`.

Project layout:

- `src-tauri/src/`: the Rust core (engine, containers, images, logs, exec, settings).
- `src-tauri/src/platform/`: everything specific to macOS, Windows and Linux.
- `src/`: the Svelte interface, one view per window (panel, logs, settings).
- `src/locales/`: translations. To add a language, copy `en.json` and register it in `src/lib/i18n.svelte.ts` and `src-tauri/src/i18n.rs`.

## Making a release

Pushing a tag that starts with `v` makes GitHub Actions build on all three systems. It then uploads `Mahzen-macos.zip`, the Windows and Linux packages and `SHA256SUMS.txt` to a new release.

```sh
git tag v0.1.0
git push origin v0.1.0
```

The version comes from the tag, so `tauri.conf.json` does not need to change for a release.

## License

[MIT](LICENSE)
