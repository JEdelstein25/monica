#!/usr/bin/env bash
# Installs the legacy Monica 4.x runtime: PHP with the extensions Monica needs,
# Composer, and the Composer dependencies (with dev).
# Idempotent: skips work whose output is already present.
#
# PHP 8.2, not the 8.1 in .tool-versions: composer.lock pins packages that need
# PHP >= 8.2 (lcobucci/clock 3.2.0, symfony/* v7.0.7), so `composer install`
# fails on 8.1. Monica's CI also runs 8.2 (risk #17).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PHP_VERSION="${LEGACY_PHP_VERSION:-8.2}"
SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"

if ! command -v "php${PHP_VERSION}" >/dev/null 2>&1; then
  if [ ! -f /etc/apt/sources.list.d/sury-php.list ]; then
    $SUDO apt-get update -qq
    $SUDO apt-get install -y -qq ca-certificates curl gnupg lsb-release >/dev/null
    curl -fsSL https://packages.sury.org/php/apt.gpg | $SUDO tee /usr/share/keyrings/sury-php.gpg >/dev/null
    echo "deb [signed-by=/usr/share/keyrings/sury-php.gpg] https://packages.sury.org/php/ $(lsb_release -sc) main" \
      | $SUDO tee /etc/apt/sources.list.d/sury-php.list >/dev/null
  fi
  $SUDO apt-get update -qq
  exts=(cli mysql redis gd intl mbstring xml zip bcmath curl gmp sqlite3)
  $SUDO DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
    "${exts[@]/#/php${PHP_VERSION}-}" unzip >/dev/null
fi
# faketime freezes the clock for a reproducible reference.sql; caddy and certutil
# serve and trust the HTTPS front that WebAuthn needs (serve-https.sh).
for pkg in faketime:faketime caddy:caddy certutil:libnss3-tools; do
  command -v "${pkg%%:*}" >/dev/null 2>&1 || $SUDO DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "${pkg#*:}" >/dev/null
done
$SUDO update-alternatives --set php "/usr/bin/php${PHP_VERSION}" >/dev/null

if ! command -v composer >/dev/null 2>&1; then
  tmp="$(mktemp -d)"
  curl -fsSL https://getcomposer.org/installer -o "$tmp/composer-setup.php"
  php "$tmp/composer-setup.php" --quiet --2 --install-dir="$tmp"
  $SUDO install -m 0755 "$tmp/composer.phar" /usr/local/bin/composer
  rm -rf "$tmp"
fi

cd "$ROOT"
if [ ! -f vendor/autoload.php ] || [ composer.lock -nt vendor/autoload.php ]; then
  COMPOSER_ALLOW_SUPERUSER=1 composer install --no-progress --no-interaction --prefer-dist --optimize-autoloader
  touch vendor/autoload.php
fi

# Frontend assets (Vue 2, Laravel Mix), so pages such as /settings/security work in
# a browser. package.json pins node 20.x and Mix fails on newer Node, so the build
# uses a private Node 20 under /opt/node20, leaving the orb's default node alone.
NODE20=/opt/node20
if [ ! -x "$NODE20/bin/node" ]; then
  tarball="$(curl -fsSL https://nodejs.org/dist/latest-v20.x/SHASUMS256.txt | grep -o 'node-v20[0-9.]*-linux-x64.tar.xz' | head -1)"
  $SUDO mkdir -p "$NODE20"
  curl -fsSL "https://nodejs.org/dist/latest-v20.x/$tarball" | $SUDO tar -xJ -C "$NODE20" --strip-components=1
fi
if ! grep -q '?id=' public/mix-manifest.json 2>/dev/null || [ yarn.lock -nt public/mix-manifest.json ]; then
  command -v yarn >/dev/null 2>&1 || $SUDO "$NODE20/bin/npm" install -g --silent yarn@1.22.19
  (
    export PATH="$NODE20/bin:$PATH" YARN_IGNORE_ENGINES=true CYPRESS_INSTALL_BINARY=0
    yarn install --frozen-lockfile --non-interactive --silent
    yarn run --silent production
  )
fi

php -v | head -1
