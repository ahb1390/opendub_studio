# مجوزها و اجزای شخص ثالث (Third-Party Licenses & Audit)

نرم‌افزار **OpenDub Video Studio** تحت مجوز **GPL-3.0-or-later** منتشر می‌شود. این سند جزئیات کامل وابستگی‌ها و وضعیت مجوز هر بسته انتشاری را مستند می‌کند تا هم در بسته‌های سیستمی (`DEB` و `RPM`) و هم در بسته مستقل (`AppImage`) تمام الزامات حقوقی و متن‌باز رعایت شوند.

---

## ۱. استراتژی بسته‌های سیستمی (DEB و RPM)

در بسته‌های `.deb` (Ubuntu / Linux Mint) و `.rpm` (Fedora):
- **FFmpeg و FFprobe** به‌صورت باینری همراه بازتوزیع نمی‌شوند، بلکه به‌عنوان وابستگی استاندارد سیستم تعریف می‌شوند:
  - در DEB: `Depends: ffmpeg, libgtk-4-1 (>= 4.6.0), libglib2.0-0 (>= 2.72.0), libfontconfig1`
  - در RPM: `Requires: (ffmpeg or ffmpeg-free), gtk4 >= 4.6.0, glib2 >= 2.72.0, fontconfig`
- به‌این‌ترتیب بسته‌های DEB و RPM حجمی بسیار کم دارند، به‌روزرسانی‌های امنیتی کدک‌ها را مستقیم از مدیر بسته توزیع دریافت می‌کنند و از بازتوزیع مستقیم باینری کدک‌های پتنت‌دار اجتناب می‌کنند.

---

## ۲. بررسی و مستندسازی اجزای همراه در AppImage

بسته `AppImage` برای اجرای کاملاً مستقل روی توزیع‌های مختلف لینوکس، باینری‌های استاتیک `ffmpeg` و `ffprobe` (ساخت‌های رسمی `BtbN/FFmpeg-Builds`، شاخه `gpl` برای `linux64` با هدف `glibc >= 2.28`) و کتابخانه‌های زمان اجرای `GTK4` را در داخل بسته قرار می‌دهد.

پیش از ساخت AppImage، اسکریپت `packaging/scripts/audit-ffmpeg-licenses.sh` به‌صورت خودکار اجرا می‌شود و:
1. خروجی واقعی `ffmpeg -version` و `ffmpeg -buildconf` را از باینری استخراج و در مسیر `usr/share/licenses/opendub-video-studio/` ذخیره می‌کند.
2. نبود پرچم‌های ناسازگار و غیرآزاد (`--enable-nonfree` و `--enable-libfdk-aac`) را به‌عنوان شرط اجباری بررسی می‌کند (در صورت مشاهده، ساخت متوقف می‌شود).
3. فایل‌های `LICENSE` (متن کامل GPLv3)، `FFMPEG_UPSTREAM_LICENSE.txt`، `FFMPEG_AUDIT_REPORT.md` و `SOURCE_OFFER.txt` (ارائه کتبی کد منبع مطابق بند ۶ مجوز GPLv3) را داخل بسته قرار می‌دهد.

### فهرست اجزا و مجوزها در باینری FFmpeg همراه AppImage

| جزء / کتابخانه | نقش | مجوز | سازگاری با GPL-3.0-or-later |
|---|---|---|---|
| **FFmpeg Core** | موتور پردازش رسانه | `LGPL-2.1+` / `GPL-2.0+` / `GPL-3.0+` | سازگار (تجمع کل تحت `GPL-3.0-or-later`) |
| **libx264** | کدگذار H.264 / AVC | `GPL-2.0-or-later` | سازگار |
| **libx265** | کدگذار H.265 / HEVC | `GPL-2.0-or-later` | سازگار |
| **libass** | رندر زیرنویس ASS/SRT روی تصویر | `ISC` | سازگار (Permissive) |
| **libfribidi** | جهت‌دهی متن راست‌به‌چپ (BiDi/RTL) | `LGPL-2.1-or-later` | سازگار |
| **libharfbuzz** | شکل‌دهی حروف فارسی/عربی (Shaping) | `Old-MIT` | سازگار (Permissive) |
| **libfreetype** | موتور رندر فونت | `FTL / GPL-2.0-or-later` | سازگار |
| **libfontconfig** | کشف فونت‌های سیستم | `MIT` | سازگار (Permissive) |
| **libvpx** | کدگذار/کدگشای VP8/VP9 (WebM) | `BSD-3-Clause` | سازگار (Permissive) |
| **libopus** | کدگذار/کدگشای صوتی Opus | `BSD-3-Clause` | سازگار (Permissive) |
| **libmp3lame** | کدگذار MP3 | `LGPL-2.0-or-later` | سازگار |
| **libvorbis / libtheora** | کدک‌های آزاد صوت/تصویر | `BSD-3-Clause` | سازگار (Permissive) |
| **libsvtav1 / libdav1d / libaom** | کدک AV1 | `BSD-3-Clause-Clear` / `BSD-2-Clause` | سازگار (Permissive) |
| **libsoxr** | بازنمونه‌برداری دقیق صدا | `LGPL-2.1-or-later` | سازگار |
| **Vazirmatn Font** | فونت فارسی همراه در AppImage | `SIL Open Font License 1.1` | سازگار برای توزیع همراه |

### کتابخانه‌های GTK4 و Crateهای Rust
- **GTK 4 / GLib / Pango / GDK-Pixbuf / Cairo / Graphene**: تحت مجوز `LGPL-2.1-or-later`.
- **Crateهای Rust** (`serde`, `serde_json`, `thiserror`, `libc`, `tempfile`, `clap`, `async-channel`, `gtk4-rs`): تحت مجوزهای دوگانه استاندارد Rust (`MIT` / `Apache-2.0`) که کاملاً با `GPL-3.0-or-later` سازگارند.
