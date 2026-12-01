//! The modules of SherlockOS (ADR 0060, `docs/modules.md`), as the installer and Control Room
//! show them: their ids, the ids of `distro/modules/<id>.conf` and of `sherlockos-update module`,
//! their names and what they bring (`locales/<lang>/modules.ftl`).

use crate::i18n::Tr;

/// A module, or an option of one (WPS Office, of Office).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Module {
    Office,
    /// WPS Office: proprietary, from Flathub, an option of Office.
    OfficeWps,
    Gaming,
    Development,
    Creation,
}

impl Module {
    /// In the order the pages list them: an option right after its module.
    pub const ALL: [Self; 5] = [
        Self::Office,
        Self::OfficeWps,
        Self::Gaming,
        Self::Development,
        Self::Creation,
    ];

    /// Its id: the name of its description, of its unit's instance (`add-<id>`).
    pub fn id(self) -> &'static str {
        match self {
            Self::Office => "office",
            Self::OfficeWps => "office-wps",
            Self::Gaming => "gaming",
            Self::Development => "development",
            Self::Creation => "creation",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// The module an option belongs to.
    pub fn parent(self) -> Option<Self> {
        match self {
            Self::OfficeWps => Some(Self::Office),
            _ => None,
        }
    }

    /// « Bureautique ».
    pub fn name(self) -> Tr {
        match self {
            Self::Office => Tr("module-office"),
            Self::OfficeWps => Tr("module-office-wps"),
            Self::Gaming => Tr("module-gaming"),
            Self::Development => Tr("module-development"),
            Self::Creation => Tr("module-creation"),
        }
    }

    /// What it brings, in a sentence.
    pub fn about(self) -> Tr {
        match self {
            Self::Office => Tr("module-office-about"),
            Self::OfficeWps => Tr("module-office-wps-about"),
            Self::Gaming => Tr("module-gaming-about"),
            Self::Development => Tr("module-development-about"),
            Self::Creation => Tr("module-creation-about"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_module_has_an_id_a_name_and_what_it_brings() {
        for module in Module::ALL {
            assert_eq!(Module::from_id(module.id()), Some(module));
            assert_ne!(module.name().get(), module.name().key(), "{module:?}");
            assert_ne!(module.about().get(), module.about().key(), "{module:?}");
        }
        assert_eq!(Module::Office.name().get(), "Bureautique");
        assert_eq!(Module::from_id("unknown"), None);
        assert_eq!(Module::OfficeWps.parent(), Some(Module::Office));
    }
}
