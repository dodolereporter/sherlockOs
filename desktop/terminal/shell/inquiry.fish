# Inquiry shell integration for fish: marks where each prompt, input and command output begins
# and ends (OSC 133) and which folder the shell is in (OSC 7), so the terminal can draw its own
# prompt and delimit command blocks. Installed as a vendor_conf.d snippet through XDG_DATA_DIRS.
#
# INQUIRY_KEEP_PROMPT=1 keeps the user's own prompt instead of an empty one.

# Programs started from the shell must not inherit the directory that carried this file.
set -l inquiry_data_dirs $INQUIRY_SHELL_DIR/data (string replace -r '/fish/vendor_conf\.d/?$' '' -- (status dirname))
set -l inquiry_kept
for dir in (string split : -- $XDG_DATA_DIRS)
    contains -- $dir $inquiry_data_dirs; or set -a inquiry_kept $dir
end
if set -q inquiry_kept[1]
    set -gx XDG_DATA_DIRS (string join : -- $inquiry_kept)
else
    set -e XDG_DATA_DIRS
end

# Only interactive shells, and only once per shell.
if status is-interactive; and not set -q __inquiry_loaded
    set -g __inquiry_loaded 1
    set -g __inquiry_last_status 0

    # The command's status is only known here, after it ran; the prompt event reports it.
    function __inquiry_postexec --on-event fish_postexec
        set -g __inquiry_last_status $status
    end

    # Opens the output block of the command about to run; $argv is the line as typed.
    function __inquiry_preexec --on-event fish_preexec
        printf '\e]133;C;cmdline_url=%s\a' (string escape --style=url -- (string join ' ' -- $argv))
        set -g __inquiry_started 1
    end

    # Closes the previous command block, reports the folder and opens the prompt.
    function __inquiry_prompt --on-event fish_prompt
        if set -q __inquiry_started
            printf '\e]133;D;%s\a' $__inquiry_last_status
            set -e __inquiry_started
        end
        printf '\e]7;file://%s%s\a' $hostname (string escape --style=url -- $PWD)
        printf '\e]133;A\a'
        # The user's configuration has run by now: change the prompt once.
        if not set -q __inquiry_prompt_done
            set -g __inquiry_prompt_done 1
            if test "$INQUIRY_KEEP_PROMPT" = 1
                functions -c fish_prompt __inquiry_user_prompt
                function fish_prompt
                    __inquiry_user_prompt
                    printf '\e]133;B\a'
                end
            else
                function fish_prompt
                    printf '\e]133;B\a'
                end
                function fish_right_prompt
                end
            end
        end
    end
end
