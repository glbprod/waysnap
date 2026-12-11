//! Liste des raccourcis réellement installés, lue dans le bloc waysnap de
//! rc.xml, traduite selon la langue (français ou anglais).

use crate::rcxml;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Fr,
    En,
}

/// Langue des messages : LC_ALL, puis LC_MESSAGES, puis LANG (POSIX).
/// `vals` : ces trois variables dans cet ordre.
pub fn lang_from(vals: [Option<String>; 3]) -> Lang {
    match vals.into_iter().flatten().find(|v| !v.is_empty()) {
        Some(v) if v.starts_with("fr") => Lang::Fr,
        _ => Lang::En,
    }
}

pub fn lang() -> Lang {
    let get = |k| std::env::var(k).ok();
    lang_from([get("LC_ALL"), get("LC_MESSAGES"), get("LANG")])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    /// Touches, par exemple « Super + ← ».
    pub keys: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub title: String,
    pub shortcuts: Vec<Shortcut>,
    /// Explications sous la liste (ou message d'erreur si rien n'est installé).
    pub notes: Vec<String>,
    pub close_hint: String,
    pub installed: bool,
}

/// Valeur d'un attribut `name="..."` dans une balise.
fn attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let mut from = 0;
    while let Some(rel) = tag[from..].find(&needle) {
        let i = from + rel;
        let preceded_by_space = tag[..i].ends_with(char::is_whitespace);
        let v = i + needle.len();
        if preceded_by_space {
            let end = v + tag[v..].find('"')?;
            return Some(
                tag[v..end]
                    .replace("&quot;", "\"")
                    .replace("&apos;", "'")
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&amp;", "&"),
            );
        }
        from = v;
    }
    None
}

/// Une liaison lue dans le bloc : touche et première action.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Bind {
    key: String,
    action: String,
    direction: Option<String>,
    combine: bool,
    command: Option<String>,
    region: Option<String>,
}

fn parse_binds(block: &str) -> Vec<Bind> {
    let c = rcxml::strip_comments(block);
    let mut out = Vec::new();
    let mut rest = c.as_str();
    while let Some(i) = rest.find("<keybind ") {
        rest = &rest[i..];
        let Some(gt) = rest.find('>') else { break };
        let tag = &rest[..gt];
        let body_end = if tag.ends_with('/') {
            gt
        } else {
            rest.find("</keybind>").unwrap_or(rest.len())
        };
        let body = &rest[gt..body_end];
        if let Some(key) = attr(tag, "key") {
            let action_tag = body
                .find("<action ")
                .map(|a| &body[a..a + body[a..].find('>').unwrap_or(body.len() - a)]);
            if let Some(t) = action_tag {
                out.push(Bind {
                    key,
                    action: attr(t, "name").unwrap_or_default(),
                    direction: attr(t, "direction"),
                    combine: attr(t, "combine").is_some_and(|v| v == "yes" || v == "true"),
                    command: attr(t, "command"),
                    region: attr(t, "region"),
                });
            }
        }
        rest = &rest[body_end.max(1)..];
    }
    out
}

fn key_label(key: &str, lang: Lang) -> String {
    let mut parts: Vec<&str> = key.split('-').collect();
    let base = parts.pop().unwrap_or_default();
    let mut labels: Vec<String> = parts
        .into_iter()
        .map(|m| {
            match (m, lang) {
                ("W", _) => "Super",
                ("A", _) => "Alt",
                ("C", _) => "Ctrl",
                ("S", Lang::Fr) => "Maj",
                ("S", Lang::En) => "Shift",
                ("M", _) => "Mod5",
                ("H", _) => "Hyper",
                (other, _) => other,
            }
            .to_string()
        })
        .collect();
    labels.push(match base {
        "Left" => "←".into(),
        "Right" => "→".into(),
        "Up" => "↑".into(),
        "Down" => "↓".into(),
        k if k.starts_with("KP_") => match lang {
            Lang::Fr => format!("Pavé num. {}", &k[3..]),
            Lang::En => format!("Keypad {}", &k[3..]),
        },
        k if k.chars().count() == 1 => k.to_uppercase(),
        k => k.into(),
    });
    labels.join(" + ")
}

fn describe(b: &Bind, lang: Lang) -> String {
    let fr = lang == Lang::Fr;
    match (b.action.as_str(), b.direction.as_deref()) {
        ("SnapToEdge" | "ToggleSnapToEdge", Some(d)) => {
            let place = match (d, fr) {
                ("left", true) => "Moitié gauche",
                ("left", false) => "Left half",
                ("right", true) => "Moitié droite",
                ("right", false) => "Right half",
                ("up", true) => "Moitié haute",
                ("up", false) => "Top half",
                ("down", true) => "Moitié basse",
                ("down", false) => "Bottom half",
                ("up-left", true) => "Quart haut gauche",
                ("up-left", false) => "Top-left quarter",
                ("up-right", true) => "Quart haut droit",
                ("up-right", false) => "Top-right quarter",
                ("down-left", true) => "Quart bas gauche",
                ("down-left", false) => "Bottom-left quarter",
                ("down-right", true) => "Quart bas droit",
                ("down-right", false) => "Bottom-right quarter",
                ("center", true) => "Centrer",
                ("center", false) => "Center",
                (other, _) => other,
            };
            place.to_string()
        }
        ("SnapToRegion" | "ToggleSnapToRegion", _) => {
            let region = b.region.clone().unwrap_or_default();
            match region
                .strip_prefix(rcxml::COLUMN_PREFIX)
                .and_then(|n| n.parse::<u32>().ok())
            {
                Some(n) => {
                    let side = match (n, rcxml::COLUMNS, fr) {
                        (1, _, true) => " (gauche)",
                        (1, _, false) => " (left)",
                        (n, c, true) if n == c => " (droite)",
                        (n, c, false) if n == c => " (right)",
                        _ => "",
                    };
                    if fr {
                        format!("Colonne {n}{side}, un quart de large")
                    } else {
                        format!("Column {n}{side}, a quarter wide")
                    }
                }
                None => region,
            }
        }
        ("ToggleMaximize", _) => if fr {
            "Agrandir / restaurer"
        } else {
            "Maximize / restore"
        }
        .into(),
        ("Execute", _) if b.command.as_deref() == Some("waysnap keys") => if fr {
            "Afficher cette aide"
        } else {
            "Show this help"
        }
        .into(),
        ("Execute", _) => b.command.clone().unwrap_or_default(),
        (other, _) => other.to_string(),
    }
}

/// Construit la liste à partir du contenu de rc.xml (`None` : pas de fichier).
pub fn listing(rc: Option<&str>, lang: Lang) -> Listing {
    let fr = lang == Lang::Fr;
    let title = if fr {
        "Raccourcis waysnap"
    } else {
        "waysnap shortcuts"
    }
    .to_string();
    let close_hint = if fr {
        "Échap ou clic à l'extérieur pour fermer"
    } else {
        "Esc or click outside to close"
    }
    .to_string();
    let binds = match rc.map(rcxml::block) {
        Some(Ok(Some(block))) => parse_binds(block),
        Some(Err(e)) => {
            return Listing {
                title,
                shortcuts: vec![],
                notes: vec![e],
                close_hint,
                installed: false,
            }
        }
        _ => vec![],
    };
    if binds.is_empty() {
        let msg = if fr {
            "waysnap n'est pas installé : lancez « waysnap install »."
        } else {
            "waysnap is not installed: run `waysnap install`."
        };
        return Listing {
            title,
            shortcuts: vec![],
            notes: vec![msg.into()],
            close_hint,
            installed: false,
        };
    }
    let mut notes = Vec::new();
    if let Some(b) = binds.iter().find(|b| b.combine) {
        let m = key_label(
            &format!("{}-x", b.key.rsplit_once('-').map_or("", |p| p.0)),
            lang,
        );
        // Espaces insécables : une combinaison ne se coupe pas en fin de ligne.
        let m = m.trim_end_matches(" + X").replace(' ', "\u{a0}");
        let (left, up) = (format!("{m}\u{a0}+\u{a0}←"), format!("{m}\u{a0}+\u{a0}↑"));
        notes.push(if fr {
            format!(
                "Deux flèches à la suite donnent un quart : {left} puis {up} = quart haut gauche."
            )
        } else {
            format!("Two arrows in a row give a quarter: {left} then {up} = top-left quarter.")
        });
    }
    Listing {
        title,
        shortcuts: binds
            .iter()
            .map(|b| Shortcut {
                keys: key_label(&b.key, lang),
                action: describe(b, lang),
            })
            .collect(),
        notes,
        close_hint,
        installed: true,
    }
}

/// Rendu pour le terminal (`waysnap keys --text`).
pub fn render_text(l: &Listing) -> String {
    let width = l
        .shortcuts
        .iter()
        .map(|s| s.keys.chars().count())
        .max()
        .unwrap_or(0);
    let mut out = format!("{}\n\n", l.title);
    for s in &l.shortcuts {
        let pad = width - s.keys.chars().count();
        out.push_str(&format!("  {}{}   {}\n", s.keys, " ".repeat(pad), s.action));
    }
    if !l.shortcuts.is_empty() && !l.notes.is_empty() {
        out.push('\n');
    }
    for n in &l.notes {
        out.push_str(n);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rcxml::{keybind_block, BlockOptions};

    fn installed(m: &str) -> String {
        let b = keybind_block(&BlockOptions {
            modifier: m.into(),
            include_default: true,
            created_file: false,
        });
        format!("<labwc_config>\n{b}</labwc_config>\n")
    }

    #[test]
    fn lang_detection() {
        let s = |v: &str| Some(v.to_string());
        assert_eq!(lang_from([None, None, s("fr_FR.UTF-8")]), Lang::Fr);
        assert_eq!(lang_from([s("C"), None, s("fr_FR.UTF-8")]), Lang::En);
        assert_eq!(lang_from([s(""), s("fr_BE"), s("en_GB")]), Lang::Fr);
        assert_eq!(lang_from([None, None, None]), Lang::En);
    }

    #[test]
    fn attribute_parsing() {
        let t = r#"<action name="Execute" command="a &amp; b" xname="no">"#;
        assert_eq!(attr(t, "name").as_deref(), Some("Execute"));
        assert_eq!(attr(t, "command").as_deref(), Some("a & b"));
        assert_eq!(attr(t, "missing"), None);
    }

    #[test]
    fn lists_installed_shortcuts_in_french() {
        let l = listing(Some(&installed("W")), Lang::Fr);
        assert!(l.installed);
        assert_eq!(l.shortcuts.len(), 14);
        let cols: Vec<_> = l.shortcuts[10..]
            .iter()
            .map(|s| (s.keys.as_str(), s.action.as_str()))
            .collect();
        assert_eq!(
            cols,
            [
                ("Super + 1", "Colonne 1 (gauche), un quart de large"),
                ("Super + 2", "Colonne 2, un quart de large"),
                ("Super + 3", "Colonne 3, un quart de large"),
                ("Super + 4", "Colonne 4 (droite), un quart de large"),
            ]
        );
        assert_eq!(
            l.shortcuts[0],
            Shortcut {
                keys: "Super + ←".into(),
                action: "Moitié gauche".into()
            }
        );
        let f1 = l.shortcuts.iter().find(|s| s.keys == "Super + F1").unwrap();
        assert_eq!(f1.action, "Afficher cette aide");
        let kp = l
            .shortcuts
            .iter()
            .find(|s| s.keys == "Super + Pavé num. 7")
            .unwrap();
        assert_eq!(kp.action, "Quart haut gauche");
        assert!(l.notes[0].starts_with("Deux flèches"));
        assert!(l.notes[0].contains("Super\u{a0}+\u{a0}← puis Super\u{a0}+\u{a0}↑"));
    }

    #[test]
    fn modifier_is_read_from_the_block() {
        let l = listing(Some(&installed("C-A")), Lang::En);
        assert_eq!(l.shortcuts[0].keys, "Ctrl + Alt + ←");
        assert_eq!(l.shortcuts[0].action, "Left half");
        assert!(l
            .shortcuts
            .iter()
            .any(|s| s.keys == "Ctrl + Alt + 4" && s.action == "Column 4 (right), a quarter wide"));
        assert!(l
            .shortcuts
            .iter()
            .any(|s| s.keys == "Ctrl + Alt + F" && s.action == "Maximize / restore"));
        let note = l.notes[0].replace('\u{a0}', " ");
        assert!(note.contains("Ctrl + Alt + ← then Ctrl + Alt + ↑"));
    }

    #[test]
    fn shift_is_translated() {
        assert_eq!(key_label("S-W-KP_3", Lang::Fr), "Maj + Super + Pavé num. 3");
        assert_eq!(key_label("S-W-KP_3", Lang::En), "Shift + Super + Keypad 3");
    }

    #[test]
    fn keybinds_outside_the_block_are_ignored() {
        let rc = installed("W").replace(
            "<labwc_config>\n",
            "<labwc_config>\n<keyboard><keybind key=\"A-x\"><action name=\"Close\"/></keybind></keyboard>\n",
        );
        let l = listing(Some(&rc), Lang::En);
        assert!(l.shortcuts.iter().all(|s| !s.keys.contains("Alt")));
    }

    #[test]
    fn not_installed_gives_a_message() {
        for rc in [None, Some("<labwc_config>\n</labwc_config>\n")] {
            let l = listing(rc, Lang::Fr);
            assert!(!l.installed && l.shortcuts.is_empty());
            assert!(l.notes[0].contains("waysnap install"));
        }
    }

    #[test]
    fn text_rendering_aligns_columns() {
        let t = render_text(&listing(Some(&installed("W")), Lang::En));
        assert!(t.starts_with("waysnap shortcuts\n\n"));
        assert!(t.contains("  Super + ←          Left half\n"));
        assert!(t.contains("  Super + Keypad 7   Top-left quarter\n"));
        assert!(t.ends_with("top-left quarter.\n"));
    }
}
