# راهنمای ساخت، تست و انتشار خودکار (BUILD.md)

ساخت بسته‌های انتشار **OpenDub Video Studio** برای معماری `x86_64` به‌صورت کامل و خودکار روی **GitHub Actions** انجام می‌شود تا نیازی به کامپایل دستی روی سیستم شخصی نداشته باشید.

---

## ۱. ساختار Workflow در GitHub Actions

پرونده تنظیمات Workflow در مسیر زیر قرار دارد:

```text
.github/workflows/build.yml
```

این Workflow دارای ۵ Job است:
1. **`verify`**: نصب Rust stable، کش Cargo، نصب GTK4 و FFmpeg، و اجرای اجباری:
   - `cargo fmt --all -- --check`
   - `cargo check --workspace --all-targets`
   - `cargo test --workspace -- --nocapture`
   - `cargo build --release --workspace`
   - اعتبارسنجی `.desktop` و `.metainfo.xml`
2. **`build-deb`** (وابسته به `verify`): تولید بسته `opendub-video-studio_<version>_amd64.deb` و آزمایش واقعی نصب، اجرا و حذف داخل کانتینرهای `ubuntu:22.04` و `ubuntu:24.04`.
3. **`build-rpm`** (وابسته به `verify`): تولید بسته `opendub-video-studio-<version>.x86_64.rpm` و آزمایش واقعی نصب، اجرا و حذف داخل کانتینر `fedora:41`.
4. **`build-appimage`** (وابسته به `verify`): دریافت باینری استاتیک `ffmpeg` و `ffprobe`، اجرای ممیزی خودکار مجوزها (`audit-ffmpeg-licenses.sh`)، ساخت `OpenDub-Video-Studio-<version>-x86_64.AppImage` با `linuxdeploy` + `linuxdeploy-plugin-gtk` (GTK4) و آزمایش اجرای مستقل آن داخل `ubuntu:24.04` و `fedora:41` بدون نیاز به FFmpeg سیستم.
5. **`release`** (فقط در زمان Push تگ `v*` و تنها در صورت موفقیت هر چهار Job بالا): بررسی سلامت، تولید `SHA256SUMS.txt` و انتشار رسمی فایل‌ها در **GitHub Releases**.

---

## ۲. نحوه اجرای خودکار Build

Workflow در سه حالت به‌طور خودکار آغاز می‌شود:
- **Push روی شاخه `main`**
- **ایجاد یا به‌روزرسانی Pull Request**
- **Push کردن یک Git Tag با پیشوند `v`** (مانند `v1.0.0`)

همچنین با Push کد جدید به شاخه `main`، تست‌ها و هر سه بسته به‌صورت خودکار ساخته می‌شوند.

---

## ۳. نحوه دریافت خروجی‌ها (Artifacts) در Pushهای عادی

در Pushهای معمولی یا Pull Request (بدون تگ `v*`)، فایل‌های خروجی به‌عنوان **GitHub Actions Artifacts** ذخیره می‌شوند و Release عمومی ساخته نمی‌شود:

1. در صفحه مخزن GitHub وارد تب **Actions** شوید.
2. آخرین اجرای موفق Workflow با نام **OpenDub Video Studio Build & Release** را باز کنید.
3. در پایین صفحه و در بخش **Artifacts** می‌توانید بسته‌ها را دانلود کنید:
   - `opendub-deb-x86_64` → شامل `opendub-video-studio_<version>_amd64.deb`
   - `opendub-rpm-x86_64` → شامل `opendub-video-studio-<version>.x86_64.rpm`
   - `opendub-appimage-x86_64` → شامل `OpenDub-Video-Studio-<version>-x86_64.AppImage`

---

## ۴. نحوه ایجاد Tag و انتشار نسخه جدید (Release)

هنگامی که آماده انتشار یک نسخه رسمی هستید، ابتدا نسخه را در `Cargo.toml` به‌روزرسانی کنید (یا Tag هم‌نام ایجاد کنید):

```bash
git checkout main
git pull
# در صورت تغییر نسخه در Cargo.toml، تغییرات را commit کنید
git tag -a v1.0.0 -m "Release OpenDub Video Studio v1.0.0"
git push origin main --tags
```

پس از Push تگ `v1.0.0`:
1. ابتدا تست‌ها و هر سه Job بسته‌بندی اجرا و اعتبارسنجی می‌شوند.
2. تنها در صورتی که همه Jobها موفق شوند، Job `release` اجرا شده و فایل‌های زیر را با نام‌گذاری استاندارد به همراه `SHA256SUMS.txt` در صفحه **Releases** مخزن منتشر می‌کند:
   - `opendub-video-studio_1.0.0_amd64.deb`
   - `opendub-video-studio-1.0.0.x86_64.rpm`
   - `OpenDub-Video-Studio-1.0.0-x86_64.AppImage`
3. اگر حتی یکی از تست‌ها یا بسته‌ها خطا بدهد، Release ناقص به‌هیچ‌وجه ساخته نخواهد شد.

---

## ۵. نحوه مشاهده خطاهای GitHub Actions

1. وارد تب **Actions** در مخزن شوید.
2. روی اجرای ناموفق (دارای علامت قرمز `✕`) کلیک کنید.
3. روی Job خطادار (`verify`، `build-deb`، `build-rpm` یا `build-appimage`) کلیک کنید.
4. مرحله دارای خطا را باز کنید تا گزارش کامل کامپایل، خروجی `cargo test`، خطاهای `rpmbuild`/`dpkg-deb` یا لاگ تست کانتینرها را ببینید.

---

## ۶. ساخت محلی (در صورت نیاز توسعه‌دهندگان)

برای تست یا ساخت محلی بدون GitHub Actions روی Ubuntu/Linux Mint:

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libgtk-4-dev ffmpeg desktop-file-utils rpm patchelf squashfs-tools

cargo fmt --all -- --check
cargo test --workspace
cargo build --release --workspace

./packaging/scripts/build-deb.sh 0.1.0
./packaging/scripts/build-rpm.sh 0.1.0
./packaging/scripts/build-appimage.sh 0.1.0
```

---

## ۷. نحوه اضافه کردن معماری‌های جدید در آینده (مانند `aarch64` / ARM64)

در حال حاضر ساخت برای `x86_64` تنظیم شده است. برای افزودن `aarch64` در آینده:
1. در `.github/workflows/build.yml` می‌توانید `strategy.matrix` با دو runner تعریف کنید:
   - `ubuntu-22.04` (برای `x86_64`)
   - `ubuntu-22.04-arm` یا کانتینر QEMU/cross-compilation (برای `aarch64`)
2. در `packaging/scripts/build-deb.sh` مقدار `ARCH` را متناسب با `arm64` تنظیم کنید.
3. در `packaging/rpm/opendub-video-studio.spec` مقدار `BuildArch` و مسیر خروجی `build-rpm.sh` را برای `aarch64` پارامتریک کنید.
4. در `packaging/scripts/build-appimage.sh` باینری‌های `linuxdeploy-aarch64.AppImage` و `ffmpeg-*-linuxarm64-gpl.tar.xz` را برای معماری هدف انتخاب کنید.
