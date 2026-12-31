//! The Settings page: General, Theme, Terminal and Layout, one tab each.

use crate::fonts::{self, FontList};
use crate::i18n::{t, Lang};
use crate::theme::{self, pal, CursorStyle, Settings};
use crate::widgets::{pill, rad};
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, RichText, Stroke, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

/// Lets the font list draw each name in its own typeface, loading a font only when it is first shown.
struct PreviewFonts;

impl egui::epaint::text::FontProvider for PreviewFonts {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<egui::epaint::text::FontInsert> {
        let FontFamily::Name(n) = family else { return vec![] };
        let Some(path) = n.strip_prefix("pv:") else { return vec![] };
        let Ok(bytes) = std::fs::read(path) else { return vec![] };
        vec![egui::epaint::text::FontInsert {
            name: n.to_string(),
            data: egui::FontData::from_owned(bytes),
            families: vec![egui::epaint::text::InsertFontFamily { family: family.clone(), priority: egui::epaint::text::FontPriority::Highest }],
        }]
    }
}

fn preview_family(path: &str) -> FontFamily {
    if path.is_empty() {
        FontFamily::Monospace
    } else {
        FontFamily::Name(Arc::from(format!("pv:{path}")))
    }
}

/// What the settings page remembers between frames.
#[derive(Default)]
pub struct SettingsUi {
    pub tab: usize,
    pub list: FontList,
    pub search: String,
    pub hide_non_mono: bool,
    pub names: HashMap<String, String>,
    pub message: Option<String>,
    pub lang_message: Option<String>,
    pub cmd_enabled: Option<bool>,
    pub cmd_message: Option<String>,
    installed: bool,
}

impl SettingsUi {
    pub fn new() -> Self {
        SettingsUi { hide_non_mono: true, ..Default::default() }
    }
    fn name_of(&mut self, path: &str) -> String {
        if let Some(n) = self.names.get(path) {
            return n.clone();
        }
        let n = fonts::describe_file(std::path::Path::new(path))
            .map(|f| f.name)
            .unwrap_or_else(|| std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        self.names.insert(path.to_string(), n.clone());
        n
    }
}

fn color_row(ui: &mut egui::Ui, label: &str, c: &mut Color32) {
    ui.horizontal(|ui| {
        ui.color_edit_button_srgba(c);
        ui.label(RichText::new(label).size(13.0));
    });
}

const SIZES: [u32; 17] = [8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 28, 32, 36];

/// A font box like the one in a word processor: each name is drawn in its own typeface.
fn font_picker(ui: &mut egui::Ui, st: &mut Settings, fu: &mut SettingsUi) {
    let p = pal();
    if !fu.installed {
        ui.ctx().add_font_provider(Arc::new(PreviewFonts));
        fu.installed = true;
    }
    fu.list.start(ui.ctx());
    let default_path = "C:/Windows/Fonts/CascadiaMono.ttf";
    let default_name = t("Default (Cascadia Mono)");
    let current_path = if st.mono_path.is_empty() {
        if std::path::Path::new(default_path).exists() { default_path.to_string() } else { String::new() }
    } else {
        st.mono_path.clone()
    };
    let current_name = if st.mono_path.is_empty() { default_name.to_string() } else { fu.name_of(&st.mono_path.clone()) };

    ui.horizontal_wrapped(|ui| {
        let shown = RichText::new(&current_name).size(15.0).family(preview_family(&current_path));
        egui::ComboBox::from_id_salt("fontbox").width(230.0).selected_text(shown).height(380.0).show_ui(ui, |ui| {
            ui.set_min_width(320.0);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut fu.search).hint_text(t("Search fonts…")).desired_width(170.0));
                ui.checkbox(&mut fu.hide_non_mono, t("Terminal fonts only")).on_hover_text(t("Terminal fonts have every character the same width"));
            });
            ui.add_space(4.0);

            // rows: (name, path, tag)
            let q = fu.search.to_lowercase();
            let mut rows: Vec<(String, String, &'static str)> = vec![];
            if q.is_empty() || default_name.to_lowercase().contains(&q) || "cascadia".contains(&q) {
                rows.push((default_name.to_string(), String::new(), ""));
            }
            for path in st.custom_fonts.clone() {
                let n = fu.name_of(&path);
                if q.is_empty() || n.to_lowercase().contains(&q) {
                    rows.push((n, path, "mine"));
                }
            }
            let ready = fu.list.get();
            match &ready {
                None => {
                    ui.label(RichText::new(t("Looking for the installed fonts…")).size(13.0).color(p.dim));
                }
                Some(all) => {
                    for f in all {
                        if (fu.hide_non_mono && !f.mono) || (!q.is_empty() && !f.name.to_lowercase().contains(&q)) {
                            continue;
                        }
                        rows.push((f.name.clone(), f.path.clone(), ""));
                    }
                }
            }
            let mut remove: Option<String> = None;
            egui::ScrollArea::vertical().id_salt("fontlist").max_height(290.0).auto_shrink([false, false]).show_rows(ui, 28.0, rows.len(), |ui, range| {
                for i in range {
                    let (name, path, tag) = &rows[i];
                    let fam = if path.is_empty() { preview_family(default_path) } else { preview_family(path) };
                    ui.horizontal(|ui| {
                        let on = st.mono_path == *path;
                        if ui.selectable_label(on, RichText::new(name).size(16.0).family(fam)).clicked() {
                            st.mono_path = path.clone();
                            ui.close();
                        }
                        if !tag.is_empty() {
                            ui.label(RichText::new(t(tag)).size(11.0).color(p.dim));
                            if ui.small_button(t("remove")).clicked() {
                                remove = Some(path.clone());
                            }
                        }
                    });
                }
            });
            if let Some(r) = remove {
                st.custom_fonts.retain(|x| *x != r);
                if st.mono_path == r {
                    st.mono_path.clear();
                }
            }
            if let Some(all) = &ready {
                ui.label(RichText::new(format!("{} {}", all.len(), t("fonts installed"))).size(11.5).color(p.dim));
            }
            ui.add_space(2.0);
            if ui.button(t("＋  Add a new font…")).on_hover_text(t("Pick a .ttf, .otf or .ttc file")).clicked() {
                fu.message = None;
                if let Some(path) = rfd::FileDialog::new().add_filter("Fonts", &["ttf", "otf", "ttc"]).pick_file() {
                    let s = path.to_string_lossy().to_string();
                    if fonts::describe_file(&path).is_some() {
                        if !st.custom_fonts.contains(&s) {
                            st.custom_fonts.push(s.clone());
                        }
                        st.mono_path = s;
                        ui.close();
                    } else {
                        fu.message = Some(t("I could not read that file as a font.").to_string());
                    }
                }
            }
        });
        // size box, like the one next to the font name in a word processor
        egui::ComboBox::from_id_salt("sizebox").width(52.0).selected_text(format!("{}", st.font_size.round() as u32)).height(300.0).show_ui(ui, |ui| {
            for s in SIZES {
                if ui.selectable_label(st.font_size.round() as u32 == s, format!("{s}")).clicked() {
                    st.font_size = s as f32;
                    ui.close();
                }
            }
        });
        if ui.small_button("A−").on_hover_text(t("Smaller")).clicked() {
            st.font_size = (st.font_size - 1.0).max(8.0);
        }
        if ui.small_button("A+").on_hover_text(t("Larger")).clicked() {
            st.font_size = (st.font_size + 1.0).min(36.0);
        }
    });
    if let Some(m) = &fu.message {
        ui.label(RichText::new(m).size(12.5).color(p.bad));
    }
    ui.add_space(6.0);
    // live sample
    egui::Frame::new().fill(p.bg).stroke(Stroke::new(1.0, p.line)).corner_radius(CornerRadius::same(st.radius)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let f = FontId::new(st.font_size, preview_family(&current_path));
        ui.label(RichText::new("AaBbCc 0123456789 {}[]<>").font(f.clone()).color(p.text));
        ui.label(RichText::new("C:\\Users\\you> echo hello").font(f).color(p.accent));
    });
}

fn heading(ui: &mut egui::Ui, text: &str) {
    let p = pal();
    ui.add_space(12.0);
    ui.label(RichText::new(text).size(14.5).strong().color(p.accent));
    ui.add_space(4.0);
}

fn tab_general(ui: &mut egui::Ui, st: &mut Settings, su: &mut SettingsUi) {
    let p = pal();
    heading(ui, t("Language"));
    ui.add(egui::Label::new(RichText::new(t("The language of the whole interface.")).size(12.5).color(p.dim)).wrap());
    ui.add_space(4.0);
    let w = ((ui.available_width() - 16.0) / 2.0).clamp(110.0, 200.0);
    let mut remove: Option<Lang> = None;
    ui.horizontal_wrapped(|ui| {
        for l in Lang::all() {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 44.0), egui::Sense::click());
            let on = st.lang == l;
            let fill = if on { p.hover } else if resp.hovered() { p.hover.gamma_multiply(0.7) } else { p.hover.gamma_multiply(0.35) };
            ui.painter().rect_filled(r, rad(st), fill);
            ui.painter().rect_stroke(r, rad(st), Stroke::new(if on { 2.0 } else { 1.0 }, if on { p.accent } else { p.line }), egui::StrokeKind::Inside);
            ui.painter().text(r.min + Vec2::new(14.0, 16.0), egui::Align2::LEFT_CENTER, l.native(), FontId::proportional(14.5), p.text);
            let sub = if l.is_custom() { t("added by you").to_string() } else { l.code().to_uppercase() };
            ui.painter().text(r.min + Vec2::new(14.0, 33.0), egui::Align2::LEFT_CENTER, sub, FontId::proportional(10.5), p.dim);
            let mut clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
            if l.is_custom() {
                // a small × to forget a language that was added
                let xr = egui::Rect::from_center_size(r.right_top() + Vec2::new(-16.0, 16.0), Vec2::splat(22.0));
                let xresp = ui.interact(xr, ui.id().with(("forget_lang", l.code())), egui::Sense::click());
                ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, "×", FontId::proportional(16.0), if xresp.hovered() { p.text } else { p.dim });
                if xresp.on_hover_text(t("Remove this language")).clicked() {
                    remove = Some(l);
                    clicked = false;
                }
            }
            if clicked {
                st.lang = l;
            }
        }
    });
    if let Some(l) = remove {
        if st.lang == l {
            st.lang = Lang::En;
        }
        crate::i18n::remove_custom(l);
    }

    // any other language: translate a template file and add it
    ui.add_space(10.0);
    ui.add(egui::Label::new(RichText::new(t("Need another language? Save the template, translate the text that follows the equals sign on each line in any text editor, then add the file here.")).size(12.5).color(p.dim)).wrap());
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button(t("Save a template to translate…")).clicked() {
            su.lang_message = None;
            if let Some(path) = rfd::FileDialog::new().set_file_name("my-language.lang").add_filter("Language", &["lang", "txt"]).save_file() {
                su.lang_message = Some(match std::fs::write(&path, crate::i18n::template()) {
                    Ok(()) => t("Template saved. Translate it and add it back here.").to_string(),
                    Err(_) => t("I could not save the template.").to_string(),
                });
            }
        }
        if ui.button(t("＋  Add a language…")).clicked() {
            su.lang_message = None;
            if let Some(path) = rfd::FileDialog::new().add_filter("Language", &["lang", "txt"]).pick_file() {
                match crate::i18n::add_from_file(&path) {
                    Ok(l) => {
                        st.lang = l;
                        su.lang_message = Some(t("Language added.").to_string());
                    }
                    Err(_) => su.lang_message = Some(t("I could not read that language file. It needs a “@name” line and some translated lines.").to_string()),
                }
            }
        }
    });
    if let Some(m) = &su.lang_message {
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(m).size(12.5).color(p.accent)).wrap());
    }

    // type `multicmd` in CMD or PowerShell
    heading(ui, t("Open from CMD and PowerShell"));
    ui.add(egui::Label::new(RichText::new(t("Type multicmd in any CMD or PowerShell window to open the app. This adds the app's folder to your PATH, only for your user.")).size(12.5).color(p.dim)).wrap());
    ui.add_space(4.0);
    let enabled = *su.cmd_enabled.get_or_insert_with(crate::command::enabled);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(if enabled { t("Enabled: type multicmd in a new CMD or PowerShell window.") } else { t("Not enabled yet.") }).size(13.0).color(if enabled { p.accent } else { p.dim }));
    });
    ui.add_space(2.0);
    if ui.button(if enabled { t("Disable the command") } else { t("Enable the command") }).clicked() {
        su.cmd_message = Some(match crate::command::set_enabled(!enabled) {
            Ok(()) => if enabled { t("Done. The command multicmd was removed from your PATH.") } else { t("Done. Open a new CMD or PowerShell window and type: multicmd") }.to_string(),
            Err(_) => t("I could not change your PATH.").to_string(),
        });
        su.cmd_enabled = None;
    }
    if let Some(m) = &su.cmd_message {
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(m).size(12.5).color(p.accent)).wrap());
    }

    heading(ui, t("Start over"));
    if ui.button(t("Reset everything")).clicked() {
        let keep = st.custom_fonts.clone();
        let lang = st.lang;
        *st = Settings::default();
        st.custom_fonts = keep;
        st.lang = lang;
    }
    ui.add_space(8.0);
    ui.label(RichText::new(t("Your choices are saved automatically.")).size(12.0).color(p.dim));
}

fn tab_theme(ui: &mut egui::Ui, st: &mut Settings) {
    let p = pal();
    heading(ui, t("Mode"));
    ui.horizontal(|ui| {
        ui.selectable_value(&mut st.light, false, t("Dark"));
        ui.selectable_value(&mut st.light, true, t("Light"));
    });

    heading(ui, t("Ready-made themes"));
    ui.horizontal_wrapped(|ui| {
        let light_mode = st.light;
        for pr in theme::presets().into_iter().filter(|x| x.light == light_mode) {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(98.0, 44.0), egui::Sense::click());
            let on = st.pal() == pr.pal;
            ui.painter().rect_filled(r, CornerRadius::same(st.radius), pr.pal.bg);
            ui.painter().rect_stroke(
                r,
                CornerRadius::same(st.radius),
                Stroke::new(if on { 2.0 } else { 1.0 }, if on { pr.pal.accent } else { pr.pal.line }),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(r.min + Vec2::new(10.0, 14.0), egui::Align2::LEFT_CENTER, t(pr.name), FontId::proportional(12.5), pr.pal.text);
            for (i, col) in [pr.pal.accent, pr.pal.ansi[2], pr.pal.ansi[4]].into_iter().enumerate() {
                ui.painter().circle_filled(r.min + Vec2::new(14.0 + i as f32 * 12.0, 31.0), 4.0, col);
            }
            if resp.clicked() {
                *st.pal_mut() = pr.pal;
            }
        }
    });

    heading(ui, t("Colours"));
    egui::Grid::new("colors").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
        let pm = st.pal_mut();
        color_row(ui, t("Terminal background"), &mut pm.bg);
        color_row(ui, t("Sidebar and backdrop"), &mut pm.sidebar);
        ui.end_row();
        color_row(ui, t("Buttons and highlight"), &mut pm.hover);
        color_row(ui, t("Lines"), &mut pm.line);
        ui.end_row();
        color_row(ui, t("Text"), &mut pm.text);
        color_row(ui, t("Secondary text"), &mut pm.dim);
        ui.end_row();
        color_row(ui, t("Accent"), &mut pm.accent);
        color_row(ui, t("Errors"), &mut pm.bad);
        ui.end_row();
        color_row(ui, t("Selection"), &mut pm.selection);
        color_row(ui, t("Cursor"), &mut pm.cursor);
        ui.end_row();
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new(RichText::new(t("Program colours (16)")).size(13.0)).show(ui, |ui| {
        ui.add(
            egui::Label::new(
                RichText::new(t("Terminal programs (git, claude, dir…) paint their text with 16 standard colours: 8 normal and 8 bright. Changing them changes how the colours of those programs look."))
                    .size(12.0)
                    .color(p.dim),
            )
            .wrap(),
        );
        let names = [t("Black"), t("Red"), t("Green"), t("Yellow"), t("Blue"), t("Magenta"), t("Cyan"), t("White")];
        let pm = st.pal_mut();
        for row in 0..2 {
            ui.horizontal(|ui| {
                for i in 0..8 {
                    let idx = row * 8 + i;
                    ui.color_edit_button_srgba(&mut pm.ansi[idx]).on_hover_text(format!("{}{}", names[i], if row == 1 { format!(" {}", t("(bright)")) } else { String::new() }));
                }
            });
        }
    });
    ui.add_space(10.0);
    if ui.button(t("Reset the colours of this mode")).clicked() {
        *st.pal_mut() = theme::default_palette(st.light);
    }
}

fn tab_terminal(ui: &mut egui::Ui, st: &mut Settings, su: &mut SettingsUi) {
    heading(ui, t("Terminal font"));
    font_picker(ui, st, su);

    heading(ui, t("Spacing"));
    egui::Grid::new("fonts").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
        ui.label(t("Line spacing"));
        ui.add(egui::Slider::new(&mut st.line_h, 1.0..=2.0).step_by(0.02));
        ui.end_row();
    });

    heading(ui, t("Cursor"));
    ui.horizontal(|ui| {
        ui.selectable_value(&mut st.cursor, CursorStyle::Block, t("Block"));
        ui.selectable_value(&mut st.cursor, CursorStyle::Bar, t("Bar"));
        ui.selectable_value(&mut st.cursor, CursorStyle::Underline, t("Underline"));
    });
}

fn tab_layout(ui: &mut egui::Ui, st: &mut Settings) {
    heading(ui, t("Size and shape"));
    egui::Grid::new("shape").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
        ui.label(t("Application zoom"));
        ui.add(egui::Slider::new(&mut st.ui_scale, 0.7..=1.8).step_by(0.05));
        ui.end_row();
        ui.label(t("Sidebar width"));
        ui.add(egui::Slider::new(&mut st.sidebar_w, 150.0..=360.0).step_by(2.0));
        ui.end_row();
        ui.label(t("Roundness"));
        let mut r = st.radius as f32;
        ui.add(egui::Slider::new(&mut r, 0.0..=16.0).step_by(1.0));
        st.radius = r as u8;
        ui.end_row();
    });
    heading(ui, t("Terminals"));
    ui.checkbox(&mut st.pane_lines, t("Outline around the terminals"));
    ui.checkbox(&mut st.focus_bar, t("Mark on the active terminal (coloured bar on top)"));
}

/// The whole page, with its tabs.
pub fn settings_content(ui: &mut egui::Ui, st: &mut Settings, su: &mut SettingsUi) {
    let tabs = [t("General"), t("Theme"), t("Terminal"), t("Layout")];
    let snapshot = st.clone();
    ui.horizontal_wrapped(|ui| {
        for (i, label) in tabs.into_iter().enumerate() {
            if pill(ui, &snapshot, label, su.tab == i, false).clicked() {
                su.tab = i;
            }
        }
    });
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("settings_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(2.0);
        match su.tab {
            0 => tab_general(ui, st, su),
            1 => tab_theme(ui, st),
            2 => tab_terminal(ui, st, su),
            _ => tab_layout(ui, st),
        }
        ui.add_space(16.0);
    });
}
