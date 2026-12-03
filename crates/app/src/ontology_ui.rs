//! The ontology module's conformance report, an outliner tab: the data
//! (all, the view or the selection) checked against the enabled packs on
//! request; per ISO 19157 element and per class, how many objects fit and
//! the keys at fault. A click on a number selects the objects behind it.

use eframe::egui::{self, RichText};
use mapache_core::{BBox, DataSet, Prim};
use mapache_editor::{ActionCall, Editor};
use mapache_mod_ontology::pack::Element;
use mapache_mod_ontology::report::Report;

use crate::i18n::{tr, trf, trn};
use crate::icons;

use crate::analysis_ui::Area;

#[derive(Default)]
pub struct Conformance {
    area: Area,
    /// The last report, and the data's generation, the area and the
    /// enabled packs it was for.
    report: Option<(Report, u64, Area, usize)>,
}

fn element_label(e: Element) -> &'static str {
    match e {
        Element::Omission => tr("Completeness: omission"),
        Element::Commission => tr("Completeness: commission"),
        Element::ConceptualConsistency => tr("Logical consistency: conceptual"),
        Element::DomainConsistency => tr("Logical consistency: domain"),
        Element::TopologicalConsistency => tr("Logical consistency: topological"),
        Element::NonQuantitativeAttribute => tr("Thematic accuracy: attributes"),
        Element::ClassificationCorrectness => tr("Thematic accuracy: classification"),
        Element::TemporalValidity => tr("Temporal quality: validity"),
    }
}

/// Tagged objects in an area.
fn objects(ds: &DataSet, area: Area, view: BBox, selection: &[Prim]) -> Vec<Prim> {
    use mapache_mod_ontology::report::tagged;
    match area {
        Area::All => tagged(ds, ds.prims()),
        Area::Selection => tagged(ds, selection.iter().copied()),
        // The spatial index's view, as the Analysis tab counts it: ways
        // crossing the view with no node in it too.
        Area::View => tagged(ds, mapache_mod_ontology::spatial::around(ds, &view).into_iter()),
        // Not offered here.
        Area::Inside(_) => Vec::new(),
    }
}

/// A number that selects its objects (and shows them on hover).
#[allow(clippy::too_many_arguments)]
pub(crate) fn count(ui: &mut egui::Ui, text: String, tip: &str, framed: bool, prims: &[Prim], ds: &DataSet, calls: &mut Vec<ActionCall>, hover: &mut Vec<Prim>) {
    let r = ui.add(egui::Button::new(text).small().frame(framed)).on_hover_text(tip);
    if r.hovered() {
        *hover = prims.to_vec();
    }
    if r.clicked() {
        calls.push(crate::map::select(ds, prims));
    }
}

pub fn tab(ui: &mut egui::Ui, c: &mut Conformance, editor: &Editor, view: BBox, calls: &mut Vec<ActionCall>, hover: &mut Vec<Prim>) {
    crate::theme::panel_title(ui, tr("Conformance"), |_| {});
    let packs = mapache_mod_ontology::enabled();
    if packs.is_empty() {
        ui.label(crate::theme::hint(tr("Turn on an ontology pack in Settings → Modules → Ontologies to check the data against it.")));
        return;
    }
    let Some(l) = editor.layer() else {
        ui.label(RichText::new(tr("No data")).weak());
        return;
    };
    let ds = &l.ds;
    ui.horizontal_wrapped(|ui| crate::analysis_ui::pick_area(ui, &mut c.area));
    let lang = mapache_mod_ontology::language();
    let names: Vec<String> = packs.iter().map(|p| p.name(&lang)).collect();
    ui.label(crate::theme::hint(trf("Against {packs}", &[("packs", &names.join(", "))])));
    let packs_key = std::sync::Arc::as_ptr(&packs) as usize;
    let stale = c.report.as_ref().is_some_and(|(_, generation, area, pk)| *generation != ds.generation() || *area != c.area || *pk != packs_key);
    ui.horizontal(|ui| {
        // UI checks (MAPACHE_CONFORMANCE): checked once without a click.
        let auto = c.report.is_none() && std::env::var_os("MAPACHE_CONFORMANCE").is_some();
        if ui.button(icons::with("list-checks", tr("Check"))).clicked() || auto {
            let objs = objects(ds, c.area, view, &l.selection);
            c.report = Some((mapache_mod_ontology::report::report(ds, &objs, &packs, &lang), ds.generation(), c.area, packs_key));
        }
        if stale {
            ui.label(crate::theme::hint(tr("The data, the area or the packs changed. Check again")));
        }
    });
    let Some((r, ..)) = &c.report else { return };
    ui.add_space(crate::theme::space::S);
    let classified: usize = r.classes.iter().map(|x| x.objects.len()).sum();
    ui.label(crate::theme::hint(crate::i18n::trnf("{n} object looked at, {k} in a class", "{n} objects looked at, {k} in a class", r.objects, &[("k", &classified)])));
    egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
        if !r.elements.is_empty() {
            ui.add_space(crate::theme::space::S);
            crate::theme::section_title(ui, tr("Quality elements (ISO 19157)"), None, |_| {});
            for e in &r.elements {
                ui.horizontal(|ui| {
                    ui.label(element_label(e.element));
                    count(ui, trn("{n} object", "{n} objects", e.objects.len()), tr("Select them"), false, &e.objects, ds, calls, hover);
                });
            }
        }
        // Ratings: per pack's profile, objects per level.
        let packs_now = mapache_mod_ontology::enabled();
        if r.ratings.iter().any(|x| !x.levels.is_empty()) {
            crate::theme::section_title(ui, tr("Accessibility"), None, |_| {});
            ui.label(crate::theme::hint(tr("How each profile rates the objects the pack's rules say something about. White means no rule matched what is mapped, not proof that it's fine.")));
        }
        for row in &r.ratings {
            let Some(a) = packs_now.iter().find(|c| c.id() == row.pack).and_then(|c| c.assessment.as_ref()) else { continue };
            if row.levels.is_empty() {
                continue;
            }
            ui.add_space(crate::theme::space::S);
            ui.label(RichText::new(format!("{} · {}", row.pack_name, row.label)).strong());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
                for (level, prims) in &row.levels {
                    let l = a.level(*level);
                    let name = l.and_then(|x| x.label.get(&lang)).map(str::to_string).unwrap_or_else(|| level.to_string());
                    // The swatch and its number kept together when wrapping.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
                        ui.label(RichText::new("■").color(l.map_or(egui::Color32::GRAY, |x| colour(&x.colour))));
                        count(ui, format!("{name} {}", prims.len()), tr("Select them"), true, prims, ds, calls, hover);
                    });
                }
                if !row.impassable.is_empty() {
                    count(ui, trn("{n} can't be passed", "{n} can't be passed", row.impassable.len()), tr("Select them"), true, &row.impassable, ds, calls, hover);
                }
            });
        }
        let mut pack = "";
        for row in &r.classes {
            if row.pack != pack {
                pack = &row.pack;
                ui.add_space(crate::theme::space::M);
                crate::theme::section_title(ui, row.pack_name.clone(), None, |_| {});
            }
            let n = row.objects.len();
            let share = (row.fitting * 100).checked_div(n).unwrap_or(0);
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(&row.label).truncate());
                count(ui, trf("{share} % of {n}", &[("share", &share), ("n", &n)]), tr("Select them"), false, &row.objects, ds, calls, hover);
            });
            if !row.keys.is_empty() {
                ui.indent(("onto_keys", &row.pack, &row.class), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
                        for (k, prims) in row.keys.iter().take(8) {
                            count(ui, format!("{k} {}", prims.len()), &trf("Select the objects at fault on {key}", &[("key", k)]), true, prims, ds, calls, hover);
                        }
                    });
                });
            }
        }
    });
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

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta};

    #[test]
    fn the_view_has_ways_crossing_it_with_no_node_in_it() {
        let mut ds = DataSet::new();
        let meta = |id| Meta { id, version: 1, ..Default::default() };
        let a = ds.load_node(meta(1), Default::default(), LatLon::from_degrees(0.5, -1.0));
        let b = ds.load_node(meta(2), Default::default(), LatLon::from_degrees(0.5, 2.0));
        let tags = ds.make_tags([("highway", "residential")]);
        let w = ds.load_way(meta(1), tags, vec![a, b]);
        // A stop area of nodes only, one of them in view: it counts too.
        let t = ds.make_tags([("public_transport", "platform")]);
        let stop = ds.load_node(meta(3), t, LatLon::from_degrees(0.5, 0.5));
        let (role, t) = (ds.intern("platform"), ds.make_tags([("type", "public_transport"), ("public_transport", "stop_area")]));
        let area = ds.load_relation(meta(1), t, vec![mapache_core::Member { prim: Prim::Node(stop), role }]);
        ds.finish_load();
        let view = BBox::from_degrees(0.0, 0.0, 1.0, 1.0);
        let got = objects(&ds, Area::View, view, &[]);
        assert!(got.contains(&Prim::Way(w)), "a way crossing the view with no node in it: {got:?}");
        assert!(got.contains(&Prim::Relation(area)), "a relation of nodes only: {got:?}");
    }
}
