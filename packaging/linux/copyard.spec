# For Fedora, openSUSE and related systems. package.sh lays out the files and says where they are.

%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
# Older systems cannot unpack everything that newer ones make.
%global _binary_payload w7.xzdio

Name:       copyard
Version:    %{copyard_version}
Release:    1
Summary:    Clipboard manager and screenshot tool
License:    Apache-2.0
URL:        https://github.com/umutkocak/copyard
Vendor:     Copyard contributors
# rpm finds the libraries that the program is linked to. These it only loads while it runs.
Requires:   libwayland-client.so.0()(64bit)
Recommends: libEGL.so.1()(64bit)
Recommends: libvulkan.so.1()(64bit)
Recommends: xdg-desktop-portal

%description
Copyard keeps what you copy, so you can search it, sort it into folders and paste it again. It takes
screenshots, works in a terminal and has an MCP server for AI assistants. Your clips stay on this
computer.

%install
cp --archive %{copyard_files}/. %{buildroot}

%files
/usr/bin/copyard
/usr/share/applications/io.github.umutkocak.copyard.desktop
/usr/share/icons/hicolor/256x256/apps/io.github.umutkocak.copyard.png
%doc /usr/share/doc/copyard
