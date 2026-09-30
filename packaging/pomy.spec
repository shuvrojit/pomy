%global debug_package %{nil}

Name: pomy
Version: %{pomy_version}
Release: 1
Summary: A private Pomodoro timer, Kanban board, and activity journal
License: GPL-3.0-only
URL: https://github.com/shuvrojit/pomy
Source0: pomy-%{version}.tar.gz
ExclusiveArch: x86_64
Requires: alsa-lib, libX11, libXrandr, libXi, libXcursor, libxkbcommon
Requires: wayland-libs, mesa-libEGL, libglvnd-glx

%description
Pomy is a local desktop Pomodoro timer with task boards, Markdown journals,
quick notes, activity tracking, and analytics. Records stay on your device.

%prep
%setup -q

%build
# The release workflow supplies the tested native executable.

%install
mkdir -p %{buildroot}
cp -a usr %{buildroot}/

%files
%{_bindir}/pomy
%{_datadir}/applications/org.pomy.Pomy.desktop
%{_datadir}/icons/hicolor/*/apps/org.pomy.Pomy.png
%license %{_datadir}/licenses/pomy/LICENSE
%doc %{_datadir}/doc/pomy
