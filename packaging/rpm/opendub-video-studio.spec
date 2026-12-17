%global debug_package %{nil}

Name:           opendub-video-studio
Version:        %{pkg_version}
Release:        1%{?dist}
Summary:        Standalone Linux video dubbing sync, mixing, and subtitle studio
License:        GPL-3.0-or-later
URL:            https://github.com/opendub-studio/opendub-video-studio
BuildArch:      x86_64

Requires:       gtk4 >= 4.6.0
Requires:       glib2 >= 2.72.0
Requires:       fontconfig
Requires:       (ffmpeg or ffmpeg-free)

%description
OpenDub Video Studio is a standalone Rust and GTK4 desktop application for
combining video files with dubbed audio tracks, preserving true audio speed,
extending shorter videos with an exact pure black screen tail, mixing or
separating audio streams, and embedding soft or hardcoded Persian/RTL
and bilingual subtitles.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}%{_bindir}
mkdir -p %{buildroot}%{_datadir}/applications
mkdir -p %{buildroot}%{_datadir}/metainfo
mkdir -p %{buildroot}%{_datadir}/icons/hicolor/48x48/apps
mkdir -p %{buildroot}%{_datadir}/icons/hicolor/128x128/apps
mkdir -p %{buildroot}%{_datadir}/icons/hicolor/256x256/apps
mkdir -p %{buildroot}%{_datadir}/icons/hicolor/512x512/apps
mkdir -p %{buildroot}%{_datadir}/icons/hicolor/scalable/apps
mkdir -p %{buildroot}%{_datadir}/licenses/%{name}-%{version}
mkdir -p %{buildroot}%{_docdir}/%{name}

install -m 0755 %{src_root}/target/release/opendub-studio %{buildroot}%{_bindir}/opendub-studio
install -m 0755 %{src_root}/target/release/opendub-cli %{buildroot}%{_bindir}/opendub-cli
install -m 0644 %{src_root}/assets/opendub-video-studio.desktop %{buildroot}%{_datadir}/applications/opendub-video-studio.desktop
install -m 0644 %{src_root}/assets/io.github.opendub_studio.OpenDubVideoStudio.metainfo.xml %{buildroot}%{_datadir}/metainfo/io.github.opendub_studio.OpenDubVideoStudio.metainfo.xml

install -m 0644 %{src_root}/assets/icons/opendub-video-studio-48.png %{buildroot}%{_datadir}/icons/hicolor/48x48/apps/opendub-video-studio.png
install -m 0644 %{src_root}/assets/icons/opendub-video-studio-128.png %{buildroot}%{_datadir}/icons/hicolor/128x128/apps/opendub-video-studio.png
install -m 0644 %{src_root}/assets/icons/opendub-video-studio-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/opendub-video-studio.png
install -m 0644 %{src_root}/assets/icons/opendub-video-studio-512.png %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/opendub-video-studio.png
install -m 0644 %{src_root}/assets/icons/opendub-video-studio.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/opendub-video-studio.svg

install -m 0644 %{src_root}/LICENSE %{buildroot}%{_datadir}/licenses/%{name}-%{version}/LICENSE
if [ -f "%{src_root}/README.md" ]; then
  install -m 0644 %{src_root}/README.md %{buildroot}%{_docdir}/%{name}/README.md
fi

%post
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q %{_datadir}/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f %{_datadir}/icons/hicolor || true
fi

%postun
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q %{_datadir}/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f %{_datadir}/icons/hicolor || true
fi

%files
%license %{_datadir}/licenses/%{name}-%{version}/LICENSE
%{_bindir}/opendub-studio
%{_bindir}/opendub-cli
%{_datadir}/applications/opendub-video-studio.desktop
%{_datadir}/metainfo/io.github.opendub_studio.OpenDubVideoStudio.metainfo.xml
%{_datadir}/icons/hicolor/48x48/apps/opendub-video-studio.png
%{_datadir}/icons/hicolor/128x128/apps/opendub-video-studio.png
%{_datadir}/icons/hicolor/256x256/apps/opendub-video-studio.png
%{_datadir}/icons/hicolor/512x512/apps/opendub-video-studio.png
%{_datadir}/icons/hicolor/scalable/apps/opendub-video-studio.svg
%docdir %{_docdir}/%{name}
%{_docdir}/%{name}
