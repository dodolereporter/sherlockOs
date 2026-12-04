# « Rendre compatible » (lot J-30): why a game fails under Proton, and the fixes Sherlock offers.

games-compat-cause-no-log = There is no Proton log: why the game fails is not known yet.
games-compat-cause-vc-runtime = Microsoft's Visual C++ libraries are missing.
games-compat-cause-dotnet = .NET Framework is missing.
games-compat-cause-d3dcompiler = DirectX's shader compiler (d3dcompiler_47) is missing.
games-compat-cause-dxvk = DXVK cannot use the graphics card.
games-compat-cause-vkd3d = VKD3D, the DirectX 12 layer, fails.
games-compat-cause-vulkan-loader = Vulkan is not installed on the system.
games-compat-cause-wrong-gpu = The game runs on the integrated chip instead of the NVIDIA card.
games-compat-cause-anticheat-runtime = The game's anti-cheat needs a Steam module that is not installed.
games-compat-cause-anticheat-blocked = This game's anti-cheat refuses Linux. Getting around it would put your account at risk.
games-compat-cause-broken-prefix = The game's Windows folder (its Proton prefix) is damaged.
games-compat-cause-documents-link = The game's Documents are not linked to your Documents folder.
games-compat-cause-shader-cache = The game's shader cache is very large or damaged.
games-compat-cause-crash = The game crashes while it runs.

games-compat-fix-tool = Try another version of Proton
games-compat-fix-runtime = Install Steam's official anti-cheat module
games-compat-fix-options-wined3d = Use WineD3D instead of DXVK
games-compat-fix-options-no-sync = Turn off esync and fsync
games-compat-fix-options-dx11 = Start the game in DirectX 11
games-compat-fix-options-offload = Start the game on the NVIDIA card
games-compat-fix-options-log = Write the Proton log at the next start
games-compat-fix-options-restore = Put back the previous launch options
games-compat-fix-redist-vcrun2022 = Install Visual C++ in the game's prefix
games-compat-fix-redist-dotnet48 = Install .NET Framework 4.8 in the game's prefix
games-compat-fix-redist-d3dcompiler-47 = Install d3dcompiler_47 in the game's prefix
games-compat-fix-protontricks = Install protontricks, which adds what the prefix lacks
games-compat-fix-shader-cache = Put the shader cache aside
games-compat-fix-prefix = Make the prefix again, the old one kept aside
games-compat-fix-documents = Link the game's Documents to yours

games-compat-verdict-fixable = Some fixes may help. Nothing changes without your consent.
games-compat-verdict-outside = The problem comes from the system, not the game.
games-compat-verdict-blocked = This game cannot run on Linux because of its anti-cheat.
games-compat-verdict-unknown = I find no known cause.
