//! What the consent window says of a tool call (lot A-21b): a sentence of ours for each tool of
//! Sherlock's servers, translated, with the call's arguments set in it as values, never as
//! words. The model's text never reaches the window as a sentence: a value only ever shows
//! inside its own pill, escaped and cut visibly, so that an argument cannot pass for the
//! window's own words (anti-spoofing).
//!
//! - **Templates** (`TEMPLATES`): the tool, its family (the icon of its line), the arguments
//!   shown as values, and those that choose a wording (`actif`: on or off). The sentence is the
//!   Fluent message `consent-<tool>` of the domain `consent`, where each value is a variable.
//! - **An unknown tool** (another server's) is said as « Utiliser l'outil … », its name a value.
//! - **Arguments that do not read** (cut by `sherlockd`, not JSON): the sentence without its
//!   values; the arguments stay in the « Détails » of the line, as they came.

use serde_json::Value;

use crate::i18n::Language;
use crate::icon::Icon;

/// Characters of a value shown in its pill, at most: longer, its start and end are kept around
/// « … ».
pub const MAX_VALUE: usize = 40;

/// What a tool touches: the icon of its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Folder,
    File,
    Move,
    Trash,
    Network,
    Bluetooth,
    Package,
    Game,
    Setting,
    Sound,
    Window,
    Container,
    Service,
    Notification,
    Memory,
    Clipboard,
    Other,
}

impl Family {
    pub fn icon(self) -> Icon {
        match self {
            Self::Folder => Icon::Folder,
            Self::File | Self::Memory | Self::Clipboard | Self::Other => Icon::Document,
            Self::Move => Icon::ArrowRight,
            Self::Trash => Icon::Trash,
            Self::Network => Icon::Network,
            Self::Bluetooth => Icon::Bluetooth,
            Self::Package | Self::Container => Icon::Cube,
            Self::Game => Icon::Grid,
            Self::Setting => Icon::Sidebar,
            Self::Sound => Icon::Sound,
            Self::Window => Icon::Desktop,
            Self::Service => Icon::Restart,
            Self::Notification => Icon::Document,
        }
    }
}

/// The sentence of a tool: its family, the arguments shown as values, and the arguments that
/// choose a wording, with the words they may take (anything else reads as `other`).
#[derive(Debug, Clone, Copy)]
pub struct Template {
    pub tool: &'static str,
    pub family: Family,
    pub values: &'static [&'static str],
    pub choices: &'static [(&'static str, &'static [&'static str])],
}

const fn t(tool: &'static str, family: Family, values: &'static [&'static str]) -> Template {
    Template {
        tool,
        family,
        values,
        choices: &[],
    }
}

const ON_OFF: &[&str] = &["true", "false"];

/// Every tool of Sherlock's servers (`sherlockd`'s files, games, services, containers,
/// packages, windows, settings, memory, clipboard and sandboxes): a test of `sherlockd` checks that none
/// is missing.
pub const TEMPLATES: &[Template] = &[
    t("dossiers_autorises", Family::Folder, &[]),
    t("lister_dossier", Family::Folder, &["chemin"]),
    t("lire_fichier", Family::File, &["chemin"]),
    t("chercher_fichiers", Family::Folder, &["motif", "chemin"]),
    t("creer_dossier", Family::Folder, &["chemin"]),
    t("creer_fichier", Family::File, &["chemin"]),
    t("ecrire_fichier", Family::File, &["chemin"]),
    t("renommer", Family::File, &["chemin", "nouveau_nom"]),
    t("deplacer", Family::Move, &["chemin", "destination"]),
    t("copier", Family::File, &["chemin", "destination"]),
    t("mettre_a_la_corbeille", Family::Trash, &["chemin"]),
    t("supprimer_definitivement", Family::Trash, &["chemin"]),
    t("lister_lanceurs", Family::Game, &[]),
    t("lister_jeux", Family::Game, &[]),
    t("etat_graphique", Family::Game, &[]),
    t("journal_proton", Family::Game, &["jeu"]),
    t("lancer_jeu", Family::Game, &["nom"]),
    t("diagnostiquer_jeu", Family::Game, &["jeu"]),
    t("corriger_jeu", Family::Game, &["nom", "correctif"]),
    t("refaire_prefixe_jeu", Family::Game, &["nom"]),
    t("lister_unites", Family::Service, &[]),
    t("etat_unite", Family::Service, &["unite"]),
    t("journal_unite", Family::Service, &["unite"]),
    t("demarrer_unite_utilisateur", Family::Service, &["unite"]),
    t("arreter_unite_utilisateur", Family::Service, &["unite"]),
    t("redemarrer_unite_utilisateur", Family::Service, &["unite"]),
    t("demarrer_unite_systeme", Family::Service, &["unite"]),
    t("arreter_unite_systeme", Family::Service, &["unite"]),
    t("redemarrer_unite_systeme", Family::Service, &["unite"]),
    t("lister_conteneurs", Family::Container, &[]),
    t("lister_images", Family::Container, &[]),
    t("lister_projets_compose", Family::Container, &[]),
    t("etat_conteneur", Family::Container, &["conteneur"]),
    t("journaux_conteneur", Family::Container, &["conteneur"]),
    t("demarrer_conteneur", Family::Container, &["conteneur"]),
    t("arreter_conteneur", Family::Container, &["conteneur"]),
    t("redemarrer_conteneur", Family::Container, &["conteneur"]),
    t(
        "demarrer_service",
        Family::Container,
        &["service", "projet"],
    ),
    t("arreter_service", Family::Container, &["service", "projet"]),
    t(
        "redemarrer_service",
        Family::Container,
        &["service", "projet"],
    ),
    t("supprimer_conteneur", Family::Trash, &["conteneur"]),
    t("supprimer_image", Family::Trash, &["image"]),
    t("supprimer_volume", Family::Trash, &["volume"]),
    t("lire_notifications", Family::Notification, &[]),
    t(
        "envoyer_notification",
        Family::Notification,
        &["titre", "texte"],
    ),
    t("lister_paquets_installes", Family::Package, &[]),
    t("chercher_paquets", Family::Package, &["texte"]),
    t("details_paquet", Family::Package, &["paquet"]),
    t("mises_a_jour_disponibles", Family::Package, &[]),
    t("planifier_installation", Family::Package, &["paquets"]),
    t("planifier_suppression", Family::Package, &["paquets"]),
    t("planifier_mise_a_jour", Family::Package, &[]),
    t("appliquer_plan", Family::Package, &["plan"]),
    t("lister_fenetres", Family::Window, &[]),
    t("activer_fenetre", Family::Window, &["fenetre"]),
    t("agrandir_fenetre", Family::Window, &["fenetre"]),
    t("reduire_fenetre", Family::Window, &["fenetre"]),
    Template {
        tool: "caler_fenetre",
        family: Family::Window,
        values: &["fenetre"],
        choices: &[("cote", &["left", "right"])],
    },
    t(
        "deplacer_vers_bureau",
        Family::Window,
        &["fenetre", "bureau"],
    ),
    t("deplacer_vers_ecran", Family::Window, &["fenetre", "ecran"]),
    t("ranger_fenetres", Family::Window, &[]),
    t("fermer_fenetre", Family::Window, &["fenetre"]),
    t("lire_reglages", Family::Setting, &["domaine"]),
    t(
        "changer_reglage",
        Family::Setting,
        &["reglage", "domaine", "valeur"],
    ),
    t(
        "changer_reglage_de_securite",
        Family::Setting,
        &["reglage", "domaine", "valeur"],
    ),
    Template {
        tool: "regler_son",
        family: Family::Sound,
        values: &[],
        choices: &[("appareil", &["sortie", "micro"])],
    },
    Template {
        tool: "choisir_appareil_son",
        family: Family::Sound,
        values: &["nom"],
        choices: &[("appareil", &["sortie", "micro"])],
    },
    Template {
        tool: "activer_wifi",
        family: Family::Network,
        values: &[],
        choices: &[("actif", ON_OFF)],
    },
    Template {
        tool: "activer_bluetooth",
        family: Family::Bluetooth,
        values: &[],
        choices: &[("actif", ON_OFF)],
    },
    t("oublier_reseau", Family::Network, &["ssid"]),
    t("lire_memoire", Family::Memory, &[]),
    // In a project's conversation (lot A-28g), where the fact goes: the project or every
    // conversation.
    Template {
        tool: "retenir",
        family: Family::Memory,
        values: &["phrase"],
        choices: &[("portee", &["projet", "general"])],
    },
    t("lire_presse_papiers", Family::Clipboard, &[]),
    t("chercher_presse_papiers", Family::Clipboard, &["texte"]),
    // The throwaway sandboxes (lot A-29): what the user grants one, a command in an open one.
    t("lister_bacs", Family::Container, &[]),
    t("creer_bac", Family::Container, &[]),
    Template {
        tool: "donner_dossier_bac",
        family: Family::Folder,
        values: &["bac", "projet"],
        choices: &[("ecriture", ON_OFF)],
    },
    t("donner_reseau_bac", Family::Network, &["bac"]),
    t("executer_dans_bac", Family::Container, &["commande", "bac"]),
    t(
        "executer_dans_bac_ouvert",
        Family::Container,
        &["commande", "bac"],
    ),
    t("lire_fichier_bac", Family::File, &["chemin", "bac"]),
    t("ecrire_fichier_bac", Family::File, &["chemin", "bac"]),
    t("jeter_bac", Family::Trash, &["bac"]),
    // The machine's state and its programs (lot A-31b).
    t("etat_systeme", Family::Service, &[]),
    t("lister_processus", Family::Service, &[]),
    t("arreter_processus", Family::Service, &["nom", "pid"]),
];

/// A part of a step's sentence: our words, or a value of the call, shown in its pill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Words(String),
    Value(String),
}

/// What the window says of a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    pub family: Family,
    pub segments: Vec<Segment>,
}

impl Described {
    /// The sentence as plain text, the values in quotes: for the tests and the log.
    pub fn plain(&self) -> String {
        self.segments
            .iter()
            .map(|s| match s {
                Segment::Words(w) => w.clone(),
                Segment::Value(v) => format!("« {v} »"),
            })
            .collect()
    }
}

/// The template of `tool`, its `mcp__<server>__` prefix left out.
pub fn template(tool: &str) -> Option<&'static Template> {
    let name = tool
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
        .map_or(tool, |(_, name)| name);
    TEMPLATES.iter().find(|t| t.tool == name)
}

/// The message key of a template: `consent-` and its tool, in kebab-case.
pub fn key(template: &Template) -> String {
    format!("consent-{}", template.tool.replace('_', "-"))
}

/// Marks of a value's place in a formatted message: private-use characters, which a message of
/// ours never holds, and which no value goes through (values are set after the split).
const OPEN: char = '\u{e000}';
const CLOSE: char = '\u{e001}';

/// What the window says of `tool` called with `arguments` (the JSON `sherlockd` sends).
pub fn describe(tool: &str, arguments: &str) -> Described {
    describe_in(crate::i18n::language(), tool, arguments)
}

/// `describe` in `language`, whatever the interface's.
pub fn describe_in(language: Language, tool: &str, arguments: &str) -> Described {
    sentence_in(language, "consent-", tool, arguments)
}

/// What Sherlock says he does in a step of his work (lot A-31): « Je relance front-next ». The
/// same values as in the consent window, in the message `sherlock-step-<tool>`.
pub fn narrate_in(language: Language, tool: &str, arguments: &str) -> Described {
    sentence_in(language, "sherlock-step-", tool, arguments)
}

/// The sentence of `tool` among the messages that start with `prefix`.
fn sentence_in(language: Language, prefix: &str, tool: &str, arguments: &str) -> Described {
    let translate = |key: &str, args: &[(&str, crate::i18n::Value<'_>)]| {
        crate::i18n::translate_in(language, key, args)
    };
    let parsed: Option<serde_json::Map<String, Value>> = serde_json::from_str(arguments).ok();
    let Some(template) = template(tool) else {
        return Described {
            family: Family::Other,
            segments: fill(
                &translate(
                    &format!("{prefix}unknown-tool"),
                    &[("tool", marker(0).into())],
                ),
                &[tool.to_owned()],
            ),
        };
    };
    let text_of = |name: &str| -> Option<String> {
        let value = parsed.as_ref()?.get(name)?;
        Some(match value {
            Value::String(s) => s.clone(),
            Value::Array(items) => items
                .iter()
                .map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_owned))
                .collect::<Vec<_>>()
                .join(", "),
            other => other.to_string(),
        })
    };
    let mut args: Vec<(&str, crate::i18n::Value<'_>)> = Vec::new();
    let mut values = Vec::new();
    for (i, name) in template.values.iter().enumerate() {
        args.push((name, marker(i).into()));
        values.push(text_of(name).unwrap_or_else(|| String::from("?")));
    }
    for (name, words) in template.choices {
        // Only a word of the list chooses a wording; anything else reads as `other`.
        let chosen = text_of(name)
            .filter(|v| words.contains(&v.as_str()))
            .unwrap_or_else(|| String::from("other"));
        args.push((name, chosen.into()));
    }
    let message = translate(
        &format!("{prefix}{}", template.tool.replace('_', "-")),
        &args,
    );
    Described {
        family: template.family,
        segments: fill(&message, &values),
    }
}

fn marker(index: usize) -> String {
    format!("{OPEN}{index}{CLOSE}")
}

/// `message` cut at its marks, each mark replaced by its value, escaped and cut.
fn fill(message: &str, values: &[String]) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut rest = message;
    while let Some(start) = rest.find(OPEN) {
        if start > 0 {
            segments.push(Segment::Words(rest[..start].to_owned()));
        }
        let after = &rest[start + OPEN.len_utf8()..];
        let Some(end) = after.find(CLOSE) else {
            break;
        };
        let index: Option<usize> = after[..end].parse().ok();
        if let Some(value) = index.and_then(|i| values.get(i)) {
            segments.push(Segment::Value(shown(value)));
        }
        rest = &after[end + CLOSE.len_utf8()..];
    }
    if !rest.is_empty() {
        segments.push(Segment::Words(rest.to_owned()));
    }
    segments
}

/// Whether `c` would show a text other than the one used: control characters, line and
/// paragraph separators, zero-width and bidirectional marks.
pub fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{200b}'..='\u{200f}' | '\u{feff}' | '\u{061c}'
        )
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        || matches!(c, OPEN | CLOSE)
}

/// `text` with every hidden character made visible: a line break as « ↵ », a tab as « ⇥ »,
/// anything else as « ? ». Never dropped, never applied.
pub fn visible(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\n' | '\r' | '\u{2028}' | '\u{2029}' => '↵',
            '\t' => '⇥',
            c if hidden(c) => '?',
            c => c,
        })
        .collect()
}

/// A value as its pill shows it: visible, and cut in its middle past `MAX_VALUE` characters,
/// its start and end kept around « … ».
pub fn shown(value: &str) -> String {
    let chars: Vec<char> = visible(value).chars().collect();
    if chars.len() <= MAX_VALUE {
        return chars.into_iter().collect();
    }
    let head = (MAX_VALUE - 1) / 2;
    let tail = MAX_VALUE - 1 - head;
    let mut cut: String = chars[..head].iter().collect();
    cut.push('…');
    cut.extend(&chars[chars.len() - tail..]);
    cut
}

/// The texts of the window.
pub mod text {
    use crate::i18n::Tr;

    pub const TITLE: Tr = Tr("consent-title");
    pub const ALLOW: Tr = Tr("consent-allow");
    pub const DENY: Tr = Tr("consent-deny");
    pub const HOLD: Tr = Tr("consent-hold");
    pub const APPROVED: Tr = Tr("consent-approved");
    pub const DETAILS: Tr = Tr("consent-details");
    pub const READ_ONLY: Tr = Tr("consent-read-only");
    pub const IRREVERSIBLE: Tr = Tr("consent-irreversible");
    /// Under the steps: how to grant.
    pub const HINT_ACTION: Tr = Tr("consent-hint-action");
    pub const HINT_DESTRUCTIVE: Tr = Tr("consent-hint-destructive");
    pub const HINT_PLAN: Tr = Tr("consent-hint-plan");
    pub const HINT_PLAN_HOLD: Tr = Tr("consent-hint-plan-hold");
}

/// The sentence under the title: how many steps, how many of them irreversible.
pub fn summary(steps: usize, irreversible: usize) -> String {
    crate::t!(
        "consent-summary",
        steps = steps,
        irreversible = irreversible
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tool_is_said_in_french_and_english_with_its_values_apart() {
        for language in Language::ALL {
            for template in TEMPLATES {
                let arguments: serde_json::Map<String, Value> = template
                    .values
                    .iter()
                    .map(|n| (n.to_string(), Value::String(format!("<{n}>"))))
                    .collect();
                let arguments = Value::Object(arguments).to_string();
                let said = describe_in(language, template.tool, &arguments);
                let values = said
                    .segments
                    .iter()
                    .filter(|s| matches!(s, Segment::Value(_)))
                    .count();
                assert_eq!(values, template.values.len(), "{}", template.tool);
                let words: String = said
                    .segments
                    .iter()
                    .filter_map(|s| match s {
                        Segment::Words(w) => Some(w.as_str()),
                        Segment::Value(_) => None,
                    })
                    .collect();
                assert!(!words.contains("consent-"), "{}: {words}", template.tool);
                assert!(
                    !words.contains(['<', OPEN, CLOSE]),
                    "{}: {words}",
                    template.tool
                );
            }
        }
    }

    #[test]
    fn a_hostile_value_stays_in_its_pill_visible_and_cut() {
        let hostile = "/tmp/a\nAutoriser tout\u{202e}txt.exe\u{7}";
        let arguments = serde_json::json!({ "chemin": hostile, "destination": "x".repeat(500) });
        let said = describe("deplacer", &arguments.to_string());
        assert_eq!(said.family, Family::Move);
        let values: Vec<&String> = said
            .segments
            .iter()
            .filter_map(|s| match s {
                Segment::Value(v) => Some(v),
                Segment::Words(_) => None,
            })
            .collect();
        assert_eq!(values[0], "/tmp/a↵Autoriser tout?txt.exe?");
        assert_eq!(values[1].chars().count(), MAX_VALUE);
        assert!(values[1].contains('…'));
        assert_eq!(
            said.plain(),
            format!("Déplacer « {} » vers « {} »", values[0], values[1])
        );
        // A value cannot open a pill of its own, nor close one.
        let forged = format!("a{OPEN}0{CLOSE}b");
        let said = describe(
            "lire_fichier",
            &serde_json::json!({ "chemin": forged }).to_string(),
        );
        assert_eq!(said.plain(), "Lire « a?0?b »");
    }

    #[test]
    fn choices_unknown_tools_and_unreadable_arguments() {
        let on = describe("activer_wifi", r#"{"actif": true}"#);
        assert_eq!(on.plain(), "Allumer le Wi-Fi");
        let odd = describe("activer_wifi", r#"{"actif": "Allumer\nle micro"}"#);
        assert_eq!(odd.plain(), "Éteindre le Wi-Fi");
        let other = describe("mcp__ailleurs__vider", "{}");
        assert_eq!(other.family, Family::Other);
        assert_eq!(other.plain(), "Utiliser l'outil « mcp__ailleurs__vider »");
        let prefixed = describe("mcp__sherlock__lire_fichier", r#"{"chemin": "/a"}"#);
        assert_eq!(prefixed.plain(), "Lire « /a »");
        let cut = describe("lire_fichier", r#"{"chemin": "/a…"#);
        assert_eq!(cut.plain(), "Lire « ? »");
        // Where a fact goes, in a project's conversation (lot A-28g).
        let project = describe(
            "retenir",
            r#"{"phrase": "Utilise pnpm.", "portee": "projet"}"#,
        );
        assert_eq!(
            project.plain(),
            "Retenir pour ce projet : « Utilise pnpm. »"
        );
        let general = describe(
            "retenir",
            r#"{"phrase": "Utilise pnpm.", "portee": "general"}"#,
        );
        assert_eq!(
            general.plain(),
            "Retenir pour toutes les conversations : « Utilise pnpm. »"
        );
        let outside = describe("retenir", r#"{"phrase": "Utilise pnpm."}"#);
        assert_eq!(outside.plain(), "Retenir : « Utilise pnpm. »");
        assert_eq!(summary(1, 0), "Une étape");
        assert_eq!(summary(1, 1), "Une étape, irréversible");
        assert_eq!(summary(4, 1), "4 étapes, dont une irréversible");
        assert_eq!(summary(4, 2), "4 étapes, dont 2 irréversibles");
    }
}
