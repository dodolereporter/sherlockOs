# The installer of SherlockOS (lot S-21). Plain, warm and direct English, sentence case.

installer-continue = Continue
installer-back = Back
installer-install = Install
installer-restart = Restart
installer-skip = Continue offline
installer-retry = Try again

installer-language-fr = Français
installer-language-en = English

installer-welcome-title = Welcome
installer-welcome-text = Let's install SherlockOS on this computer. First, pick your language.
installer-sherlock-welcome = Hi! I'm Sherlock. I'll be with you all the way.

installer-keyboard-title = Keyboard
installer-keyboard-text = Pick your keyboard layout.
installer-keyboard-try = Try your keyboard here
installer-sherlock-keyboard = Type a few letters to check, like "qwerty".
installer-keyboard-fr = French (AZERTY)
installer-keyboard-us = English (US, QWERTY)
installer-keyboard-gb = English (UK)
installer-keyboard-de = German (QWERTZ)
installer-keyboard-be = Belgian (AZERTY)
installer-keyboard-ch-fr = Swiss French
installer-keyboard-es = Spanish
installer-keyboard-it = Italian

installer-network-title = Network
installer-network-text = You're offline for now. Plug in a cable, or continue offline: the installation doesn't need it.
installer-network-online = Connected to the internet.
installer-sherlock-network = The network is for updates. We can install without it.

installer-disk-title = Disk
installer-disk-text = Pick the disk to install SherlockOS on.
installer-disk-none = No usable disk was found.
installer-disk-erase = Erase the disk and install SherlockOS
installer-disk-erase-detail = Everything on this disk will be deleted.
installer-disk-beside = Next to Windows
installer-disk-beside-soon = Coming soon: install next to the existing system.
installer-disk-windows = Windows is installed on this disk.
installer-disk-blank = Empty disk
installer-disk-removable = Removable disk
installer-disk-partitions = { $count ->
    [one] 1 partition
   *[other] { $count } partitions
}
installer-disk-before = Before
installer-disk-after = After
installer-disk-too-small = This disk is too small: it needs at least { $size }.
installer-disk-choose = Pick a disk to continue.
installer-sherlock-disk = Double-check the disk: I won't erase anything until you say so.

installer-account-title = Your account
installer-account-text = This account manages the computer.
installer-account-full-name = Full name
installer-account-user = User name
installer-account-password = Password
installer-account-confirm = Confirm the password
installer-account-no-name = Type your name.
installer-account-bad-user = Lowercase letters, digits and dashes, starting with a letter.
installer-account-short = At least 6 characters.
installer-account-differ = The two passwords don't match.
installer-sherlock-account = Keep this password in mind: you'll need it each time you log in.

installer-summary-title = Summary
installer-summary-text = Check before you install. Nothing has been written yet.
installer-summary-destructive = What will be erased
installer-summary-erase = Every partition of { $disk } will be deleted.
installer-summary-settings = Settings
installer-summary-language = Language
installer-summary-keyboard = Keyboard
installer-summary-account = Account
installer-summary-disk = Disk
installer-sherlock-summary = Last check. Then I'll take care of everything.

installer-installing-title = Installing
installer-installing-text = SherlockOS is being installed. Keep the computer plugged in.
installer-step-check = Checking the disk
installer-step-partition = Creating the partitions
installer-step-format-efi = Preparing startup
installer-step-write-system = Copying the system
installer-step-identity = Giving the system its identity
installer-step-mount = Mounting the disk
installer-step-configure = Language, keyboard and time zone
installer-step-account = Creating your account
installer-step-keyring = Update keys
installer-step-initramfs = Preparing the kernel
installer-step-bootloader = Installing the startup menu
installer-step-finish = Finishing
installer-failed = The installation stopped: { $message }
installer-sherlock-installing = I'm installing everything. It takes a few minutes.
installer-sherlock-failed = Sorry, something got stuck. The log is in /var/log/sherlockos-install.log.

installer-done-title = All set
installer-done-text = SherlockOS is installed. Remove the key, then restart.
installer-sherlock-done = Well done! See you after the restart.
