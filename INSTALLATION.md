# راهنمای نصب (INSTALLATION.md)

## ۱. حداقل پیش‌نیازهای سیستم (معماری `x86_64`)

- **توزیع لینوکس**: Ubuntu 22.04+، Linux Mint 21+، Debian 12+، Fedora 39+ یا سایر توزیع‌های مدرن لینوکس (`glibc >= 2.35`)
- **ابزارهای رسانه**:
  - در بسته‌های `DEB` و `RPM`، برنامه از `FFmpeg` و `FFprobe` سیستم استفاده می‌کند (به‌صورت خودکار نصب می‌شوند).
  - در بسته `AppImage`، `ffmpeg` و `ffprobe` به‌صورت داخلی همراه برنامه قرار دارند و نیازی به نصب پیش‌نیاز نیست.

---

## ۲. نصب بسته Debian / Ubuntu / Linux Mint (`.deb`)

```bash
sudo apt update
sudo apt install ./opendub-video-studio_0.1.0_amd64.deb
```

در صورت نیاز به حذف استاندارد:

```bash
sudo apt remove opendub-video-studio
```

---

## ۳. نصب بسته Fedora / RHEL (`.rpm`)

```bash
sudo dnf install ./opendub-video-studio-0.1.0.x86_64.rpm
```

> **نکته برای کاربران Fedora**: به صورت پیش‌فرض فدورا بسته `ffmpeg-free` را ارائه می‌دهد که ممکن است فاقد کدگذار `libx264`/`libx265` باشد (در این حالت برنامه از کدک‌های موجود مانند VP9/AV1 استفاده می‌کند یا با نصب `ffmpeg` از مخزن **RPMFusion Free** تمام کدک‌ها فعال می‌شوند).

در صورت نیاز به حذف استاندارد:

```bash
sudo dnf remove opendub-video-studio
```

---

## ۴. اجرای بسته مستقل AppImage (`.AppImage`)

نیاز به نصب ندارد و روی تمام توزیع‌های سازگار اجرا می‌شود:

```bash
chmod +x OpenDub-Video-Studio-0.1.0-x86_64.AppImage
./OpenDub-Video-Studio-0.1.0-x86_64.AppImage
```

در صورت عدم نصب FUSE نسخه ۲ روی برخی توزیع‌های جدید:

```bash
./OpenDub-Video-Studio-0.1.0-x86_64.AppImage --appimage-extract-and-run
```

---

## ۵. استفاده از ابزار خط فرمان (CLI)

پس از نصب DEB یا RPM، علاوه بر برنامه گرافیکی `opendub-studio`، ابزار خط فرمان `opendub-cli` نیز در دسترس است:

```bash
opendub-cli --help
opendub-cli probe input.mp4
```
