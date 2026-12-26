#!/bin/sh
# Byteprint, by Zrzur. Installs the byp command, the page Byteprint in the admin area, all extensions of the list and the theme Roost.
#   curl -fsSL https://github.com/byteprinthq/byteprint/releases/latest/download/install.sh | sh
#   curl -fsSL https://github.com/byteprinthq/byteprint/releases/latest/download/install.sh | sh -s -- --kit starter      only one kit
#   … | sh -s -- --only-tool      no extensions, no theme        … | sh -s -- --no-theme      your panel keeps its look
#   curl -fsSL https://github.com/byteprinthq/byteprint/releases/latest/download/install.sh | sh -s -- --remove
set -eu

main() {
    # Everything comes from the releases on GitHub. BYP_BASE is for trying another place.
    base=${BYP_BASE:-https://github.com/byteprinthq/byteprint/releases/latest/download}
    list=${BYP_BASE:+$base/list.json}
    list=${list:-https://raw.githubusercontent.com/byteprinthq/list/main/list.json}
    target=/usr/local/bin/byp
    kit='' panel='' remove='' only='' theme=''
    while [ $# -gt 0 ]; do
        case $1 in
            --kit) kit=${2:?"--kit needs a name"}; shift ;;
            --panel) panel=${2:?"--panel needs a place"}; shift ;;
            --only-tool) only=--only-tool ;;
            --no-theme) theme=--no-theme ;;
            --remove) remove=yes ;;
            *) stop "$1 is not known. Use --kit NAME, --only-tool, --no-theme, --panel PLACE or --remove." ;;
        esac
        shift
    done

    [ "$(uname -s)" = Linux ] || stop "byp runs on the Linux machine your panel is on."
    sudo=''
    if [ "$(id -u)" != 0 ]; then
        command -v sudo >/dev/null 2>&1 || stop "Run this as root."
        sudo=sudo
    fi

    if [ "$remove" ]; then
        if [ -x "$target" ] && ! said=$($sudo "$target" remove byteprint --yes --no-color 2>&1 </dev/null); then
            case $said in
                # The section was never there, or the panel is gone.
                *"byteprint is not installed"* | *"No panel found"*) ;;
                *)
                    say "$said"
                    stop "Byteprint's section could not be taken out of the panel, so byp stays too. When that works, run this again. To delete only the program: ${sudo:+sudo }rm $target"
                    ;;
            esac
        fi
        [ "$(readlink /usr/bin/byp 2>/dev/null)" != "$target" ] || $sudo rm -f /usr/bin/byp
        $sudo rm -f "$target"
        say "byp is gone. Your panel and its extensions stay as they are."
        say "Your restore points are still in /var/lib/byteprint."
        return
    fi

    case $base in
        https://* | http://127.0.0.1:*) ;;
        *) stop "The download address must use https." ;;
    esac
    case $(uname -m) in
        x86_64 | amd64) file=byp-linux-x86_64 ;;
        aarch64 | arm64) file=byp-linux-aarch64 ;;
        *) stop "There is no byp for $(uname -m) yet." ;;
    esac

    folder=$(mktemp -d) || stop "There is no room for the download. Is the disk full?"
    trap 'rm -rf "$folder"' EXIT
    trap 'exit 1' INT TERM
    get "$base/$file" "$folder/$file"
    get "$base/SHA256SUMS" "$folder/SHA256SUMS"
    signed "$folder"
    want=$(awk -v f="$file" '$2 == f || $2 == "*" f { print $1 }' "$folder/SHA256SUMS")
    have=$(sha256sum "$folder/$file" | cut -d' ' -f1)
    if [ -z "$want" ] || [ "$want" != "$have" ]; then
        stop "The download is not the published file. Nothing was installed."
    fi
    # Copied next to the old one first, so byp is never half there.
    if ! { $sudo mkdir -p /usr/local/bin && $sudo cp "$folder/$file" "$target.new" && $sudo chmod 755 "$target.new" && $sudo mv "$target.new" "$target"; }; then
        $sudo rm -f "$target.new"
        stop "byp could not be written to /usr/local/bin. Is the disk full? Nothing was installed."
    fi
    "$target" version >/dev/null 2>&1 || stop "byp is in $target, but this machine does not let it run."
    # Red Hat's sudo does not look into /usr/local/bin.
    if ! $sudo sh -c 'command -v byp' >/dev/null 2>&1 && [ ! -e /usr/bin/byp ]; then
        $sudo ln -s "$target" /usr/bin/byp
    fi

    set -- --directory "$list" --source "$base" --remember
    [ -z "$panel" ] || set -- "$@" --panel "$panel"
    if ! $sudo "$target" info "$@"; then
        say ""
        say "byp is installed. If the panel is somewhere else:"
        say "  ${sudo:+sudo }byp info --panel /path/to/panel --remember"
        return
    fi
    # The first time: its page in the admin area, the extensions and the theme. On a panel that has the page already, only the page is renewed.
    had=''; $sudo "$target" list --json 2>/dev/null </dev/null | grep -q '"id": *"byteprint"' && had=yes
    set -- admin --yes $only $theme
    [ -z "$kit" ] || set -- "$@" --kit "$kit"
    $sudo "$target" "$@" || { say "byp is installed. The rest can be added later: ${sudo:+sudo }byp admin"; [ -z "$kit" ] || return 1; }
    if [ "$kit" ] && [ "$had" ]; then
        $sudo "$target" kit "$kit" --yes
    elif [ "$kit" ]; then
        return
    elif [ -t 1 ] && (: </dev/tty) 2>/dev/null; then
        $sudo "$target" </dev/tty
    else
        say ""
        say "Ready. Start with: ${sudo:+sudo }byp"
    fi
}

say() { printf '%s\n' "$1"; }

stop() {
    printf '%s\n' "$1" >&2
    exit 1
}

# Whether the checksums were signed by the makers of byp. The line with the key is filled in for a release that is signed.
key=''
signed() {
    [ "$key" ] || return 0
    command -v openssl >/dev/null 2>&1 || stop "This release is signed, and without openssl the signature cannot be checked. Nothing was installed. Install openssl, then run this again."
    get "$base/SHA256SUMS.sig" "$1/SHA256SUMS.sig"
    { echo "-----BEGIN PUBLIC KEY-----"; printf '%s\n' "$key" | fold -w 64; echo "-----END PUBLIC KEY-----"; } > "$1/key"
    openssl dgst -sha256 -verify "$1/key" -signature "$1/SHA256SUMS.sig" "$1/SHA256SUMS" >/dev/null 2>&1 ||
        stop "The download is not signed by the makers of byp. Nothing was installed."
    head -n 1 "$1/SHA256SUMS" | grep -q '^# byp [0-9]' || stop "The release is not one of byp. Nothing was installed."
}

get() {
    if command -v curl >/dev/null 2>&1; then
        case $1 in https://*) set -- "$1" "$2" --proto '=https' ;; esac
        from=$1 to=$2; shift 2
        curl -fsSL "$@" "$from" -o "$to" || stop "$from could not be downloaded."
    elif command -v wget >/dev/null 2>&1; then
        wget -S -O "$2" "$1" 2>"$2.way" || stop "$1 could not be downloaded. If curl is not installed yet, try it with curl."
        # wget cannot be told to stay on https, so the way it went is looked at before anything is used.
        case $1 in https://*)
            if grep -qi '^ *location: *http:' "$2.way"; then rm -f "$2"; stop "$1 leads to an address without https. Nothing was installed."; fi ;;
        esac
    else
        stop "Please install curl first."
    fi
}

# Called last, so a download that stops half way runs nothing.
main "$@"
