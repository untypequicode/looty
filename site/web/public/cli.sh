#!/bin/sh
# Installs or updates the Looty command line client, on Linux and macOS:
#   curl -fsSL https://looty.untypequicode.fr/cli.sh | sh
# In ~/.local/bin, or /usr/local/bin for root. On Linux the command is looty-cli: `looty` is the desktop application there,
# and its menu entry starts the first `looty` of the PATH.
#
# Settings (environment variables):
#   LOOTY_CLI_VERSION=0.1.0  this version instead of the latest one
#   LOOTY_CLI_DIR=<folder>   install there
#   LOOTY_CLI_NO_PATH=1      never change the shell's start-up file
#   LOOTY_CLI_BASE=<url>     download from there instead of GitHub (tests, mirror)
set -eu

die() {
	echo "looty: $*" >&2
	exit 1
}

fetch() {
	if command -v curl >/dev/null 2>&1; then
		# A connection that stalls is given up, then tried again.
		curl -fsSL --connect-timeout 15 --speed-limit 100 --speed-time 30 --retry 3 -o "$2" "$1"
	elif command -v wget >/dev/null 2>&1; then
		wget -q -T 30 -O "$2" "$1" || wget -q -T 30 -O "$2" "$1"
	else
		die "curl or wget is needed"
	fi
}

digest() {
	if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1
}

# Makes the folder part of the PATH of the next terminals.
add_to_path() {
	dir=$1
	line="export PATH=\"$dir:\$PATH\""
	case ${SHELL##*/} in
	zsh) file=${ZDOTDIR:-$HOME}/.zshrc ;;
	bash)
		file=$HOME/.bashrc
		# A terminal on macOS opens a login shell; creating .bash_profile would hide an existing .profile.
		if [ "$os" = macos ]; then
			file=$HOME/.bash_profile
			[ -f "$file" ] || file=$HOME/.profile
		fi
		;;
	fish)
		file=${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/looty-cli.fish
		line="fish_add_path \"$dir\""
		;;
	*) file=$HOME/.profile ;;
	esac
	if ! grep -qsF "$line" "$file"; then
		mkdir -p "$(dirname "$file")" 2>/dev/null || true
		if ! printf '\n# Looty command line\n%s\n' "$line" 2>/dev/null >>"$file"; then
			echo "$dir is not in your PATH: add it to use $name from anywhere."
			return
		fi
		echo "$dir was added to your PATH in $file."
	fi
	echo "Open a new terminal to use $name."
}

# Everything is in a function: a download cut short runs nothing.
main() {
	case $(uname -s) in
	Linux) os=linux name=looty-cli ;;
	Darwin) os=macos name=looty ;;
	MINGW* | MSYS* | CYGWIN*) die "on Windows, run this in PowerShell: irm https://looty.untypequicode.fr/cli.ps1 | iex" ;;
	*) die "no program is published for $(uname -s); build it from source: https://github.com/untypequicode/looty/tree/main/cli" ;;
	esac
	case $(uname -m) in
	x86_64 | amd64) arch=x86_64 ;;
	aarch64 | arm64) arch=aarch64 ;;
	*) die "no program is published for $(uname -m); build it from source: https://github.com/untypequicode/looty/tree/main/cli" ;;
	esac

	base=${LOOTY_CLI_BASE:-https://github.com/untypequicode/looty/releases/download}
	if [ -n "${LOOTY_CLI_DIR:-}" ]; then
		bin=$LOOTY_CLI_DIR
	elif [ "$(id -u)" = 0 ]; then
		bin=/usr/local/bin
	else
		bin=${HOME:?}/.local/bin
	fi

	tmp=$(mktemp -d)
	new=
	trap 'rm -rf "$tmp"; [ -z "$new" ] || rm -f "$new"' EXIT
	trap 'exit 1' INT TERM

	version=${LOOTY_CLI_VERSION:-}
	if [ -z "$version" ]; then
		fetch "$base/cli-latest/version.txt" "$tmp/version" || die "cannot read the latest version at $base/cli-latest/version.txt"
		version=$(tr -d ' \r\n' <"$tmp/version")
	fi
	case $version in
	'' | *[!0-9A-Za-z.-]*) die "unexpected version: $version" ;;
	esac

	file=looty-cli-$version-$os-$arch
	fetch "$base/cli-v$version/$file.tar.gz" "$tmp/$file.tar.gz" || die "cannot download $base/cli-v$version/$file.tar.gz"
	fetch "$base/cli-v$version/$file.tar.gz.sha256" "$tmp/sum" || die "cannot download the checksum of $file.tar.gz"
	[ "$(digest "$tmp/$file.tar.gz")" = "$(cut -d ' ' -f 1 <"$tmp/sum")" ] || die "the download is damaged (wrong checksum); try again"
	tar -xzf "$tmp/$file.tar.gz" -C "$tmp"

	mkdir -p "$bin" || die "cannot create $bin; choose another folder with LOOTY_CLI_DIR"
	bin=$(cd "$bin" && pwd)
	# Copied next to its final place, tried, then renamed: a failure leaves the version in use untouched.
	new=$bin/.$name.$$
	cp "$tmp/$file/looty" "$new" || die "cannot write in $bin; choose another folder with LOOTY_CLI_DIR"
	chmod 755 "$new"
	"$new" --version >/dev/null || die "the program does not start on this system"
	mv -f "$new" "$bin/$name"
	new=

	echo "Looty command line $version installed: $bin/$name"
	case ":$PATH:" in
	*":$bin:"*)
		found=$(command -v "$name" || true)
		[ "$found" = "$bin/$name" ] || echo "Another $name comes first in your PATH: $found"
		;;
	*)
		if [ -n "${LOOTY_CLI_NO_PATH:-}" ]; then
			echo "$bin is not in your PATH: add it to use $name from anywhere."
		else
			add_to_path "$bin"
		fi
		;;
	esac
	echo "Then sign in: $name login https://your-instance"
}

main "$@"
