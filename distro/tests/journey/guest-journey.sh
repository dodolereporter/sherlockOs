#!/bin/bash
# The user's journey (lot Q-110, docs/user-journey.md). Given by `just test-journey` through QEMU's
# fw_cfg to the system test-install installed, and run as root by its boot marker once the login
# screen is up. It goes where a user goes: the password typed on the login screen's keyboard (the
# bench presses the keys this script asks for on the serial port), the session's programs, the lock
# screen with a wrong then the right password, every application of the menu started as the
# launcher starts it, `claude` in ~/.local/bin, the user's folders and Evidence on Documents.
# Every failure is listed at the end, and one is enough for the boot marker to write no BOOT-OK.
set -u

# The account of distro/tests/install/erase.json, on the bench's disk only. The keys are QEMU's,
# named where they are on a QWERTY keyboard: these letters are at the same place on the AZERTY
# keyboard of the plan.
user=bench
full_name="Camille Martin"
password=(s h e r l o c k)
wrong=(b r o u i l l o n)
# Lines of session.log at the ERROR level that are expected in the virtual machine, as extended
# regular expressions, one per line (none yet).
expected_errors=''
# The session's own programs (their names cut to 15 characters, as the kernel keeps them), never
# stopped between two applications.
session_programs='^(compositor|bar|dock|notifications|launcher|sherlockos-apps|sherlockos-comp|sherlockd|Xwayland|systemd|dbus-daemon|dbus-broker|dbus-broker-lau)$'

failures=()
say() {
    printf 'journey: %s\n' "$*"
}
fail() {
    failures+=("$*")
    say "FAILED: $*"
}
finish() {
    say "$SECONDS s in all"
    if [[ -f "${log:-}" ]]; then
        sed 's/\x1b\[[0-9;]*m//g' "$log" | tail -n 120 | sed 's/^/journey: session.log: /'
    fi
    if ((${#failures[@]} == 0)); then
        say "passed"
        exit 0
    fi
    say "${#failures[@]} failure(s):"
    for failure in "${failures[@]}"; do
        say "  - $failure"
    done
    exit 1
}
# The bench (distro/tests/boot.sh) reads these lines on the serial port: it presses the keys, or
# takes a screenshot of the virtual screen, journey-<name>.png in its output folder.
press() {
    printf 'sherlockos-bench: keys %s end\n' "$*"
    sleep $(($# / 3 + 3))
}
shot() {
    printf 'sherlockos-bench: screenshot journey-%s end\n' "$1"
    sleep 3
}

# The account, as the installer made it from the plan, and a stand-in of Claude Code where its
# installer puts it.
if ! account=$(getent passwd "$user"); then
    fail "no account $user"
    finish
fi
IFS=: read -r _ _ uid gid gecos home _ <<<"$account"
say "account $user, uid $uid, full name « ${gecos%%,*} », home $home"
[[ "${gecos%%,*}" == "$full_name" ]] || fail "the account's full name is « ${gecos%%,*} », not « $full_name »"
install -d -o "$uid" -g "$gid" -m 755 "$home/.local" "$home/.local/bin"
printf '#!/bin/sh\necho "claude: the bench'"'"'s stand-in"\n' >"$home/.local/bin/claude"
chown "$uid:$gid" "$home/.local/bin/claude"
chmod 755 "$home/.local/bin/claude"
log="$home/.local/state/sherlockos/session.log"

# The login screen: the password typed, Enter, then the session's programs.
shot login
press "${password[@]}" ret
dock=""
for _ in $(seq 90); do
    dock=$(pgrep -u "$uid" -x dock | head -n 1)
    [[ -n "$dock" ]] && break
    sleep 1
done
if [[ -z "$dock" ]]; then
    fail "no session 90 s after the password typed on the login screen"
    shot login-failed
    journalctl -b -u greetd --no-pager -n 40 | sed 's/^/journey: greetd: /'
    finish
fi
# The arrival of the desktop, then whether its programs stayed.
sleep 10
for program in compositor bar dock notifications launcher; do
    pgrep -u "$uid" -x "$program" >/dev/null || fail "the session's $program is not running"
done
session=$(loginctl show-user "$user" -p Display --value 2>/dev/null)
say "session $session: $(loginctl show-session "$session" -p Type -p State -p Active 2>&1 | tr '\n' ' ')"
shot desktop

# The session's environment, the one the dock gives the applications it starts.
mapfile -d '' -t session_env <"/proc/$dock/environ"
env_of() {
    local variable
    for variable in "${session_env[@]}"; do
        [[ "$variable" == "$1="* ]] && printf '%s' "${variable#*=}"
    done
}
as_user() {
    (cd "$home" && setpriv --reuid="$uid" --regid="$gid" --init-groups env -i "${session_env[@]}" "$@")
}
say "session PATH $(env_of PATH)"
# The session's windows, one JSON object per line, through the compositor's windows socket and
# the server of Sherlock that speaks to it (docs/sherlockd.md), asked as the user.
windows_socket="$(env_of XDG_RUNTIME_DIR)/$(env_of WAYLAND_DISPLAY)-sherlock"
# The server's tool and its window number, named in French as Sherlock's tools are.
# (check-language: allow-next-line)
list_windows='{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"lister_fenetres","arguments":{}}}'
# (check-language: allow-next-line)
number='"fenetre":'
windows() {
    printf '%s\n' "$list_windows" |
        as_user /usr/lib/sherlockos/sherlockd --windows-server "$windows_socket" 2>/dev/null |
        sed 's/\\"/"/g' | grep -o "{[^{}]*$number[0-9]*[^{}]*}"
}
ids() {
    sed -n "s/.*$number\([0-9]*\).*/\1/p" | sort -n
}
say "windows at start: $(windows | tr '\n' ' ')"
[[ -S "$windows_socket" ]] || fail "no windows socket $windows_socket: the applications' windows cannot be seen"

# Claude Code, found by Sherlock and by a terminal of the session.
claude=$(as_user sh -c 'command -v claude')
if [[ "$claude" == "$home/.local/bin/claude" ]]; then
    say "claude found: $(as_user claude)"
else
    fail "claude not found in the session's PATH ($(env_of PATH))"
fi

# The user's folders, which Evidence shows as favourites.
documents=""
if [[ -f "$home/.config/user-dirs.dirs" ]]; then
    while IFS='=' read -r name value; do
        [[ "$name" == XDG_*_DIR ]] || continue
        value=${value#\"}
        value=${value%\"}
        folder=${value/\$HOME/$home}
        say "$name $folder"
        [[ -d "$folder" ]] || fail "$name: $folder does not exist"
        [[ "$name" == XDG_DOCUMENTS_DIR ]] && documents=$folder
    done <"$home/.config/user-dirs.dirs"
    [[ -n "$documents" ]] || fail "no XDG_DOCUMENTS_DIR in ~/.config/user-dirs.dirs"
else
    fail "no ~/.config/user-dirs.dirs"
fi

# The lock screen: logind asks the session to lock, a wrong password is refused, the right one
# unlocks.
lines() {
    if [[ -f "$log" ]]; then wc -l <"$log"; else echo 0; fi
}
since() {
    tail -n +"$(($1 + 1))" "$log" 2>/dev/null | sed 's/\x1b\[[0-9;]*m//g'
}
wait_log() {
    local _
    for _ in $(seq "$3"); do
        since "$1" | grep -qE -- "$2" && return 0
        sleep 1
    done
    return 1
}
verdict='authentication: (authentication refused|too many tries|PAM unavailable.*|a check is still running)'
mark=$(lines)
loginctl lock-session "$session" || fail "loginctl lock-session $session failed"
if wait_log "$mark" 'lock confirmed' 30; then
    sleep 3
    shot locked
    # Space only brings the form; then the wrong password, and Enter.
    press spc
    mark=$(lines)
    press "${wrong[@]}" ret
    if wait_log "$mark" "$verdict" 30; then
        answer=$(since "$mark" | grep -oE -- "$verdict" | head -n 1)
        say "wrong password: $answer"
        [[ "$answer" == "authentication: authentication refused" ]] ||
            fail "the wrong password got « $answer », not « authentication: authentication refused »"
    else
        fail "no answer to the wrong password in session.log within 30 s"
    fi
    sleep 1
    shot lock-refused
    mark=$(lines)
    press "${password[@]}" ret
    if wait_log "$mark" 'session unlocked' 40; then
        say "the right password unlocked the session"
    else
        fail "the right password did not unlock the session: $(since "$mark" | grep -oE -- "$verdict" | tr '\n' ' ')"
    fi
    sleep 3
    shot unlocked
else
    fail "loginctl lock-session did not lock the session within 30 s"
    shot lock-failed
fi

# The applications of the menu, started as the launcher and the dock start them (docs/launcher.md):
# their Exec with the session's environment, the field codes given the file or dropped, a terminal
# for Terminal=true. Each must show a window that is still there 5 s later, its program alive;
# then it is stopped before the next one.
key() {
    awk -v key="$2" '
        /^\[/ { inside = ($0 == "[Desktop Entry]") }
        inside && index($0, key "=") == 1 { print substr($0, length(key) + 2); exit }
    ' "$1"
}
command_of() {
    local exec=$1 file=${2:-} code
    exec=${exec//%%/$'\x01'}
    for code in f F u U; do
        exec=${exec//%$code/${file:+\'$file\'}}
    done
    for code in i c k d D n N v m; do
        exec=${exec//%$code/}
    done
    printf '%s' "${exec//$'\x01'/%}"
}
mkdir -p /run/journey
# start NAME COMMAND [APPLICATION]: starts COMMAND as the user and waits for a new window (of
# APPLICATION when given); it is then in $window, its line in $window_line.
start() {
    local name=$1 command=$2 wanted=${3:-} before line waited id
    before=$(windows | ids)
    pgrep -u "$uid" | sort >/run/journey/before
    as_user setsid sh -c "exec $command" >"/run/journey/$name.log" 2>&1 </dev/null &
    window=""
    window_line=""
    for waited in $(seq 45); do
        sleep 1
        while read -r line; do
            id=$(ids <<<"$line")
            grep -qx "$id" <<<"$before" && continue
            [[ -z "$wanted" || "$line" == *"\"application\":\"$wanted\""* ]] || continue
            window=$id
            window_line=$line
            say "$name: window after $waited s: $line"
            return 0
        done < <(windows)
    done
    return 1
}
# The processes started since `start`, the session's own programs aside.
started() {
    local pid
    for pid in $(pgrep -u "$uid" | sort | comm -13 /run/journey/before -); do
        grep -qE "$session_programs" "/proc/$pid/comm" 2>/dev/null || echo "$pid"
    done
}
stop() {
    local pids _
    pids=$(started)
    [[ -n "$pids" ]] || return 0
    # shellcheck disable=SC2086 # one argument per process.
    kill -TERM $pids 2>/dev/null
    sleep 2
    pids=$(started)
    # shellcheck disable=SC2086
    [[ -z "$pids" ]] || kill -KILL $pids 2>/dev/null
    for _ in $(seq 10); do
        windows | ids | grep -qx "$window" || return 0
        sleep 1
    done
    say "$1: its window is still there after its processes were stopped"
}
applications=0
for file in /usr/share/applications/*.desktop; do
    [[ "$(key "$file" Type)" == Application ]] || continue
    [[ "$(key "$file" NoDisplay)" == true || "$(key "$file" Hidden)" == true ]] && continue
    exec=$(key "$file" Exec)
    [[ -n "$exec" ]] || continue
    try=$(key "$file" TryExec)
    if [[ -n "$try" ]] && ! as_user sh -c 'command -v "$1"' sh "$try" >/dev/null; then
        say "$(basename "$file"): left out of the menu, TryExec $try is missing"
        continue
    fi
    name=$(basename "$file" .desktop | tr '[:upper:]' '[:lower:]' | tr -c 'a-z0-9\n-' '-')
    command=$(command_of "$exec")
    [[ "$(key "$file" Terminal)" == true ]] && command="kitty -e $command"
    applications=$((applications + 1))
    say "$name: $command"
    if start "$name" "$command"; then
        sleep 5
        if ! windows | ids | grep -qx "$window"; then
            fail "$name: its window went away within 5 s"
        elif [[ -z "$(started)" ]]; then
            fail "$name: no process of it left 5 s after its window came"
        fi
        shot "app-$name"
    else
        fail "$name: no window within 45 s ($command)"
        sed 's/^/journey: '"$name"': /' "/run/journey/$name.log" | tail -n 20
        shot "app-$name"
    fi
    stop "$name"
done
say "$applications applications in the menu"
for program in compositor bar dock; do
    pgrep -u "$uid" -x "$program" >/dev/null || fail "the session's $program stopped while the applications ran"
done
((applications > 0)) || fail "no application in /usr/share/applications"

# Evidence on Documents, given as the launcher gives a folder to it: the folder it watches is
# that one (inotify, docs/evidence.md), not the home folder it falls back to.
if [[ -n "$documents" && -f /usr/share/applications/evidence.desktop ]]; then
    command=$(command_of "$(key /usr/share/applications/evidence.desktop Exec)" "$documents")
    if start evidence-documents "$command" evidence; then
        inode=$(printf '%x' "$(stat -c %i "$documents")")
        shown=no
        for _ in $(seq 10); do
            for pid in $(pgrep -u "$uid" -x evidence); do
                grep -qs "^inotify .* ino:$inode " /proc/"$pid"/fdinfo/* && shown=yes
            done
            [[ "$shown" == yes ]] && break
            sleep 1
        done
        if [[ "$shown" == yes ]]; then
            say "Evidence shows $documents"
        else
            fail "Evidence does not show $documents"
        fi
        shot evidence-documents
    else
        fail "Evidence: no window on $documents within 45 s"
        sed 's/^/journey: evidence: /' /run/journey/evidence-documents.log | tail -n 20
    fi
    stop evidence-documents
fi

# The session's log: no error but those expected in a virtual machine.
if [[ -f "$log" ]]; then
    errors=$(sed 's/\x1b\[[0-9;]*m//g' "$log" | grep -E '(^|[[:space:]])ERROR[[:space:]]')
    if [[ -n "$expected_errors" ]]; then
        errors=$(grep -vE -f <(printf '%s\n' "$expected_errors") <<<"$errors")
    fi
    if [[ -n "$errors" ]]; then
        printf '%s\n' "$errors" | sed 's/^/journey: unexpected error: /'
        fail "$(grep -c . <<<"$errors") unexpected ERROR line(s) in session.log"
    fi
else
    fail "no $log"
fi
finish
