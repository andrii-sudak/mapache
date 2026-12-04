//! The ontology module's pieces the app shows outside its panel: a
//! number that selects the objects behind it (the Analysis tab's, which
//! holds the packs' conformance), a profile's level colours, and the View
//! tab's choice of a profile to colour the map by.

use eframe::egui::{self, RichText};
use mapache_core::{DataSet, Prim};
use mapache_editor::ActionCall;

use crate::i18n::tr;

/// A number that selects its objects (and shows them on hover): true
/// when clicked. Without a frame it takes the links' colour, so it still
/// reads as something to click.
#[allow(clippy::too_many_arguments)]
pub(crate) fn count(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>, tip: &str, framed: bool, prims: &[Prim], ds: &DataSet, calls: &mut Vec<ActionCall>, hover: &mut Vec<Prim>) -> bool {
    let text = text.into();
    let text = if framed { text } else { text.color(ui.visuals().hyperlink_color) };
    let r = ui.add(egui::Button::new(text).small().frame(framed)).on_hover_text(tip);
    if r.hovered() {
        *hover = prims.to_vec();
    }
    if r.clicked() {
        calls.push(crate::map::select(ds, prims));
    }
    r.clicked()
}

/// What the enabled packs still find on an object, per pack: its name,
/// and the keys lacking or with a value that doesn't fit, then anything
/// else they say ("not joined to crossing").
pub fn expected(ds: &DataSet, p: Prim) -> Vec<(String, Vec<String>)> {
    let packs = mapache_mod_ontology::enabled();
    let lang = mapache_mod_ontology::language();
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (i, f) in mapache_mod_ontology::checks::findings_of(ds, p, &packs, &lang) {
        let name = packs[i].name(&lang);
        let what = match f.key {
            Some(k) => k,
            None => {
                let m = crate::i18n::tr_msg(&f.message);
                m.strip_prefix(&format!("{name}: ")).map_or_else(|| m.clone(), str::to_string)
            }
        };
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) if !v.contains(&what) => v.push(what),
            Some(_) => {}
            None => out.push((name, vec![what])),
        }
    }
    out
}

/// A pack's colour (`#rrggbb`), grey when it isn't one.
pub fn colour(s: &str) -> egui::Color32 {
    crate::theme::parse_hex(s).unwrap_or(egui::Color32::from_gray(0x80))
}

/// The View tab's choice of a pack's profile to colour the map by, and
/// its levels' legend.
pub fn rating_picker(ui: &mut egui::Ui, rating: &mut Option<(String, String)>) {
    let packs = mapache_mod_ontology::enabled();
    let lang = mapache_mod_ontology::language();
    let lang_ref = lang.as_str();
    let choices: Vec<(String, String, String)> = packs
        .iter()
        .filter_map(|c| c.assessment.as_ref().map(|a| (c, a)))
        .flat_map(|(c, a)| a.profiles.iter().map(move |p| (c.id().to_string(), p.id.clone(), format!("{} · {}", c.name(lang_ref), p.label.get(lang_ref).unwrap_or(&p.id)))))
        .collect();
    if choices.is_empty() {
        *rating = None;
        return;
    }
    // UI checks (MAPACHE_RATING=pack:profile): chosen once at start.
    static FROM_ENV: std::sync::Once = std::sync::Once::new();
    FROM_ENV.call_once(|| {
        if let Some((pk, pr)) = std::env::var("MAPACHE_RATING").ok().as_deref().and_then(|v| v.split_once(':')) {
            *rating = Some((pk.to_string(), pr.to_string()));
        }
    });
    if rating.as_ref().is_some_and(|(pk, pr)| !choices.iter().any(|(a, b, _)| a == pk && b == pr)) {
        *rating = None;
    }
    let current = rating.as_ref().and_then(|(pk, pr)| choices.iter().find(|(a, b, _)| a == pk && b == pr)).map(|x| x.2.clone()).unwrap_or_else(|| tr("Nobody").to_string());
    ui.horizontal(|ui| {
        ui.label(tr("Accessibility for"));
        egui::ComboBox::from_id_salt("onto_rating").selected_text(current).show_ui(ui, |ui| {
            if ui.selectable_label(rating.is_none(), tr("Nobody")).clicked() {
                *rating = None;
            }
            for (pk, pr, label) in &choices {
                let on = rating.as_ref().is_some_and(|(a, b)| a == pk && b == pr);
                if ui.selectable_label(on, label).clicked() {
                    *rating = Some((pk.clone(), pr.clone()));
                }
            }
        });
    })
    .response
    .on_hover_text(tr("Zoomed in, ways and points coloured by how this profile is rated (dashed where they can't be passed). Where no rule matches what is mapped nothing is drawn, which isn't proof that it's fine."));
    let Some((pk, _)) = rating.as_ref() else { return };
    let Some(a) = packs.iter().find(|c| c.id() == pk).and_then(|c| c.assessment.as_ref()) else { return };
    ui.indent("rating_legend", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::new(crate::theme::space::S, crate::theme::space::XS);
            let small = crate::theme::size::SMALL;
            for l in a.levels.iter().filter(|l| l.level > 0) {
                ui.label(RichText::new("■").color(colour(&l.colour)).size(small));
                ui.label(RichText::new(l.label.get(&lang).unwrap_or_default()).size(small).weak());
            }
        });
    });
}
