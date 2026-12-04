# Inquiry shell integration for bash: marks where each prompt, input and command output begins
# and ends (OSC 133) and which folder the shell is in (OSC 7), so the terminal can draw its own
# prompt and delimit command blocks. Sourced after ~/.bashrc by the terminal's rcfile.
#
# INQUIRY_KEEP_PROMPT=1 keeps the user's own prompt instead of an empty one.

# Only interactive shells, and only once per shell.
case $- in
  *i*) ;;
  *) return 0 2>/dev/null ;;
esac
[ -n "${__inquiry_loaded-}" ] && return 0
__inquiry_loaded=1

__inquiry_mark='\[\e]133;B\a\]'
__inquiry_started=
__inquiry_armed=
__inquiry_chained=
__inquiry_encoded=
__inquiry_history_number=

# Percent-encodes $1 into __inquiry_encoded, byte by byte, keeping A-Z a-z 0-9 - . _ ~ and /.
__inquiry_encode() {
  local LC_ALL=C s=$1 i c out=
  for ((i = 0; i < ${#s}; i++)); do
    c=${s:i:1}
    case $c in
      [A-Za-z0-9._~/-]) out+=$c ;;
      *)
        printf -v c '%%%02X' "'$c"
        out+=$c
        ;;
    esac
  done
  __inquiry_encoded=$out
}

# First entry of PROMPT_COMMAND: closes the previous command block, reports the folder and opens
# the prompt. It returns the status it was called with, so the user's own entries still see it.
__inquiry_precmd() {
  local status=$?
  __inquiry_armed=
  if [ -n "$__inquiry_started" ]; then
    printf '\e]133;D;%s\a' "$status"
    __inquiry_started=
  fi
  __inquiry_encode "$PWD"
  printf '\e]7;file://%s%s\a' "${HOSTNAME:-localhost}" "$__inquiry_encoded"
  printf '\e]133;A\a'
  return "$status"
}

# Last entry of PROMPT_COMMAND: ends the prompt, and arms the DEBUG trap for the next command line
# (PROMPT_COMMAND's own commands run with it disarmed, so they never open a block).
__inquiry_arm() {
  local status=$?
  if [ -n "${__inquiry_plain-}" ]; then
    PS1=$__inquiry_mark
  else
    case $PS1 in
      *'133;B'*) ;;
      *) PS1+=$__inquiry_mark ;;
    esac
  fi
  __inquiry_armed=1
  return "$status"
}

# DEBUG trap: runs before each simple command, but only the first of a command line opens a block.
__inquiry_debug() {
  local status=$?
  if [ -n "$__inquiry_armed" ] && [ -z "${COMP_LINE-}" ]; then
    __inquiry_armed=
    local line=
    if [ -o history ]; then
      line=$(HISTTIMEFORMAT='' builtin history 1)
      if [[ $line =~ ^[[:space:]]*([0-9]+)[[:space:]]+(.*)$ ]] \
        && [ "${BASH_REMATCH[1]}" != "$__inquiry_history_number" ]; then
        __inquiry_history_number=${BASH_REMATCH[1]}
        line=${BASH_REMATCH[2]}
      else
        # Not recorded (HISTCONTROL=ignorespace, for one): history would give the previous line.
        line=
      fi
    fi
    __inquiry_encode "${line:-$BASH_COMMAND}"
    printf '\e]133;C;cmdline_url=%s\a' "$__inquiry_encoded"
    __inquiry_started=1
  fi
  # With a trap of the user's to run after ours, hand it the status it would have seen.
  if [ -n "$__inquiry_chained" ]; then
    return "$status"
  fi
  return 0
}

# Installs the DEBUG trap, running the user's after ours. $1 is the output of `trap -p DEBUG`, which
# the rcfile takes before sourcing this file: a sourced file does not see the DEBUG trap.
__inquiry_install_trap() {
  local words
  if [ -n "$1" ]; then
    # The output is `trap -- 'code' DEBUG`, quoted for reuse: let the shell split it.
    eval "words=($1)"
    __inquiry_chained=1
    trap -- "__inquiry_debug; ${words[2]}" DEBUG
  else
    trap -- '__inquiry_debug' DEBUG
  fi
}

# Our entries go first and last in PROMPT_COMMAND, in its string form or its bash 5.1 array form.
__inquiry_install_prompt_command() {
  if [[ $(declare -p PROMPT_COMMAND 2>/dev/null) == "declare -a"* ]]; then
    PROMPT_COMMAND=(__inquiry_precmd "${PROMPT_COMMAND[@]}" __inquiry_arm)
  else
    # shellcheck disable=SC2178,SC2128
    PROMPT_COMMAND="__inquiry_precmd"$'\n'"${PROMPT_COMMAND:+$PROMPT_COMMAND$'\n'}__inquiry_arm"
  fi
}

if [ "${INQUIRY_KEEP_PROMPT-}" = 1 ]; then
  __inquiry_plain=
  PS1+=$__inquiry_mark
else
  __inquiry_plain=1
  PS1=$__inquiry_mark
fi
__inquiry_install_prompt_command
__inquiry_install_trap "${__inquiry_user_debug-}"
unset -f __inquiry_install_prompt_command __inquiry_install_trap
unset __inquiry_user_debug
