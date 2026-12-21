# Third-party software

Deviometry is licensed under the GNU General Public License, version 3 (see
[LICENSE](LICENSE)). It includes the following software, which keeps its own licence.

## Included in this repository

| Software | Version | Licence | Location |
|---|---|---|---|
| [RTL-SDR Blog driver](https://github.com/rtlsdrblog/rtl-sdr-blog) (librtlsdr) | 1.4.1 | GPL, version 2 or later ([text](rtlsdr/vendor/rtl-sdr-blog/COPYING)) | `rtlsdr/vendor/rtl-sdr-blog` |
| [libusb](https://libusb.info/) | 1.0.30 | LGPL, version 2.1 or later ([text](rtlsdr/vendor/libusb/COPYING)) | `rtlsdr/vendor/libusb` |

Authors are listed in the `AUTHORS` file in each folder. Only the files needed to build the
driver are included.

**Changes made here:**

- `librtlsdr.c` always switches the bias tee off when a dongle is opened. The original switches it
  on if a setting in the dongle's memory says so.
- `libusb/config/linux/config.h` was written for this project. The `config.h` files for Windows
  and macOS are libusb's own, moved from its `msvc` and `Xcode` folders.

## Downloaded when building

The window is drawn with [egui](https://github.com/emilk/egui) (MIT or Apache 2.0), which also
supplies the fonts (SIL Open Font License 1.1 and Ubuntu Font Licence 1.0, among others).
`Cargo.lock` lists every Rust library used, with its exact version.

The [licences](licences) folder has the full licence texts of these libraries, of the Rust standard
library, and of the two C libraries above.
