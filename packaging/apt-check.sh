#!/bin/sh
# Installs AIDE from an apt source in a folder, as Debian and Ubuntu do. Usage: packaging/apt-check.sh FOLDER. Needs Docker.
# They check signatures with different programs, and Debian 13 is the strictest.
set -eu
site=$(realpath "$1")
for system in debian:13 debian:12 ubuntu:24.04; do
  docker run --rm -v "$site:/site:ro" "$system" sh -euc '
    echo "deb [signed-by=/site/aide.gpg arch=amd64] file:/site stable main" > /etc/apt/sources.list.d/aide.list
    apt-get update -qq -o APT::Update::Error-Mode=any
    apt-get install -qqy aide-bin > /dev/null 2>&1
    aide --version'
  echo "$system: installs"
done
