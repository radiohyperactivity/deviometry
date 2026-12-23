# Building Deviometry

This explains how to build a standalone program for Windows, Linux and macOS. The RTL-SDR driver is
compiled in, so the result is a single file with no RTL-SDR library to install.

Build on the system you are building for: Windows on Windows, Linux on Linux, macOS on macOS.

| Platform | Program file | Build tested |
|---|---|---|
| Windows | `target\release\deviometry.exe` | Yes, on Windows 11 (x64) |
| Linux | `target/release/deviometry` | Yes, on Ubuntu 24.04 (x86-64), without a dongle |
| Raspberry Pi | `target/release/deviometry` | Only on GitHub (ARM64). The program built there is tested on a Raspberry Pi 4 |
| macOS | `target/release/deviometry` | Only on GitHub. The program built there is tested on a Mac |

The first build downloads the Rust libraries, so it needs an internet connection. It takes about
one to five minutes; later builds are quicker.

The build needs Rust 1.96 or later. To update an existing installation, run `rustup update`.

## Windows

1. Install the [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) and select
   **Desktop development with C++**. Any edition of Visual Studio with that option works too.
2. Install [Rust](https://rustup.rs/) with the default options, then open a new terminal.
3. In the project folder, run:

   ```powershell
   cargo build --release --locked
   ```

The program runs on other Windows PCs without the Visual C++ Redistributable, because
`.cargo/config.toml` builds Microsoft's C runtime into it. Each user still has to install the
dongle's USB driver once: see [Windows in the README](README.md#windows).

The program and its installer are not signed, so Windows may show a SmartScreen warning when
someone downloads and opens them.

To make the installer as well, install [Inno Setup 6](https://jrsoftware.org/isinfo.php), copy
`target\release\deviometry.exe` to a `dist` folder in the project, and run, with the version from
`Cargo.toml`:

```powershell
cargo run -p gui --example windows-icon -- dist\deviometry.ico
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DVersion=0.1.0 /DNumericVersion=0.1.0 tools\windows-installer.iss
```

It writes `dist\deviometry-windows-x64-setup.exe`. The installer is described in
[windows-installer.iss](tools/windows-installer.iss), whose `AppGuid` is how Windows recognises
the app when updating it. Don't change that once people have installed the app.

## Linux

These steps also work on a Raspberry Pi with 64-bit Raspberry Pi OS. Building there can take much
longer.

1. Install a C compiler. On Debian and Ubuntu:

   ```bash
   sudo apt install build-essential curl
   ```

2. Install Rust, then open a new terminal:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

3. In the project folder, run:

   ```bash
   cargo build --release --locked
   ```

**Build on the oldest distribution you want to support.** The program needs the same or a newer
version of the system's C library (glibc) than the computer it was built on. Built on Ubuntu 24.04,
it needs glibc 2.39.

**What users need:**

- Permission to use the dongle: see [Linux in the README](README.md#linux). Include the file
  `rtlsdr/vendor/rtl-sdr-blog/rtl-sdr.rules` with the program, since those steps use it.
- The usual desktop graphics libraries, which most desktop systems already have. On X11 the program
  also needs `libxkbcommon-x11`, and stops at startup without it. On Debian and Ubuntu:

  ```bash
  sudo apt install libxkbcommon-x11-0
  ```

To pack the program as on GitHub, run `python3 tools/linux_package.py target/release/deviometry
deviometry-linux-x64` on Debian or Ubuntu. It makes a `.deb` package and a `.tar.gz` file in
`dist`, both with the menu entry and icons. The package also installs the dongle's permission rules
and keeps the TV receiver driver off the dongle, and lists the libraries it needs, so `apt` installs
them. The files it adds, other than the program and icons, are in
[packaging/linux](packaging/linux).

The desktop finds the menu entry and icon by the app's ID, `com.radiohyperactivity.deviometry`,
set in [main.rs](gui/src/main.rs). Under Wayland, that is the only way a window gets its icon.
Don't change the ID once people have installed the app.

## macOS

These steps have not been tested on a Mac yet. The build on GitHub follows them, and it works.

1. Install Apple's command line tools:

   ```bash
   xcode-select --install
   ```

2. Install Rust, then open a new terminal:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

3. In the project folder, run:

   ```bash
   cargo build --release --locked
   ```

This builds for the type of Mac you are using. For one file that runs on both Apple silicon and
Intel Macs, build both versions and join them:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin
lipo -create -output deviometry \
  target/aarch64-apple-darwin/release/deviometry \
  target/x86_64-apple-darwin/release/deviometry
```

The result is a plain program file, so opening it from Finder also opens a Terminal window. To put
it together as `Deviometry.app`, with its icon and the documents beside it, run:

```bash
python3 tools/macos_app.py deviometry dist/dmg
```

An app that is not signed with a Developer ID certificate and notarized by Apple is blocked after a
download, until the user allows it in **System Settings > Privacy & Security**. The releases built
on GitHub are signed and notarized: see [Signing the macOS app](#signing-the-macos-app).

## Checking the build

Run the tests:

```bash
cargo test --workspace --locked
```

With a dongle plugged in and no other program using it, also run the live test. It only receives:

```bash
cargo test -p sources --locked -- --ignored --nocapture
```

Then start the program, select the dongle and press **Start**. The status should change to
**No signal**, or to **Measuring** when a transmitter is on.

## Automatic builds on GitHub

When the project is on GitHub, [build.yml](.github/workflows/build.yml) tests it and builds all four
programs on GitHub's own computers. It runs only when asked: open the **Actions** tab, choose
**Build** and click **Run workflow**. The packages are at the bottom of the run's page. Pushing a
version tag also runs it, as described below.

Compiled libraries are kept between runs to make them quicker, but GitHub deletes them after a week
without use. A release is always built from scratch.

To prepare a release:

1. Set the new `version` in `Cargo.toml`, such as `0.2.0`, or `0.2.0-beta.1` for a test version.
   Run `cargo build` to update `Cargo.lock`, and commit both.
2. Tag that commit with the same version and push the tag, for example:

   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```

3. When the run has finished, open **Releases** on GitHub, check the draft and publish it. A
   version with a label, such as `0.2.0-beta.1`, is already marked as a pre-release. GitHub adds
   the matching source code by itself.

| Package | Runs on |
|---|---|
| `deviometry-windows-x64-setup.exe` | 64-bit Windows 10 or later: the installer |
| `deviometry-windows-x64.zip` | 64-bit Windows: the same program, without installing |
| `deviometry-linux-x64.deb` | Ubuntu 22.04, Debian 12, Linux Mint 21 or later (x86-64): the package |
| `deviometry-linux-x64.tar.gz` | 64-bit Linux (x86-64) with glibc 2.35 or later, without installing |
| `deviometry-linux-arm64.deb` | Raspberry Pi with 64-bit Raspberry Pi OS (Bookworm or later): the package |
| `deviometry-linux-arm64.tar.gz` | Raspberry Pi and other 64-bit ARM Linux, without installing |
| `deviometry-macos-universal.dmg` | Apple silicon and Intel Macs, macOS 11 or later |

The workflow uses a fixed Rust version, set at the top of the file.

### Signing the macOS app

For a release, the Mac app is signed with a Developer ID certificate and sent to Apple for
notarization, so it opens without warnings. Builds started by hand are not signed this way. This
needs an Apple Developer Program membership, and five secrets in the GitHub repository, under
**Settings > Secrets and variables > Actions**:

| Secret | What it holds |
|---|---|
| `MACOS_CERTIFICATE` | The Developer ID Application certificate with its private key, exported as a `.p12` file and then turned into text with `base64` |
| `MACOS_CERTIFICATE_PASSWORD` | The password chosen when exporting the `.p12` file |
| `APPLE_API_KEY` | The whole text of an App Store Connect API key file (`AuthKey_....p8`), with the Developer role |
| `APPLE_API_KEY_ID` | The key's Key ID |
| `APPLE_API_ISSUER` | The Issuer ID shown above the list of keys |

To turn the `.p12` file into text, run `base64 -i certificate.p12 | pbcopy` on a Mac, which copies
it, or `certutil -encode certificate.p12 certificate.txt` on Windows. With `certutil`, leave out the
first and last lines of the text file. Delete the text file afterwards, since it holds the private
key.

The signature shows the name registered with Apple. A release stops with an error if any of the
secrets is missing, rather than publishing an unsigned app.

The app is recognised by macOS as `com.radiohyperactivity.deviometry`, set in
[macos_app.py](tools/macos_app.py). Don't change that once people have installed the app.

## Distributing the program

The program is licensed under the GNU GPL, version 3. When you give someone the program file:

- Include [LICENSE](LICENSE), [THIRD-PARTY.md](THIRD-PARTY.md) and the [licences](licences) folder.
- Give them access to the complete source code for exactly that version, including the
  `rtlsdr/vendor` folder and `Cargo.lock`. A download link next to the program is enough.
- If you changed any libraries or updated Rust, collect the licence texts again first. This needs
  Python 3:

  ```bash
  python tools/licences.py
  ```
