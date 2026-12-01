//! The modules a plan may choose (ADR 0060, `docs/modules.md`): their meta-packages, installed
//! by the same `pacstrap` as the base, from the index's release; WPS Office, an option of Office,
//! from Flathub once the packages are in. The ids are those of `distro/modules/<id>.conf`.

/// A module or an option the engine knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Module {
    pub id: &'static str,
    /// Its meta-package; none for an option from Flathub.
    pub package: Option<&'static str>,
    /// The module an option belongs to.
    pub option_of: Option<&'static str>,
    /// Its Flathub application, for an option.
    pub flatpak: Option<&'static str>,
    /// What it downloads and takes installed, in MiB, beyond the base: ADR 0060's estimate from
    /// Arch's databases at the date of the archive (pacman is the measure).
    pub download_mib: u64,
    pub installed_mib: u64,
}

const fn module(id: &'static str, package: &'static str, download: u64, installed: u64) -> Module {
    Module {
        id,
        package: Some(package),
        option_of: None,
        flatpak: None,
        download_mib: download,
        installed_mib: installed,
    }
}

/// The modules, then the options, in the order the installer shows them.
pub const MODULES: [Module; 5] = [
    module("office", "sherlockos-module-office", 233, 847),
    module("gaming", "sherlockos-module-gaming", 152, 559),
    module("development", "sherlockos-module-development", 195, 781),
    module("creation", "sherlockos-module-creation", 428, 1805),
    Module {
        id: "office-wps",
        package: None,
        option_of: Some("office"),
        flatpak: Some("com.wps.Office"),
        download_mib: 0,
        installed_mib: 0,
    },
];

/// NVIDIA's 32-bit libraries: with Gaming on a machine whose driver is NVIDIA's, in the same
/// transaction (ADR 0060); 118 MiB downloaded, 576 installed.
pub const NVIDIA_32: &str = "lib32-nvidia-utils";
pub const NVIDIA_32_MIB: (u64, u64) = (118, 576);

/// The packages the disk's list names for the systems installed before the modules (lot S-30a:
/// Office, Development and the game scheduler): left out, the modules chosen put in their place.
const OLD_SET: [&str; 1] = ["sherlockos-game-scheduler"];

pub fn find(id: &str) -> Option<&'static Module> {
    MODULES.iter().find(|m| m.id == id)
}

/// Whether the hardware's packages are NVIDIA's driver.
pub fn nvidia(hardware: &[String]) -> bool {
    hardware.iter().any(|p| p.starts_with("nvidia-open"))
}

/// What `pacstrap` installs: the disk's list without the modules it names, the modules chosen
/// (`modules`, checked ids), the machine's packages, and NVIDIA's 32-bit libraries with Gaming.
pub fn packages(list: &[String], modules: &[String], hardware: &[String]) -> Vec<String> {
    let mut packages: Vec<String> = list
        .iter()
        .filter(|p| !p.starts_with("sherlockos-module-") && !OLD_SET.contains(&p.as_str()))
        .cloned()
        .collect();
    for id in modules {
        if let Some(package) = find(id).and_then(|m| m.package) {
            packages.push(package.to_owned());
        }
    }
    packages.extend(hardware.iter().cloned());
    if modules.iter().any(|m| m == "gaming") && nvidia(hardware) {
        packages.push(NVIDIA_32.to_owned());
    }
    packages
}

/// The room the modules take beyond `source::SYSTEM_BYTES`, which counts the disk's list of the
/// systems installed before them (Office and Development included) and NVIDIA's driver: Gaming
/// with NVIDIA's 32-bit libraries, and Creation.
pub fn extra_bytes(modules: &[String]) -> u64 {
    let mib: u64 = modules
        .iter()
        .map(|id| match id.as_str() {
            "gaming" => find(id).map_or(0, |m| m.installed_mib) + NVIDIA_32_MIB.1,
            "creation" => find(id).map_or(0, |m| m.installed_mib),
            _ => 0,
        })
        .sum();
    mib << 20
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_modules_chosen_take_the_place_of_the_list_s() {
        let list = strings(&[
            "sherlockos-base",
            "sherlockos-module-office",
            "sherlockos-module-development",
            "sherlockos-game-scheduler",
            "linux",
        ]);
        let nvidia = strings(&["nvidia-open", "nvidia-open-lts"]);
        let none = packages(&list, &[], &[]);
        assert_eq!(none, strings(&["sherlockos-base", "linux"]));
        let chosen = packages(
            &list,
            &strings(&["office", "gaming", "office-wps"]),
            &nvidia,
        );
        assert_eq!(
            chosen,
            strings(&[
                "sherlockos-base",
                "linux",
                "sherlockos-module-office",
                "sherlockos-module-gaming",
                "nvidia-open",
                "nvidia-open-lts",
                NVIDIA_32,
            ])
        );
        // Gaming without NVIDIA's driver: no 32-bit library of NVIDIA.
        let amd = packages(&list, &strings(&["gaming"]), &[]);
        assert!(!amd.iter().any(|p| p == NVIDIA_32));
        assert_eq!(extra_bytes(&strings(&["office", "development"])), 0);
        assert_eq!(extra_bytes(&strings(&["creation"])), 1805 << 20);
        assert_eq!(find("office-wps").and_then(|m| m.option_of), Some("office"));
        assert!(find("unknown").is_none());
    }
}
