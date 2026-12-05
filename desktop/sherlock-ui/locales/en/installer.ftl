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

installer-keyboard-title = Keyboard layout
installer-keyboard-text = Choose your keyboard layout, then type a few letters to check it.
installer-keyboard-try = Try your keyboard here
installer-sherlock-keyboard = Type a few letters to check, like "qwerty".
installer-keyboard-fr = French (AZERTY)
installer-keyboard-us = English (US, QWERTY)
installer-keyboard-gb = English (UK)
installer-keyboard-de = German (QWERTZ)
installer-keyboard-be = Belgian (AZERTY)
installer-keyboard-ch-fr = Swiss (French)
installer-keyboard-es = Spanish
installer-keyboard-it = Italian

installer-network-title = Connect to the internet
installer-network-text = Pick your Wi-Fi network, or plug in a network cable. You can also install without a network.
installer-network-text-required = Choose your Wi-Fi network or plug in a network cable. The installation downloads the system.
installer-network-wired = Connected to the Internet by cable.
installer-network-wireless = Connected to the Internet over Wi-Fi.
installer-network-required = An Internet connection is required to install SherlockOS.
installer-network-searching = Searching for Wi-Fi networks…
installer-network-unavailable = Wi-Fi is unavailable. Plug in a network cable.
installer-network-no-wifi = This computer has no usable Wi-Fi. Plug in a network cable.
installer-network-hardware-off = Wi-Fi is turned off by a switch or key on the computer. Turn it back on.
installer-network-wifi-off = Wi-Fi is turned off.
installer-network-wifi-on = Turn on Wi-Fi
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
installer-network-short-password = The Wi-Fi password must be at least 8 characters long.
installer-network-enterprise-refused = The installer does not support enterprise networks. Choose another network or plug in a cable.
installer-network-refused = The system refused the connection. Try again.
installer-network-timed-out = The network doesn't answer. Try again in a moment.
installer-network-failed = Unable to connect. Move closer to the router, then try again.
installer-sherlock-network = The network is used for updates. You can install without it.
installer-sherlock-network-required = Without a network, I can't download the system. A cable, or your Wi-Fi?

installer-disk-title = Where should SherlockOS go?
installer-disk-text = Choose the disk, then erase it entirely or keep Windows alongside.
installer-disk-none = No disk is available to install SherlockOS. The installation drive is never offered.
installer-disk-raid = The NVMe disk does not appear? Intel's RAID mode (RST or VMD) hides it from Linux.
installer-disk-raid-fix = Restart the computer and open the BIOS settings (often F2 or Del at startup). Set “SATA Mode” to AHCI or turn off “VMD Controller”. Save, then restart from the drive.
installer-disk-raid-windows = Is Windows installed? Prepare it first, or it won't start any more: suspend BitLocker if it is on, then type { "bcdedit /set {current} safeboot minimal" } in an administrator terminal. Change the setting, let Windows start in safe mode, type { "bcdedit /deletevalue {current} safeboot" } and restart.
installer-disk-windows = Windows is installed on this disk.
installer-disk-blank = Empty disk
installer-disk-removable = Removable disk
installer-disk-partitions = { $count ->
    [one] 1 partition
   *[other] { $count } partitions
}
installer-disk-before = Before the installation
installer-disk-after = After the installation
installer-disk-too-small = This disk is too small: it needs at least { $size }.
installer-disk-choose = Pick a disk to continue.
installer-sherlock-disk = Nothing is erased now: I'll ask you again before writing anything.

installer-account-title = Who's going to use this computer?
installer-account-text = This administrator account can install software and change settings. You can create other accounts later.
installer-account-full-name = Full name
installer-account-user = Username
installer-account-password = Password
installer-account-confirm = Confirm password
installer-account-no-name = Enter your name.
installer-account-bad-user = The username must contain lowercase letters without accents, digits or hyphens, and start with a letter.
installer-account-short = The password must be at least 6 characters long.
installer-account-differ = The passwords do not match.
installer-sherlock-account = Remember this password well: it opens your session and guards the important settings.

installer-summary-title = Ready to install?
installer-summary-text = Check this information before starting the installation. Nothing on the disk has been changed yet.
installer-summary-destructive = What will be erased
installer-summary-erase = The whole disk { $disk } will be erased, with all its files and systems.
installer-summary-settings = Settings
installer-summary-language = Language
installer-summary-keyboard = Keyboard
installer-summary-account = Account
installer-summary-disk = Disk
installer-sherlock-summary = Last check. Then I'll take care of everything.

installer-installing-title = Installing SherlockOS
installer-installing-text = The installation takes a few minutes. Do not remove the drive or turn off the computer.
installer-step-check = Checking the disk
installer-step-index = Verifying the signed SherlockOS repository
installer-step-shrink = Shrinking Windows to make room
installer-step-partition = Creating the partitions
installer-step-format-efi = Preparing startup
installer-step-write-system = Installing the system
installer-step-identity = Identifying the disk
installer-step-mount = Mounting the new system
installer-step-configure = Language, keyboard and time zone
installer-step-account = Creating your account
installer-step-keyring = Security keys of the updates
installer-step-drivers = Computer drivers
installer-step-initramfs = Preparing the system's startup
installer-step-bootloader = Installing the startup menu
installer-step-finish = Finishing
installer-failed = The installation stopped. { $message }
installer-sherlock-installing = I'm installing everything. It takes a few minutes.
installer-sherlock-failed = Sorry, the installation failed. The log is in /var/log/sherlockos-install.log.

installer-done-title = Installation complete
installer-done-text = SherlockOS is installed. Click “Restart”, then remove the drive when the display turns off.
installer-sherlock-done = Well done! See you after the restart.

# The layout of the first start (lot S-21d).
installer-next = Next
installer-yes = Yes
installer-language-fr-detail = Français — France
installer-language-en-detail = English — United States
installer-disk-mode-erase = Erase the whole disk
installer-disk-mode-beside = Keep Windows next to it
installer-disk-erase-windows = Windows and all files on this disk will be erased. Back up your files before you continue.
installer-disk-erase-data = Everything on this disk will be erased: files, photos, other systems. Back up your files before you continue.
installer-disk-legend = { $name } · { $size }
installer-disk-free = Free
installer-disk-other = Other data
installer-disk-windows-system = Windows (system)

# Next to Windows (lot S-21f, ADR 0049).
installer-beside-probing = Analyzing Windows…
installer-beside-failed = Unable to analyze Windows. { $message }
installer-beside-bitlocker = Windows is encrypted with BitLocker. In Windows, suspend BitLocker, then start the installation again.
installer-beside-hibernated = Windows is hibernated or uses fast startup. In Windows, turn fast startup off, then shut it down completely.
installer-beside-unclean = Windows needs to check its disk first. In Windows, run chkdsk, then shut it down completely.
installer-beside-no-room = There isn't enough room next to Windows for SherlockOS.
installer-beside-no-size = Pick how much room Windows keeps.
installer-beside-sizes = Windows: { $windows } · SherlockOS: { $sherlockos }
installer-beside-advised = Advised: { $size } for SherlockOS.
installer-beside-shrink = The Windows partition will be shrunk to { $size }. Back up your important files first. At its next startup, Windows will check its disk. This is normal.
installer-summary-shrink = The Windows partition will shrink to { $size }.

# Encryption (lot S-21g, ADR 0050).
installer-encrypt = Encrypt the disk
installer-encrypt-why = Protects your files if the computer is lost or stolen. Without your password, nobody can read them.
installer-encrypt-on = Files stay unreadable without your password, even if the disk is removed. You will enter it at every startup. At the end, you will get a recovery key to write down in case you forget it.
installer-summary-encryption = Encryption
installer-summary-encrypted = Yes, with your password
installer-summary-not-encrypted = No
installer-step-encrypt = Encrypting the disk
installer-recovery-title = Your recovery key
installer-recovery-text = Write it down and keep it somewhere safe, away from the computer. It unlocks the disk if you forget your password. It will not be shown again.

# The computer's name and the texts read again (lot S-21k).
installer-install-erase = Erase and install
installer-account-hostname = Computer name
installer-account-hostname-help = The computer's name on the network. Lowercase letters without accents, digits and hyphens.
installer-account-bad-hostname = The computer name must be at most 63 characters: lowercase letters without accents, digits or hyphens, with no hyphen at the start or end.
installer-summary-hostname = Computer
