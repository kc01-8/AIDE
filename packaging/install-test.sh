#!/bin/sh
# Installs a package on this system and runs the checks against it. For throwaway containers, as root.
# Usage: packaging/install-test.sh PACKAGE [CHECK...]
set -eu
package=$1
shift
cd "$(dirname "$0")/.."
case $package in
*.deb)
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -qqy "$package" xvfb imagemagick libxtst6 python3 python3-gi python3-dbus x11-xserver-utils dbus procps fonts-dejavu-core >/dev/null
  ;;
*)
  pacman -Syu --noconfirm --needed xorg-server-xvfb imagemagick libxtst python python-gobject python-dbus xorg-xrandr dbus procps-ng ttf-dejavu >/dev/null
  pacman -U --noconfirm "$package" >/dev/null
  ;;
esac
# Not in the source folder, which may be read-only.
rm -rf /tmp/aide-test
mkdir /tmp/aide-test
cp -r aide/check.py aide/settings.example.toml aide/styles aide/graphs.toml tools packaging /tmp/aide-test/ 2>/dev/null
cd /tmp/aide-test
mkdir aide
mv check.py settings.example.toml styles graphs.toml aide/
exec packaging/test.sh "$@"
