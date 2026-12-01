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
installer-keyboard-text = Pick your keyboard layout, then type a few letters in the field to check it.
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

installer-disk-title = Where should SherlockOS go?
installer-disk-text = Pick the disk, then whether to erase it whole or keep Windows next to SherlockOS.
installer-disk-none = I can't find a disk to install SherlockOS on. The install key itself is never offered.
installer-disk-raid = Your NVMe disk isn't there? Intel's RAID mode (RST or VMD) hides it from Linux.
installer-disk-raid-fix = Restart into the BIOS settings (often F2 or Delete at startup). Set "SATA Mode" to AHCI, or turn off "VMD Controller". Save, then start from the key again.
installer-disk-raid-windows = Is Windows installed? Prepare it first, or it won't start any more: suspend BitLocker if it is on, then type { "bcdedit /set {current} safeboot minimal" } in an administrator terminal. Change the setting, let Windows start in safe mode, type { "bcdedit /deletevalue {current} safeboot" } and restart.
installer-disk-windows = Windows is installed on this disk.
installer-disk-blank = Empty disk
installer-disk-removable = Removable disk
installer-disk-partitions = { $count ->
    [one] 1 partition
   *[other] { $count } partitions
}
installer-disk-before = Now
installer-disk-after = After the installation
installer-disk-too-small = This disk is too small: it needs at least { $size }.
installer-disk-choose = Pick a disk to continue.
installer-sherlock-disk = Nothing is erased now: I'll ask you again before writing anything.

installer-account-title = Who's going to use this computer?
installer-account-text = This account can do everything on the computer: install software, change the settings. You can add other accounts later.
installer-account-full-name = Your first and last name
installer-account-user = User name (to log in)
installer-account-password = Password
installer-account-confirm = Type the password again
installer-account-no-name = Type your name.
installer-account-bad-user = The user name: lowercase letters without accents, digits and dashes, starting with a letter.
installer-account-short = The password needs at least 6 characters.
installer-account-differ = The two passwords don't match.
installer-sherlock-account = Remember this password well: it opens your session and guards the important settings.

installer-summary-title = Ready to install?
installer-summary-text = Read it over before you start. Nothing has changed on your disk yet.
installer-summary-destructive = What will be erased
installer-summary-erase = The whole disk { $disk } will be erased, with all its files and systems.
installer-summary-settings = Settings
installer-summary-language = Language
installer-summary-keyboard = Keyboard
installer-summary-account = Account
installer-summary-disk = Disk
installer-sherlock-summary = Last check. Then I'll take care of everything.

installer-installing-title = Installing SherlockOS
installer-installing-text = It takes a few minutes. Don't remove the key or turn the computer off.
installer-step-check = Checking the disk
installer-step-index = Reading SherlockOS's signed repository
installer-step-shrink = Shrinking Windows to make room
installer-step-partition = Creating the partitions
installer-step-format-efi = Preparing startup
installer-step-write-system = Installing the system
installer-step-identity = Giving the disk its identifiers
installer-step-mount = Opening the new system
installer-step-configure = Language, keyboard and time zone
installer-step-account = Creating your account
installer-step-keyring = Security keys of the updates
installer-step-drivers = Your machine's drivers
installer-step-initramfs = Preparing the system's startup
installer-step-bootloader = Installing the startup menu
installer-step-finish = Finishing
installer-failed = The installation stopped: { $message }
installer-sherlock-installing = I'm installing everything. It takes a few minutes.
installer-sherlock-failed = Sorry, something got stuck. The log is in /var/log/sherlockos-install.log.

installer-done-title = All set!
installer-done-text = SherlockOS is installed. Click “Restart”, then remove the key when the screen goes dark.
installer-sherlock-done = Well done! See you after the restart.

# The layout of the first start (lot S-21d).
installer-next = Next
installer-yes = Yes
installer-language-fr-detail = Français — France
installer-language-en-detail = English — United States
installer-disk-mode-erase = Erase the whole disk
installer-disk-mode-beside = Keep Windows next to it
installer-disk-erase-windows = Windows and every file on this disk will be erased. Back up what you want to keep before you go on.
installer-disk-erase-data = Everything on this disk will be erased: files, photos, other systems. Back up what you want to keep before you go on.
installer-disk-legend = { $name } · { $size }
installer-disk-free = Free
installer-disk-other = Other data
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
installer-encrypt-why = Protects your files if the computer is lost or stolen: without your password, nobody can read them.
installer-encrypt-on = Without your password, nobody can read your files, even with the disk taken out. You'll type it at each start. At the end, I give you a recovery key to write down, for the day you forget it.
installer-summary-encryption = Encryption
installer-summary-encrypted = Yes, with your password
installer-summary-not-encrypted = No
installer-step-encrypt = Encrypting the disk
installer-recovery-title = Your recovery key
installer-recovery-text = Write it down and keep it safe, away from the computer: it opens the disk if you forget your password. It won't be shown again.

# The computer's name and the texts read again (lot S-21k).
installer-install-erase = Erase and install
installer-account-hostname = Computer name
installer-account-hostname-help = Its name on the network. Letters without accents, digits and dashes.
installer-account-bad-hostname = The computer name: lowercase letters without accents, digits and dashes, 63 at most, no dash at the start or the end.
installer-summary-hostname = Computer

# The page « Modules » (lot S-30d, ADR 0060): what is installed with the base. The modules' names
# and what they bring are in modules.ftl.
installer-modules-title = What should be installed?
installer-modules-text = The base is always there: the desktop, Evidence, Control Room, Sherlock, Firefox and Kitty. Check what you use: you can add or remove them later in Control Room.
installer-sherlock-modules = Don't worry: a module can be added or removed at any time, in Control Room.
installer-module-size = About { $size } to download
installer-summary-modules = Modules
installer-summary-base-alone = The base alone
installer-summary-modules-image = Those of the key
