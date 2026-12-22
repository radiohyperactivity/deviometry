# Deviometry

<img src="docs/icon.png" alt="The Deviometry icon: a white wave between two dashed lines on orange">

Measures the FM deviation of two-way and amateur radio transmitters using an RTL-SDR dongle.

It was created primarily for setting the transmit (TX) audio level for FM-based digital modes, such as
APRS, packet radio and VardeFM.

**Deviometry is not a scientific instrument.** It has not been compared with a calibrated deviation
meter, so use its readings as a guide for adjustment, not as certified measurements.

## Screenshots

### Setup

<img src="docs/setup.png" alt="The setup view: choosing the dongle and the frequency, 145.9 MHz, before pressing Start">

### Measuring

<img src="docs/measuring.png" alt="Measuring a transmitter on 145.9 MHz: peaks of 4.12 and 4.04 kHz, held peaks of 4.82 and 4.83 kHz, SNR 35 dB, and the deviation trace">

### More readings

<img src="docs/more.png" alt="The More view while measuring: 99.9% peaks, voice peaks, average peak, noise, carrier offset and CTCSS deviation">

## How it measures

[MEASUREMENT.md](MEASUREMENT.md) explains what each reading means, how it is made and how accurate it
is.

## Supported hardware

| Dongle | Tuner chip |
|---|---|
| [RTL-SDR Blog V3](#rtl-sdr-blog-v3) | R820T / R860 |
| [RTL-SDR Blog V4](#rtl-sdr-blog-v4) | R828D |
| [RTL-SDR Blog V4L](#rtl-sdr-blog-v4l) (Lite) | R828S |

The app has the RTL-SDR Blog driver built in, in a version that supports all three. There is no
driver library to download, and any other RTL-SDR software you have keeps its own copy.

It runs on Windows, Linux and macOS, and on a Raspberry Pi with 64-bit Raspberry Pi OS. The Raspberry
Pi version has not been tried on a Pi yet. A Pi 4 or 5 is likely to be needed for live measurement.

### Before you connect a transmitter

- **Never connect a transmitter directly to the dongle.** Transmit into a dummy load and pick up
  the signal with a small antenna nearby, or use an attenuator rated for the transmitter's power.
  Start with more attenuation than you think you need.
- **Watch the bias tee in other software.** All three dongles can put 4.5 V DC on the antenna
  connector. This app always switches it off, even if the dongle's memory is set to force it on.
  Other software may not.

### Installing the requirements

Find your dongle below, then follow the steps for your operating system. You need to do this once
per computer. If the dongle already works in other SDR software, you can probably skip it.

#### RTL-SDR Blog V3

- **Install:** [Windows](#windows), [Linux](#linux) or [macOS](#macos).
- Below 24 MHz the V3 receives in a different way (direct sampling). The app switches to it
  automatically, but the gain then has no effect.

#### RTL-SDR Blog V4

- **Install:** [Windows](#windows), [Linux](#linux) or [macOS](#macos).
- The dongle should be listed in the app as **Blog V4**.

#### RTL-SDR Blog V4L

- **Install:** [Windows](#windows), [Linux](#linux) or [macOS](#macos).
- The dongle should be listed in the app as **Blog V4L**.

The V4 and V4L are recognised by the name stored in the dongle. If that name has been changed,
they will not tune correctly.

### Windows

Windows needs the WinUSB driver for the dongle. You may have to repeat this for each dongle, and
for each USB port you use.

1. Plug in the dongle and wait a few seconds.
2. Download [Zadig](https://zadig.akeo.ie/) and run it.
3. Select **Options > List All Devices**.
4. In the list, choose **Bulk-In, Interface (Interface 0)**. It may instead be called
   `RTL2832U`, `RTL2832UHIDIR` or `Blog V4`. If it isn't there, clear
   **Options > Ignore Hubs or Composite Parents**.
5. Check that the USB ID is **0BDA 2838 00**. **Don't continue with any other device:** you would
   replace the driver of, for example, your keyboard.
6. Make sure **WinUSB** is shown to the right of the arrow, then click **Replace Driver** (or
   **Install Driver**).

If Windows reports the WinUSB driver as incompatible, the cause may be Memory Integrity (in
**Windows Security > Device security > Core isolation details**). The RTL-SDR Blog guide advises
turning it off. That is a Windows security feature, so weigh this up before you do.

To install the app, download `deviometry-windows-x64-setup.exe` from the release and run it. It
installs for your user only, without administrator rights, and adds Deviometry to the Start menu.
Remove it again under **Settings > Apps**. The installer is not signed, so Windows may say
**Windows protected your PC**: click **More info**, then **Run anyway**. If you would rather not
install anything, the zip file holds the same program: unpack it and run `deviometry.exe`.

### Linux

These steps are also for the Raspberry Pi.

**Debian, Ubuntu, Linux Mint and Raspberry Pi OS:** download the `.deb` file from the release,
`deviometry-linux-x64.deb` for a PC or `deviometry-linux-arm64.deb` for a Raspberry Pi, and install
it from the folder you saved it in:

```bash
sudo apt install ./deviometry-linux-x64.deb
```

The package also sets up the dongle: it gives the logged-in user access to it, and keeps Linux from
using it as a TV receiver. Unplug the dongle and plug it in again afterwards. If the app still can't
open it, restart the computer. Deviometry is then in the applications menu. Remove it with
`sudo apt remove deviometry`.

**Other distributions:** unpack the `.tar.gz` file and, in the folder it makes, copy the program
and its menu entry and icons into your home folder:

```bash
mkdir -p ~/.local/bin ~/.local/share
cp deviometry ~/.local/bin/
cp -r share/. ~/.local/share/
```

Linux needs permission rules for the dongle, and must not use it as a TV receiver. In the same
folder, run:

```bash
sudo cp rtlsdr/vendor/rtl-sdr-blog/rtl-sdr.rules /etc/udev/rules.d/60-rtl-sdr.rules
echo 'blacklist dvb_usb_rtl28xxu' | sudo tee /etc/modprobe.d/blacklist-dvb_usb_rtl28xxu.conf
```

Restart the computer. If the app can't open the dongle, check that your user is in the `plugdev`
group, or ask your distribution how to give it access to USB devices.

### macOS

Open the disk image (`.dmg`) and drag **Deviometry** onto **Applications**. No extra driver should
be needed. The documents and licences are in a folder on the disk image.

### Sources

- [RTL-SDR Blog driver](https://github.com/rtlsdrblog/rtl-sdr-blog)
- [RTL-SDR quick start guide](https://www.rtl-sdr.com/rtl-sdr-quick-start-guide/)
- [V4 user guide](https://www.rtl-sdr.com/V4/) and [V4L user guide](https://www.rtl-sdr.com/V4L/)

## Building from source

See [BUILD.md](BUILD.md) for how to make a standalone program for Windows, Linux and macOS.

## Licence

Copyright © 2026 Claude and Bård Bjerke Johannessen

Deviometry is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License, version 3](LICENSE), as published by the Free Software Foundation.

It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the
implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the licence for details.

See [THIRD-PARTY.md](THIRD-PARTY.md) for the software it includes.
