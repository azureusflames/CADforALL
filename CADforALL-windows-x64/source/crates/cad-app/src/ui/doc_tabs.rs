//! Bottom tab strip: Part Studios, Assemblies, Drawings of the document.

use crate::app::state::AppState;
use crate::commands::{AppCommand, DocCommand, DocKind};
use crate::icons;
use egui::{Sense, Stroke, StrokeKind};

pub fn show(ui: &mut egui::Ui, s: &mut AppState) {
    let v = s.backend.view();
    let tabs = v.tabs.to_vec();
    let active = v.active_tab;
    let t = s.theme.clone();
    ui.horizontal(|ui| {
        ui.menu_button("+", |ui| {
            for k in [DocKind::PartStudio, DocKind::Assembly, DocKind::Drawing] {
                if ui.button(format!("New {}", k.label())).clicked() {
                    s.push(AppCommand::Document(DocCommand::New(k)));
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Insert a new tab");
        for tab in &tabs {
            let font = egui::FontId::proportional(15.0);
            let w = ui.fonts_mut(|f| f.layout_no_wrap(tab.name.clone(), font.clone(), t.ui.text).size().x) + 40.0;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
            let is_active = tab.id == active;
            let fill = if is_active { t.ui.tab_active } else if resp.hovered() { t.ui.button_hover } else { t.ui.tab_inactive };
            let stroke = Stroke::new(1.0, if is_active { t.ui.accent } else { t.ui.border });
            ui.painter().rect(rect, 4.0, fill, stroke, StrokeKind::Inside);
            icons::paint(ui.painter(), egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 5.0), egui::vec2(18.0, 18.0)), tab.kind.icon(), t.ui.text, t.ui.accent);
            ui.painter().text(rect.min + egui::vec2(30.0, 14.0), egui::Align2::LEFT_CENTER, &tab.name, font, t.ui.text);
            if resp.clicked() {
                s.push(AppCommand::Document(DocCommand::Activate(tab.id)));
            }
            resp.context_menu(|ui| {
                let id = ui.scope_id().with(("doc_tab_rename", tab.id));
                let mut buf: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| tab.name.clone());
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(140.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button("Rename").clicked() || enter) && !buf.trim().is_empty() {
                        s.push(AppCommand::Document(DocCommand::Rename { id: tab.id, name: buf.trim().to_owned() }));
                        ui.close();
                    }
                });
                ui.data_mut(|d| d.insert_temp(id, buf));
                if ui.button("Delete tab").clicked() {
                    s.push(AppCommand::Document(DocCommand::Close(tab.id)));
                    ui.close();
                }
            });
        }
    });
}
