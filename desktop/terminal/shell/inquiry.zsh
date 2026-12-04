# Inquiry shell integration for zsh: marks where each prompt, input and command output begins
# and ends (OSC 133) and which folder the shell is in (OSC 7), so the terminal can draw its own
# prompt and delimit command blocks. Sourced by zdotdir/.zshenv, hooks run after ~/.zshrc too.
#
# INQUIRY_KEEP_PROMPT=1 keeps the user's own prompt instead of an empty one.

# Only interactive shells, and only once per shell.
[[ -o interactive ]] || return 0
(( ${+__inquiry_loaded} )) && return 0
typeset -g __inquiry_loaded=1
typeset -gi __inquiry_started=0 __inquiry_hooked=0
typeset -g __inquiry_mark=$'%{\e]133;B\a%}'

autoload -Uz add-zsh-hook

# Percent-encodes $1 into REPLY, byte by byte, keeping A-Z a-z 0-9 - . _ ~ and /.
__inquiry_encode() {
  emulate -L zsh
  setopt nomultibyte
  local LC_ALL=C text=$1 char out=
  local -i i
  for (( i = 1; i <= ${#text}; i++ )); do
    char=${text[i]}
    case $char in
      [A-Za-z0-9._~/-]) out+=$char ;;
      *)
        printf -v char '%%%02X' "'$char"
        out+=$char
        ;;
    esac
  done
  REPLY=$out
}

# Closes the previous command block, reports the folder and opens the prompt.
__inquiry_precmd() {
  local status_code=$?
  if (( __inquiry_started )); then
    printf '\e]133;D;%s\a' "$status_code"
    __inquiry_started=0
  fi
  __inquiry_encode "$PWD"
  printf '\e]7;file://%s%s\a' "${HOST:-localhost}" "$REPLY"
  printf '\e]133;A\a'
  return $status_code
}

# Puts the end-of-prompt mark in the prompt, or an empty prompt around it unless the user keeps
# their own. Returns 0 when the prompt had to change.
__inquiry_fix_prompt() {
  if [[ ${INQUIRY_KEEP_PROMPT-} == 1 ]]; then
    [[ $PROMPT == *'133;B'* ]] && return 1
    PROMPT+=$__inquiry_mark
  else
    [[ $PROMPT == "$__inquiry_mark" && -z $RPROMPT ]] && return 1
    PROMPT=$__inquiry_mark
    RPROMPT=
  fi
  return 0
}

# Ends the prompt, after the user's own hooks when the order allows (a prompt theme sets the
# prompt in its hook). The first run also asks for a last look once the line editor starts.
__inquiry_precmd_last() {
  local status_code=$?
  __inquiry_fix_prompt
  precmd_functions=(${precmd_functions:#__inquiry_precmd_last} __inquiry_precmd_last)
  if (( ! __inquiry_hooked )); then
    __inquiry_hooked=1
    autoload -Uz add-zle-hook-widget 2>/dev/null \
      && add-zle-hook-widget zle-line-init __inquiry_line_init 2>/dev/null
  fi
  return $status_code
}

# Runs once the prompt is built, whatever hooks ran: redraws it when a hook replaced it.
__inquiry_line_init() {
  __inquiry_fix_prompt && zle reset-prompt
}

# Opens the output block of the command about to run; $1 is the line as typed.
__inquiry_preexec() {
  __inquiry_encode "$1"
  printf '\e]133;C;cmdline_url=%s\a' "$REPLY"
  __inquiry_started=1
}

add-zsh-hook precmd __inquiry_precmd
add-zsh-hook precmd __inquiry_precmd_last
add-zsh-hook preexec __inquiry_preexec
# Ours first, so the user's hooks still see the status of the command that just ran.
precmd_functions=(__inquiry_precmd ${precmd_functions:#__inquiry_precmd})
