# Inquiry's ZDOTDIR trick for zsh: zsh reads this file first. Give the user's own ZDOTDIR back
# so the other startup files come from where they belong, read the user's .zshenv, then load the
# integration, whose hooks also run after the user's .zshrc.
if [[ -n ${INQUIRY_ZDOTDIR-} ]]; then
  export ZDOTDIR=$INQUIRY_ZDOTDIR
else
  unset ZDOTDIR
fi
unset INQUIRY_ZDOTDIR

[[ -r ${ZDOTDIR:-$HOME}/.zshenv ]] && source "${ZDOTDIR:-$HOME}/.zshenv"
[[ -r ${INQUIRY_SHELL_DIR-}/inquiry.zsh ]] && source "$INQUIRY_SHELL_DIR/inquiry.zsh"
true
