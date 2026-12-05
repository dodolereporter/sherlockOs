# The top bar (lot I-02c): its date, its Sherlock menu, the names of the keys of shortcuts, its
# notification area.

bar-weekday-short = { $weekday ->
    [1] Mon
    [2] Tue
    [3] Wed
    [4] Thu
    [5] Fri
    [6] Sat
   *[7] Sun
}
bar-date = { $weekday } { $day } { $month }
bar-session-open = Signed in
bar-ask-sherlock = Ask Sherlock
bar-sherlock-alert = Sherlock spotted a problem
bar-about = About This Computer
bar-settings = Settings
bar-updates = Updates
bar-lock = Lock
bar-game-mode = Game Mode
bar-game-mode-ask = Your open windows will close.
bar-game-mode-go = Switch to Game Mode
bar-game-mode-cancel = Cancel
bar-switch-user = Switch user
bar-log-out = Log Out
bar-reboot = Restart
bar-power-off = Shut Down
bar-key-shift = Shift
bar-key-return = Return
bar-key-delete = Delete
bar-key-backspace = Backspace
bar-key-escape = Esc
bar-key-space = Space
bar-tray-chevron = Notification area icons
bar-tray-empty =
    Drag an icon here
    to put it away
bar-layout = { $layout ->
    [fr] French
    [us] English (US)
    [gb] English (UK)
    [de] German
    [ch] Swiss
    [be] Belgian
    [ca] Canadian
    [es] Spanish
    [it] Italian
    [pt] Portuguese
    [nl] Dutch
   *[other] { $layout }
}
bar-layout-variant = { $name } – { $variant }
