# The installer of SherlockOS (lot S-21). Plain, warm and direct English, sentence case.

installer-back = Back
installer-install = Install
installer-restart = Restart
installer-skip = Continue offline
installer-retry = Try again

installer-language-fr = Français
installer-language-en = English

installer-welcome-title = Welcome to SherlockOS
installer-welcome-text = Pick your language to get started.
installer-sherlock-welcome = Hi! I'm Sherlock. I'll be with you all the way.

installer-keyboard-title = Is this the right keyboard layout?
installer-keyboard-text = Pick your keyboard layout, then try it.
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

installer-network-title = Connect to the internet
installer-network-text = Pick your Wi-Fi network, or plug in a network cable. You can also install without a network.
installer-network-text-required = Pick your Wi-Fi network, or plug in a network cable: the installation downloads the system.
installer-network-wired = You're connected to the internet by cable.
installer-network-wireless = You're connected to the internet over Wi-Fi.
installer-network-required = SherlockOS needs an internet connection to install.
installer-network-searching = Looking for Wi-Fi networks…
installer-network-unavailable = The Wi-Fi doesn't answer. Plug in a network cable.
installer-network-no-wifi = This computer has no usable Wi-Fi. Plug in a network cable.
installer-network-hardware-off = The Wi-Fi is turned off by a switch or a key of the computer. Turn it back on.
installer-network-wifi-off = The Wi-Fi is off.
installer-network-wifi-on = Turn Wi-Fi on
installer-network-connected = Connected
installer-network-joining = Connecting…
installer-network-open = Open, no password
installer-network-protected = Protected by a password
installer-network-enterprise = Enterprise network
installer-network-password = Wi-Fi password
installer-network-show = Show the password
installer-network-hide = Hide the password
installer-network-cancel = Cancel
installer-network-join = Connect
installer-network-hidden = Hidden network…
installer-network-hidden-name = Network name
installer-network-hidden-password = Password (empty if the network is open)
installer-network-wrong-password = Wrong password. Check the capital letters, then try again.
installer-network-short-password = A Wi-Fi password has at least 8 characters.
installer-network-enterprise-refused = This network asks for a company login, which the installer can't do. Pick another network, or plug in a cable.
installer-network-refused = The system refused the connection.
installer-network-timed-out = The network doesn't answer. Try again in a moment.
installer-network-failed = The connection failed. Move closer to the router, then try again.
installer-sherlock-network = The network is for updates. We can install without it.
installer-sherlock-network-required = Without a network, I can't download the system. A cable, or your Wi-Fi?

installer-disk-title = How do you want to install SherlockOS?
installer-disk-text = Pick the disk, then how to install it.
installer-disk-none = No usable disk was found.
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

installer-account-title = Who's going to use this computer?
installer-account-text = This account manages the computer. You can add others later.
installer-account-full-name = Full name
installer-account-user = User name
installer-account-password = Password
installer-account-confirm = Confirm the password
installer-account-no-name = Type your name.
installer-account-bad-user = Lowercase letters, digits and dashes, starting with a letter.
installer-account-short = At least 6 characters.
installer-account-differ = The two passwords don't match.
installer-sherlock-account = Keep this password in mind: you'll need it each time you log in.

installer-summary-title = Ready to install?
installer-summary-text = Check before you install. Nothing has been written yet.
installer-summary-destructive = What will be erased
installer-summary-erase = Every partition of { $disk } will be deleted.
installer-summary-settings = Settings
installer-summary-language = Language
installer-summary-keyboard = Keyboard
installer-summary-account = Account
installer-summary-disk = Disk
installer-sherlock-summary = Last check. Then I'll take care of everything.

installer-installing-title = Installing SherlockOS
installer-installing-text = SherlockOS is being installed. Keep the computer plugged in.
installer-step-check = Checking the disk
installer-step-shrink = Shrinking Windows to make room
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

installer-done-title = All set!
installer-done-text = SherlockOS is installed. Remove the key, then restart.
installer-sherlock-done = Well done! See you after the restart.

# The layout of the first start (lot S-21d).
installer-next = Next
installer-yes = Yes
installer-language-fr-detail = Français — France
installer-language-en-detail = English — United States
installer-disk-mode-erase = Erase everything
installer-disk-mode-beside = Next to Windows
installer-disk-erase-windows = Windows and all its files will be erased.
installer-disk-erase-data = Everything on this disk will be erased.
installer-disk-legend = { $name } · { $size }
installer-disk-free = Free
installer-disk-other = Other
installer-disk-windows-system = Windows (system)

# Next to Windows (lot S-21f, ADR 0049).
installer-beside-probing = Checking Windows…
installer-beside-failed = Windows can't be read: { $message }
installer-beside-bitlocker = Windows is encrypted with BitLocker. In Windows, suspend BitLocker, then start the installation again.
installer-beside-hibernated = Windows is hibernated or uses fast startup. In Windows, turn fast startup off, then shut it down completely.
installer-beside-unclean = Windows needs to check its disk first. In Windows, run chkdsk, then shut it down completely.
installer-beside-no-room = There isn't enough room next to Windows for SherlockOS.
installer-beside-no-size = Pick how much room Windows keeps.
installer-beside-sizes = Windows: { $windows } · SherlockOS: { $sherlockos }
installer-beside-advised = Advised: { $size } for SherlockOS.
installer-beside-shrink = The Windows partition will shrink to { $size }. Back up your important files first. The next time Windows starts, it checks its disk once: this is normal.
installer-summary-shrink = The Windows partition will shrink to { $size }.

# Encryption (lot S-21g, ADR 0050).
installer-encrypt = Encrypt the disk
installer-encrypt-why = Protects your files if the computer is lost or stolen.
installer-encrypt-on = Protects your files if the computer is lost or stolen. Your password will be asked at each start, and you'll get a recovery key at the end.
installer-summary-encryption = Encryption
installer-summary-encrypted = Yes, with your password
installer-summary-not-encrypted = No
installer-step-encrypt = Encrypting the disk
installer-recovery-title = Your recovery key
installer-recovery-text = Write it down and keep it safe, away from the computer: it opens the disk if you forget your password. It won't be shown again.
