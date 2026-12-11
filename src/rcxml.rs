//! Transformations purement textuelles de rc.xml (aucune E/S ici).
//!
//! Le bloc waysnap est délimité par deux commentaires :
//!   `<!-- waysnap: ... -->`  …  `<!-- end waysnap -->`
//! Tout ce qui est hors de ce bloc appartient à l'utilisateur et n'est jamais
//! modifié : l'installation insère ou remplace le bloc, la désinstallation le
//! retire, et `remove_block(insert(x)) == x` pour un rc.xml bien formé.

pub const START_MARKER: &str = "<!-- waysnap:";
pub const END_MARKER: &str = "<!-- end waysnap -->";
/// Présent dans le bloc quand c'est waysnap qui a créé rc.xml : la
/// désinstallation peut alors supprimer le fichier au lieu de le laisser vide.
pub const CREATED_MARKER: &str = "<!-- waysnap-created-file -->";
/// rc.xml créé par waysnap, une fois le bloc retiré.
pub const MINIMAL_EMPTY: &str = "<?xml version=\"1.0\"?>\n<labwc_config>\n</labwc_config>\n";

/// Colonnes verticales : régions `waysnap-col-1` … `waysnap-col-4`, de gauche
/// à droite, chacune large d'un quart de la zone utile de l'écran.
pub const COLUMNS: u32 = 4;
pub const COLUMN_PREFIX: &str = "waysnap-col-";

/// Modificateurs reconnus par labwc (labwc-config(5), section KEYBOARD).
const MODIFIERS: [&str; 6] = ["S", "C", "A", "W", "M", "H"];

/// Mode de lecture de la configuration par labwc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merge {
    /// labwc lancé avec -m / --merge-config : tous les rc.xml sont lus.
    On,
    /// labwc lancé sans -m : seul le premier rc.xml trouvé est lu.
    Off,
    /// labwc ne tourne pas (ou $LABWC_PID est invalide) : traité comme Off.
    Unknown,
}

/// Vérifie un modificateur du type `W`, `A` ou `C-A`.
pub fn validate_modifier(m: &str) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for part in m.split('-') {
        if !MODIFIERS.contains(&part) {
            return Err(format!(
                "invalid modifier {m:?}: use S, C, A, W, M or H, joined by '-' (e.g. W or C-A)"
            ));
        }
        if seen.contains(&part) {
            return Err(format!("modifier {part:?} appears twice in {m:?}"));
        }
        seen.push(part);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockOptions {
    pub modifier: String,
    /// Ajoute `<default />` pour conserver les raccourcis par défaut de labwc.
    pub include_default: bool,
    /// Le fichier a été créé par waysnap.
    pub created_file: bool,
}

/// Génère le bloc waysnap (indenté pour vivre sous la racine de rc.xml).
pub fn keybind_block(o: &BlockOptions) -> String {
    let m = &o.modifier;
    let mut s = format!("  {START_MARKER} window snapping keybindings (modifier={m}) -->\n");
    if o.created_file {
        s.push_str(&format!("  {CREATED_MARKER}\n"));
    }
    s.push_str("  <keyboard>\n");
    if o.include_default {
        s.push_str(
            "    <!-- keep labwc's default keybinds (Alt+Tab, Alt+F4...) -->\n    <default />\n",
        );
    }
    s.push_str(&format!(
        r#"    <!-- Halves; two arrows in a row give a quarter (Left then Up = top-left) -->
    <keybind key="{m}-Left">
      <action name="SnapToEdge" direction="left" combine="yes"/>
    </keybind>
    <keybind key="{m}-Right">
      <action name="SnapToEdge" direction="right" combine="yes"/>
    </keybind>
    <keybind key="{m}-Up">
      <action name="SnapToEdge" direction="up" combine="yes"/>
    </keybind>
    <keybind key="{m}-Down">
      <action name="SnapToEdge" direction="down" combine="yes"/>
    </keybind>

    <!-- Maximize toggle -->
    <keybind key="{m}-f">
      <action name="ToggleMaximize"/>
    </keybind>

    <!-- Shortcut help window (waysnap keys) -->
    <keybind key="{m}-F1">
      <action name="Execute" command="waysnap keys"/>
    </keybind>

    <!-- Quarter snapping (numeric keypad) -->
    <keybind key="{m}-KP_7">
      <action name="SnapToEdge" direction="up-left"/>
    </keybind>
    <keybind key="{m}-KP_9">
      <action name="SnapToEdge" direction="up-right"/>
    </keybind>
    <keybind key="{m}-KP_1">
      <action name="SnapToEdge" direction="down-left"/>
    </keybind>
    <keybind key="{m}-KP_3">
      <action name="SnapToEdge" direction="down-right"/>
    </keybind>
"#
    ));
    s.push_str("\n    <!-- Vertical columns, a quarter of the screen wide (left to right) -->\n");
    for n in 1..=COLUMNS {
        s.push_str(&format!(
            "    <keybind key=\"{m}-{n}\">\n      <action name=\"SnapToRegion\" region=\"{COLUMN_PREFIX}{n}\"/>\n    </keybind>\n"
        ));
    }
    s.push_str("  </keyboard>\n");
    s.push_str("  <regions>\n");
    for n in 1..=COLUMNS {
        s.push_str(&format!(
            "    <region name=\"{COLUMN_PREFIX}{n}\" x=\"{}%\" y=\"0%\" width=\"{}%\" height=\"100%\"/>\n",
            (n - 1) * 100 / COLUMNS,
            100 / COLUMNS
        ));
    }
    s.push_str("  </regions>\n");
    s.push_str(&format!("  {END_MARKER}\n"));
    s
}

fn line_start(content: &str, pos: usize) -> usize {
    content[..pos].rfind('\n').map_or(0, |nl| nl + 1)
}

/// Position `[début, fin)` du bloc waysnap, alignée sur des lignes entières.
/// Erreur si le bloc est incomplet ou présent plusieurs fois : dans ce cas on
/// ne touche à rien, l'utilisateur doit corriger à la main.
pub fn block_range(content: &str) -> Result<Option<(usize, usize)>, String> {
    let Some(i) = content.find(START_MARKER) else {
        return Ok(None);
    };
    let start = line_start(content, i);
    let rel = content[i..].find(END_MARKER).ok_or_else(|| {
        format!("rc.xml has a `{START_MARKER}` line but no `{END_MARKER}`: fix it by hand")
    })?;
    let after = i + rel + END_MARKER.len();
    let end = content[after..]
        .find('\n')
        .map_or(content.len(), |nl| after + nl + 1);
    if content[end..].contains(START_MARKER) {
        return Err("rc.xml contains several waysnap blocks: fix it by hand".into());
    }
    Ok(Some((start, end)))
}

/// Contenu du bloc waysnap s'il existe.
pub fn block(content: &str) -> Result<Option<&str>, String> {
    Ok(block_range(content)?.map(|(s, e)| &content[s..e]))
}

/// Retire le bloc waysnap (inchangé s'il n'y en a pas).
pub fn remove_block(content: &str) -> Result<String, String> {
    Ok(match block_range(content)? {
        Some((s, e)) => format!("{}{}", &content[..s], &content[e..]),
        None => content.to_owned(),
    })
}

/// Supprime les commentaires XML, pour ne pas compter du XML commenté.
pub fn strip_comments(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(i) = rest.find("<!--") {
        out.push_str(&rest[..i]);
        match rest[i..].find("-->") {
            Some(j) => rest = &rest[i + j + 3..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// Positions des balises ouvrantes `<name` (suivies d'un espace, `>` ou `/`).
fn tag_positions(content: &str, name: &str) -> impl Iterator<Item = usize> {
    let open = format!("<{name}");
    content
        .match_indices(open.as_str())
        .filter_map(|(i, _)| match content[i + open.len()..].chars().next() {
            Some(c) if c.is_whitespace() || c == '>' || c == '/' => Some(i),
            _ => None,
        })
        .collect::<Vec<_>>()
        .into_iter()
}

/// Ce qu'un rc.xml apporte côté clavier : nombre de `<keybind>` et présence
/// d'un `<default />` dans une section `<keyboard>`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyboardInfo {
    pub keybinds: usize,
    pub has_default: bool,
}

pub fn keyboard_info(content: &str) -> KeyboardInfo {
    let c = strip_comments(content);
    let keybinds = tag_positions(&c, "keybind").count();
    let has_default = tag_positions(&c, "keyboard").any(|i| {
        let section = &c[i..];
        let gt = section.find('>').unwrap_or(section.len());
        if section[..gt].ends_with('/') {
            return false; // <keyboard/> vide
        }
        let end = section.find("</keyboard>").unwrap_or(section.len());
        tag_positions(&section[..end], "default").next().is_some()
    });
    KeyboardInfo {
        keybinds,
        has_default,
    }
}

/// Faut-il ajouter `<default />` au bloc ?
///
/// Avant waysnap, labwc charge ses raccourcis par défaut si un fichier lu
/// contient `<default />` ou s'il n'y a aucun `<keybind>`. Une fois le bloc
/// ajouté il y a des `<keybind>` : il faut donc `<default />` exactement quand
/// les autres fichiers lus n'ont ni keybind ni `<default />`. On ne l'ajoute
/// jamais en plus d'un `<default />` existant : en mode -m, un second
/// `<default />` lu après /etc/xdg/labwc/rc.xml écraserait les raccourcis du
/// système (volume de Raspberry Pi OS, par exemple).
pub fn needs_default(user_outside_block: &str, merge: Merge, system: &[String]) -> bool {
    let mut total = keyboard_info(user_outside_block);
    if merge == Merge::On {
        for s in system {
            let k = keyboard_info(s);
            total.keybinds += k.keybinds;
            total.has_default |= k.has_default;
        }
    }
    total.keybinds == 0 && !total.has_default
}

/// Racine auto-fermante (`<openbox_config .../>`) : (position du `/`, position
/// du `>`, nom de la balise).
fn self_closing_root(content: &str) -> Option<(usize, usize, &'static str)> {
    let c = content;
    ["labwc_config", "openbox_config"]
        .into_iter()
        .find_map(|name| {
            let i = tag_positions(c, name).next()?;
            let gt = i + c[i..].find('>')?;
            let slash = c[..gt].trim_end().len().checked_sub(1)?;
            (c.as_bytes()[slash] == b'/').then_some((slash, gt, name))
        })
}

/// Insère le bloc dans un rc.xml qui n'en a pas.
pub fn insert_block(content: &str, block: &str) -> Result<String, String> {
    if let Some((slash, gt, name)) = self_closing_root(content) {
        let head = content[..slash].trim_end();
        return Ok(format!("{head}>\n{block}</{name}>{}", &content[gt + 1..]));
    }
    let pos = ["</labwc_config>", "</openbox_config>"]
        .iter()
        .find_map(|tag| content.rfind(tag))
        .ok_or("rc.xml has no </labwc_config> or </openbox_config>: it looks malformed")?;
    let ls = line_start(content, pos);
    Ok(if content[ls..pos].trim().is_empty() {
        // Balise fermante seule sur sa ligne : insertion juste avant la ligne,
        // ce qui rend l'opération exactement réversible.
        format!("{}{block}{}", &content[..ls], &content[ls..])
    } else {
        format!("{}\n{block}{}", &content[..pos], &content[pos..])
    })
}

/// Insère le bloc, ou remplace celui qui existe.
pub fn upsert_block(content: &str, block: &str) -> Result<String, String> {
    match block_range(content)? {
        Some((s, e)) => Ok(format!("{}{block}{}", &content[..s], &content[e..])),
        None => insert_block(content, block),
    }
}

/// Le bloc présent indique-t-il que waysnap a créé le fichier ?
pub fn is_created_file(content: &str) -> Result<bool, String> {
    Ok(block(content)?.is_some_and(|b| b.contains(CREATED_MARKER)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub content: String,
    pub include_default: bool,
    /// rc.xml n'existait pas.
    pub new_file: bool,
    /// Nouveau fichier copié depuis le rc.xml système (mode sans -m) pour ne
    /// pas masquer ses réglages.
    pub copied_from_system: bool,
}

/// Calcule le nouveau rc.xml.
///
/// `current` : rc.xml de l'utilisateur s'il existe. `system` : les rc.xml des
/// XDG_CONFIG_DIRS, dans l'ordre de recherche.
pub fn plan_install(
    current: Option<&str>,
    merge: Merge,
    system: &[String],
    modifier: &str,
) -> Result<InstallPlan, String> {
    validate_modifier(modifier)?;
    let (base, created_file, copied_from_system) = match (current, merge, system.first()) {
        (Some(c), _, _) => (c.to_owned(), is_created_file(c)?, false),
        // Sans -m, un rc.xml utilisateur masque entièrement celui du système :
        // on part d'une copie pour ne rien perdre.
        (None, Merge::Off | Merge::Unknown, Some(sys)) => (sys.clone(), true, true),
        (None, _, _) => (MINIMAL_EMPTY.to_owned(), true, false),
    };
    let outside = remove_block(&base)?;
    let include_default = needs_default(&outside, merge, system);
    let block = keybind_block(&BlockOptions {
        modifier: modifier.to_owned(),
        include_default,
        created_file,
    });
    Ok(InstallPlan {
        content: upsert_block(&base, &block)?,
        include_default,
        new_file: current.is_none(),
        copied_from_system,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UninstallPlan {
    /// Pas de rc.xml ou pas de bloc waysnap.
    Nothing,
    /// Nouveau contenu, sans le bloc.
    Write(String),
    /// waysnap avait créé le fichier et l'utilisateur n'y a rien ajouté.
    Delete,
}

/// Calcule l'effet de `waysnap uninstall` (sans --restore).
pub fn plan_uninstall(current: Option<&str>, system: &[String]) -> Result<UninstallPlan, String> {
    let Some(cur) = current else {
        return Ok(UninstallPlan::Nothing);
    };
    if block_range(cur)?.is_none() {
        return Ok(UninstallPlan::Nothing);
    }
    let stripped = remove_block(cur)?;
    let untouched = stripped == MINIMAL_EMPTY || system.contains(&stripped);
    Ok(if is_created_file(cur)? && untouched {
        UninstallPlan::Delete
    } else {
        UninstallPlan::Write(stripped)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(m: &str) -> BlockOptions {
        BlockOptions {
            modifier: m.into(),
            include_default: false,
            created_file: false,
        }
    }

    const PI_SYSTEM: &str = "<openbox_config>\n  <keyboard>\n    <default />\n    \
        <keybind key=\"XF86AudioMute\"><action name=\"Execute\"/></keybind>\n  </keyboard>\n\
        </openbox_config>\n";

    #[test]
    fn modifier_validation() {
        assert!(validate_modifier("W").is_ok());
        assert!(validate_modifier("C-A").is_ok());
        assert!(validate_modifier("").is_err());
        assert!(validate_modifier("Super").is_err());
        assert!(validate_modifier("W-W").is_err());
        assert!(validate_modifier("W\"><x").is_err());
    }

    #[test]
    fn block_has_markers_and_snaps() {
        let b = keybind_block(&opts("W"));
        assert!(b.starts_with("  <!-- waysnap: window snapping keybindings (modifier=W) -->\n"));
        assert!(b.ends_with("  <!-- end waysnap -->\n"));
        assert!(b.contains("key=\"W-Left\""));
        assert!(b.contains("direction=\"down-right\""));
        assert!(b.contains(
            "<keybind key=\"W-F1\">\n      <action name=\"Execute\" command=\"waysnap keys\"/>"
        ));
        assert!(!b.contains("<default"));
        assert!(!b.contains(CREATED_MARKER));
    }

    #[test]
    fn arrows_combine_into_quarters_and_keypad_is_kept() {
        let b = keybind_block(&opts("W"));
        for d in ["left", "right", "up", "down"] {
            assert!(b.contains(&format!(
                "<action name=\"SnapToEdge\" direction=\"{d}\" combine=\"yes\"/>"
            )));
        }
        for (k, d) in [
            ("7", "up-left"),
            ("9", "up-right"),
            ("1", "down-left"),
            ("3", "down-right"),
        ] {
            let bind = format!(
                "<keybind key=\"W-KP_{k}\">\n      <action name=\"SnapToEdge\" direction=\"{d}\"/>"
            );
            assert!(b.contains(&bind), "missing {bind}");
        }
    }

    #[test]
    fn columns_are_four_quarter_width_regions_bound_to_digits() {
        let b = keybind_block(&opts("W"));
        for (n, x) in [(1, 0), (2, 25), (3, 50), (4, 75)] {
            assert!(b.contains(&format!(
                "<keybind key=\"W-{n}\">\n      <action name=\"SnapToRegion\" region=\"waysnap-col-{n}\"/>"
            )));
            assert!(b.contains(&format!(
                "<region name=\"waysnap-col-{n}\" x=\"{x}%\" y=\"0%\" width=\"25%\" height=\"100%\"/>"
            )));
        }
        // Les régions sont dans le bloc : la désinstallation les retire aussi.
        let r = b.find("<regions>").unwrap();
        assert!(r > b.find("</keyboard>").unwrap() && r < b.find(END_MARKER).unwrap());
        assert_eq!(keyboard_info(&b).keybinds, 14);
    }

    #[test]
    fn block_with_default_and_created_marker() {
        let b = keybind_block(&BlockOptions {
            modifier: "A".into(),
            include_default: true,
            created_file: true,
        });
        assert!(b.contains("<default />"));
        assert!(b.contains(CREATED_MARKER));
        assert!(b.contains("key=\"A-Right\""));
    }

    #[test]
    fn insert_then_remove_is_identity() {
        for xml in [
            "<?xml version=\"1.0\"?>\n<labwc_config>\n  <theme/>\n</labwc_config>\n",
            "<openbox_config xmlns=\"http://openbox.org/3.4/rc\">\n  <a/>\n</openbox_config>",
            MINIMAL_EMPTY,
        ] {
            let with = insert_block(xml, &keybind_block(&opts("W"))).unwrap();
            assert!(with.contains(START_MARKER));
            assert_eq!(remove_block(&with).unwrap(), xml);
        }
    }

    #[test]
    fn insert_before_closing_tag_on_same_line() {
        let xml = "<labwc_config><theme/></labwc_config>\n";
        let out = insert_block(xml, "  <!-- waysnap: x -->\n  <!-- end waysnap -->\n").unwrap();
        assert!(out.find(START_MARKER).unwrap() < out.find("</labwc_config>").unwrap());
        assert!(out.ends_with("</labwc_config>\n"));
    }

    #[test]
    fn insert_into_self_closing_root() {
        let xml =
            "<?xml version=\"1.0\"?>\n<openbox_config xmlns=\"http://openbox.org/3.4/rc\"/>\n";
        let out = insert_block(xml, &keybind_block(&opts("W"))).unwrap();
        assert!(out.contains("<openbox_config xmlns=\"http://openbox.org/3.4/rc\">\n"));
        assert!(out.ends_with("  <!-- end waysnap -->\n</openbox_config>\n"));
        assert!(!out.contains("rc\"/>"));
    }

    #[test]
    fn self_closing_child_is_not_a_self_closing_root() {
        let xml = "<labwc_config>\n  <keyboard/>\n</labwc_config>\n";
        assert!(self_closing_root(xml).is_none());
    }

    #[test]
    fn malformed_rc_xml_is_refused() {
        assert!(insert_block("<labwc_config>\n", "x").is_err());
        assert!(insert_block("", "x").is_err());
    }

    #[test]
    fn incomplete_or_duplicate_block_is_refused() {
        let no_end = "<labwc_config>\n  <!-- waysnap: x -->\n</labwc_config>\n";
        assert!(block_range(no_end).is_err());
        let b = keybind_block(&opts("W"));
        let twice = format!("<labwc_config>\n{b}{b}</labwc_config>\n");
        assert!(block_range(&twice).is_err());
        assert!(plan_install(Some(&twice), Merge::Off, &[], "W").is_err());
    }

    #[test]
    fn replace_handles_v010_blocks_without_drift() {
        // Bloc tel que l'écrivait la v0.1.0, avec une indentation inhabituelle.
        let xml = "<labwc_config>\n<!-- waysnap: old -->\n<keyboard/>\n\t<!-- end waysnap -->\n</labwc_config>\n";
        let out = upsert_block(xml, "  <!-- waysnap: new -->\n  <!-- end waysnap -->\n").unwrap();
        assert_eq!(
            out,
            "<labwc_config>\n  <!-- waysnap: new -->\n  <!-- end waysnap -->\n</labwc_config>\n"
        );
    }

    #[test]
    fn keyboard_info_counts_and_ignores_comments() {
        let xml =
            "<labwc_config>\n<!-- <keybind key=\"x\"/> -->\n<keyboard>\n<keybind key=\"A-x\">\
            </keybind>\n<keybindings/>\n</keyboard>\n<mouse><default/></mouse>\n</labwc_config>";
        let k = keyboard_info(xml);
        assert_eq!(k.keybinds, 1);
        assert!(!k.has_default, "<mouse><default/> must not count");
        assert!(keyboard_info("<keyboard>\n  <default />\n</keyboard>").has_default);
        assert!(!keyboard_info("<keyboard/><default/>").has_default);
    }

    #[test]
    fn default_added_on_new_file_without_merge() {
        let p = plan_install(None, Merge::Unknown, &[], "W").unwrap();
        assert!(p.include_default && p.new_file && !p.copied_from_system);
        assert!(p.content.starts_with(MINIMAL_EMPTY.lines().next().unwrap()));
        assert!(p.content.contains("<default />"));
        assert!(p.content.contains(CREATED_MARKER));
    }

    #[test]
    fn default_not_added_when_system_rc_is_merged() {
        // Cas Raspberry Pi OS : labwc -m, /etc/xdg/labwc/rc.xml a <default />.
        let p = plan_install(None, Merge::On, &[PI_SYSTEM.into()], "W").unwrap();
        assert!(!p.include_default);
        assert!(!p.copied_from_system);
        assert!(!p.content.contains("<default />"));
    }

    #[test]
    fn default_added_when_merged_system_rc_has_no_keybinds() {
        let sys = "<labwc_config>\n  <theme/>\n</labwc_config>\n".to_string();
        assert!(
            plan_install(None, Merge::On, &[sys], "W")
                .unwrap()
                .include_default
        );
    }

    #[test]
    fn new_file_without_merge_starts_from_system_copy() {
        let p = plan_install(None, Merge::Off, &[PI_SYSTEM.into()], "W").unwrap();
        assert!(p.copied_from_system);
        assert!(!p.include_default, "the copy already has <default />");
        assert_eq!(remove_block(&p.content).unwrap(), PI_SYSTEM);
    }

    #[test]
    fn default_not_added_when_user_has_other_keybinds() {
        let user = "<labwc_config>\n<keyboard><keybind key=\"A-x\"/></keyboard>\n</labwc_config>\n";
        let p = plan_install(Some(user), Merge::Off, &[], "W").unwrap();
        assert!(!p.include_default);
    }

    #[test]
    fn default_added_when_user_file_has_no_keybinds() {
        let user = "<labwc_config>\n  <theme><name>x</name></theme>\n</labwc_config>\n";
        let p = plan_install(Some(user), Merge::Off, &[], "W").unwrap();
        assert!(p.include_default && !p.new_file);
        assert!(!p.content.contains(CREATED_MARKER));
    }

    #[test]
    fn install_twice_is_identical() {
        for (cur, merge) in [
            (None, Merge::Unknown),
            (None, Merge::On),
            (Some("<labwc_config>\n</labwc_config>\n"), Merge::Off),
            (Some(PI_SYSTEM), Merge::On),
        ] {
            let sys = [PI_SYSTEM.to_string()];
            let once = plan_install(cur, merge, &sys, "W").unwrap().content;
            let twice = plan_install(Some(&once), merge, &sys, "W").unwrap().content;
            assert_eq!(once, twice);
        }
    }

    #[test]
    fn reinstall_keeps_created_marker_and_changes_modifier() {
        let once = plan_install(None, Merge::Unknown, &[], "W")
            .unwrap()
            .content;
        let again = plan_install(Some(&once), Merge::Unknown, &[], "A")
            .unwrap()
            .content;
        assert!(again.contains(CREATED_MARKER));
        assert!(again.contains("key=\"A-Left\"") && !again.contains("key=\"W-Left\""));
        assert_eq!(again.matches(START_MARKER).count(), 1);
    }

    #[test]
    fn uninstall_nothing_to_do() {
        assert_eq!(plan_uninstall(None, &[]).unwrap(), UninstallPlan::Nothing);
        assert_eq!(
            plan_uninstall(Some(PI_SYSTEM), &[]).unwrap(),
            UninstallPlan::Nothing
        );
    }

    #[test]
    fn uninstall_restores_user_file_exactly() {
        let installed = plan_install(Some(PI_SYSTEM), Merge::Off, &[], "W")
            .unwrap()
            .content;
        assert_eq!(
            plan_uninstall(Some(&installed), &[]).unwrap(),
            UninstallPlan::Write(PI_SYSTEM.into())
        );
    }

    #[test]
    fn uninstall_deletes_file_created_by_waysnap() {
        let sys = [PI_SYSTEM.to_string()];
        for merge in [Merge::On, Merge::Off, Merge::Unknown] {
            let created = plan_install(None, merge, &sys, "W").unwrap().content;
            assert_eq!(
                plan_uninstall(Some(&created), &sys).unwrap(),
                UninstallPlan::Delete
            );
        }
    }

    #[test]
    fn uninstall_keeps_created_file_edited_by_user() {
        let created = plan_install(None, Merge::Unknown, &[], "W")
            .unwrap()
            .content;
        let edited = created.replace("<labwc_config>\n", "<labwc_config>\n  <theme/>\n");
        assert_eq!(
            plan_uninstall(Some(&edited), &[]).unwrap(),
            UninstallPlan::Write(
                MINIMAL_EMPTY.replace("<labwc_config>\n", "<labwc_config>\n  <theme/>\n")
            )
        );
    }

    #[test]
    fn uninstall_refuses_broken_block() {
        let broken = "<labwc_config>\n  <!-- waysnap: x -->\n</labwc_config>\n";
        assert!(plan_uninstall(Some(broken), &[]).is_err());
    }
}
