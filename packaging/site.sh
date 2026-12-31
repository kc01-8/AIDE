#!/bin/sh
# Puts the website together in a folder. Usage: packaging/site.sh FOLDER
set -eu
cd "$(dirname "$0")/.."
tools/site_styles.py --check
mkdir -p "$1"
cp -r site/. "$1/"
cp aide/icon.svg assets/social.png "$1/"
