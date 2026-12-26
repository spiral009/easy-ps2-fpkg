#![cfg_attr(not(test), windows_subsystem = "windows")]

mod art;
mod convert;
mod i18n;

use std::collections::VecDeque;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use art::Slot;
use convert::{Error, Failure, Progress, Request, Stage, TITLE_MAX};
use eframe::egui::{
    self, Align, Color32, FontFamily, FontId, Layout, RichText, Theme, text::LayoutJob,
};
use i18n::{Lang, Texts};
use lucide_icons::{Icon, LUCIDE_FONT_BYTES};

const ACCENT: Color32 = Color32::from_rgb(0x1d, 0x4e, 0xd8);
const BUTTON_HEIGHT: f32 = 44.0;
const LOG_MAX: usize = 500;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([540.0, 720.0])
            .with_min_inner_size([380.0, 460.0]),
        ..Default::default()
    };
    let lang = Lang::preferred();
    eframe::run_native(
        lang.texts().app_title,
        options,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx, lang);
            // "Open with" and dropping a game on the .exe pass it as the argument.
            if let Some(game) = std::env::args_os().nth(1) {
                app.pick_game(game.into());
            }
            Ok(Box::new(app))
        }),
    )
}

enum Message {
    Progress(Progress),
    End(Result<PathBuf, Error>),
}

struct Task {
    rx: Receiver<Message>,
    cancel: Arc<AtomicBool>,
    thread: JoinHandle<()>,
    start: Instant,
    stage: Stage,
}

struct App {
    lang: Lang,
    request: Request,
    size: u64,
    /// The user chose the destination; changing the game must not move it.
    output_chosen: bool,
    previews: [Option<egui::TextureHandle>; 3],
    task: Option<Task>,
    result: Option<Result<PathBuf, Error>>,
    log: VecDeque<String>,
}

fn icon_family() -> FontFamily {
    FontFamily::Name("lucide".into())
}

/// The default fonts have no Chinese or Arabic; Windows ships both.
fn set_fonts(ctx: &egui::Context, lang: Lang) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "lucide".into(),
        Arc::new(egui::FontData::from_static(LUCIDE_FONT_BYTES)),
    );
    fonts.families.insert(icon_family(), vec!["lucide".into()]);
    let system = PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()));
    for (name, file) in [("arabic", "segoeui.ttf"), ("chinese", "msyh.ttc")] {
        let Ok(bytes) = std::fs::read(system.join("Fonts").join(file)) else {
            continue;
        };
        fonts
            .font_data
            .insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            let chain = fonts.families.entry(family.clone()).or_default();
            // In Arabic, spaces and punctuation must come from the same face as
            // the letters, or the word is split and drawn left to right.
            if name == "arabic" && lang.rtl() && family == FontFamily::Proportional {
                chain.insert(0, name.into());
            } else {
                chain.push(name.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}

fn format(font: FontId) -> egui::TextFormat {
    egui::TextFormat {
        font_id: font,
        color: Color32::PLACEHOLDER,
        valign: Align::Center,
        ..Default::default()
    }
}

/// Appends `text` in visual order.
fn append_text(job: &mut LayoutJob, lang: Lang, text: &str, size: f32, lead: f32) {
    if !lang.rtl() {
        job.append(text, lead, format(FontId::proportional(size)));
        return;
    }
    for (i, token) in i18n::tokens(text).iter().rev().enumerate() {
        let space = if i == 0 { lead } else { size * 0.28 };
        job.append(token, space, format(FontId::proportional(size)));
    }
}

fn plain(lang: Lang, text: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    append_text(&mut job, lang, text, size, 0.0);
    job
}

/// A Lucide icon beside a text; the icon leads in the reading direction.
fn with_icon(lang: Lang, icon: Icon, text: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let glyph = char::from(icon).to_string();
    let glyph_format = || format(FontId::new(size, icon_family()));
    if text.is_empty() {
        job.append(&glyph, 0.0, glyph_format());
    } else if lang.rtl() {
        append_text(&mut job, lang, text, size, 0.0);
        job.append(&glyph, 8.0, glyph_format());
    } else {
        job.append(&glyph, 0.0, glyph_format());
        append_text(&mut job, lang, text, size, 8.0);
    }
    job
}

/// A wrapping paragraph. Right-to-left text is broken into lines here, because
/// wrapping text already in visual order would put the last words first.
fn paragraph(ui: &mut egui::Ui, lang: Lang, text: &str) {
    let size = egui::TextStyle::Body.resolve(ui.style()).size;
    if !lang.rtl() {
        ui.label(text);
        return;
    }
    let width = ui.available_width();
    let mut line = String::new();
    for token in i18n::tokens(text) {
        let longer = if line.is_empty() {
            token.clone()
        } else {
            format!("{line} {token}")
        };
        let measured = ui.painter().layout_job(plain(lang, &longer, size)).size().x;
        if measured > width && !line.is_empty() {
            ui.label(plain(lang, &line, size));
            line = token;
        } else {
            line = longer;
        }
    }
    ui.label(plain(lang, &line, size));
}

fn button(ui: &mut egui::Ui, lang: Lang, icon: Icon, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(with_icon(lang, icon, text, 15.0))
            .min_size([BUTTON_HEIGHT, BUTTON_HEIGHT].into()),
    )
}

/// Name read by screen readers, without the icon character.
fn named(response: egui::Response, name: &str) -> egui::Response {
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), name));
    response
}

/// A row that runs in the reading direction.
fn row(ui: &mut egui::Ui, lang: Lang, height: f32, content: impl FnOnce(&mut egui::Ui)) {
    let layout = if lang.rtl() {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    let size = egui::vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, layout.with_main_wrap(true), content);
}

fn start_align(lang: Lang) -> Layout {
    Layout::top_down(if lang.rtl() { Align::Max } else { Align::Min })
}

fn card(ui: &mut egui::Ui, lang: Lang, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style())
        .inner_margin(16)
        .corner_radius(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(start_align(lang), |ui| {
                let mut heading = plain(lang, title, 16.0);
                let strong = ui.visuals().strong_text_color();
                for section in &mut heading.sections {
                    section.format.color = strong;
                }
                ui.label(heading);
                ui.add_space(8.0);
                content(ui);
            });
        });
    ui.add_space(12.0);
}

fn readable_size(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 30 => format!("{:.2} GB", b as f64 / (1u64 << 30) as f64),
        b => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64),
    }
}

fn show_in_folder(file: &Path) {
    // Explorer wants quotes around the path only; Windows names cannot contain quotes.
    let _ = std::process::Command::new("explorer")
        .raw_arg(format!("/select,\"{}\"", file.display()))
        .spawn();
}

impl App {
    fn new(ctx: &egui::Context, lang: Lang) -> Self {
        set_fonts(ctx, lang);
        ctx.set_theme(Theme::Light);
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(14.0, 8.0);
            style.spacing.interact_size.y = 32.0;
            for font in style.text_styles.values_mut() {
                font.size *= 1.1;
            }
        });
        App {
            lang,
            request: Request {
                auto_art: true,
                ..Default::default()
            },
            size: 0,
            output_chosen: false,
            previews: Default::default(),
            task: None,
            result: None,
            log: VecDeque::new(),
        }
    }

    fn set_lang(&mut self, ctx: &egui::Context, lang: Lang) {
        self.lang = lang;
        lang.remember();
        set_fonts(ctx, lang);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(lang.texts().app_title.into()));
    }

    fn texts(&self) -> &'static Texts {
        self.lang.texts()
    }

    fn pick_game(&mut self, file: PathBuf) {
        if !convert::accepted_extension(&file) {
            self.result = Some(Err(Error::Failed(Failure::Format, None)));
            return;
        }
        self.size = file.metadata().map(|m| m.len()).unwrap_or(0);
        if !self.output_chosen {
            self.request.output = file.parent().map(Path::to_path_buf).unwrap_or_default();
        }
        // The name and the pictures belong to the previous game.
        self.request.title.clear();
        self.request.images.clear();
        self.previews = Default::default();
        self.request.input = file;
        self.result = None;
        self.log.clear();
    }

    fn clear_image(&mut self, slot: Slot) {
        self.request.images.retain(|(s, _)| *s != slot);
        self.previews[slot as usize] = None;
    }

    fn pick_image(&mut self, ctx: &egui::Context, slot: Slot, file: &Path) {
        let Some(picture) = art::prepare(file, slot) else {
            self.result = Some(Err(Error::Failed(Failure::BadImage, None)));
            return;
        };
        let small =
            image::imageops::thumbnail(&picture, picture.width() * 72 / picture.height(), 72);
        let preview = egui::ColorImage::from_rgb(
            [small.width() as usize, small.height() as usize],
            small.as_raw(),
        );
        self.clear_image(slot);
        self.previews[slot as usize] =
            Some(ctx.load_texture(slot.file_name(), preview, egui::TextureOptions::LINEAR));
        self.request.images.push((slot, Arc::new(picture)));
        self.result = None;
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (request, signal, ctx) = (self.request.clone(), cancel.clone(), ctx.clone());
        let thread = thread::spawn(move || {
            let end = convert::convert(&request, &signal, |progress| {
                let _ = tx.send(Message::Progress(progress));
                ctx.request_repaint();
            });
            let _ = tx.send(Message::End(end));
            ctx.request_repaint();
        });
        self.result = None;
        self.log.clear();
        self.task = Some(Task {
            rx,
            cancel,
            thread,
            start: Instant::now(),
            stage: Stage::Preparing,
        });
    }

    fn receive(&mut self) {
        let Some(task) = &mut self.task else {
            return;
        };
        let mut end = None;
        while let Ok(message) = task.rx.try_recv() {
            match message {
                Message::Progress(Progress::Stage(s)) => task.stage = s,
                Message::Progress(Progress::Line(l)) => {
                    if self.log.len() == LOG_MAX {
                        self.log.pop_front();
                    }
                    self.log.push_back(l);
                }
                Message::End(r) => end = Some(r),
            }
        }
        if end.is_none() && task.thread.is_finished() {
            end = Some(Err(Error::Failed(Failure::Stopped, None)));
        }
        if end.is_some() {
            self.result = end;
            self.task = None;
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let (lang, t) = (self.lang, self.texts());
        row(ui, lang, BUTTON_HEIGHT, |ui| {
            let mut title = plain(lang, t.app_title, 24.0);
            let strong = ui.visuals().strong_text_color();
            for section in &mut title.sections {
                section.format.color = strong;
            }
            ui.label(title);
        });
        row(ui, lang, BUTTON_HEIGHT, |ui| {
            let dark = ui.ctx().theme() == Theme::Dark;
            let (icon, hint, next) = if dark {
                (Icon::Sun, t.light_theme, Theme::Light)
            } else {
                (Icon::Moon, t.dark_theme, Theme::Dark)
            };
            if named(button(ui, lang, icon, ""), hint)
                .on_hover_text(plain(lang, hint, 14.0))
                .clicked()
            {
                ui.ctx().set_theme(next);
            }
            let globe = ui.label(
                RichText::new(char::from(Icon::Languages).to_string())
                    .family(icon_family())
                    .size(18.0),
            );
            let mut chosen = lang;
            egui::ComboBox::from_id_salt("language")
                .selected_text(lang.native_name())
                .show_ui(ui, |ui| {
                    for option in Lang::ALL {
                        ui.selectable_value(&mut chosen, option, option.native_name());
                    }
                })
                .response
                .labelled_by(globe.id)
                .on_hover_text(plain(lang, t.language, 14.0));
            if chosen != lang {
                let ctx = ui.ctx().clone();
                self.set_lang(&ctx, chosen);
            }
        });
        ui.add_space(8.0);
    }

    fn images(&mut self, ui: &mut egui::Ui) {
        let (lang, t) = (self.lang, self.texts());
        card(ui, lang, t.images, |ui| {
            paragraph(ui, lang, t.images_hint);
            for slot in Slot::ALL {
                ui.separator();
                let (width, height) = slot.size();
                row(ui, lang, 72.0, |ui| {
                    let frame = egui::vec2(128.0, 72.0);
                    let (area, _) = ui.allocate_exact_size(frame, egui::Sense::hover());
                    let preview_width = 72.0 * width as f32 / height as f32;
                    let picture = egui::Rect::from_center_size(
                        area.center(),
                        egui::vec2(preview_width, 72.0),
                    );
                    ui.painter()
                        .rect_filled(picture, 6.0, ui.visuals().faint_bg_color);
                    match &self.previews[slot as usize] {
                        Some(texture) => {
                            egui::Image::new(texture).paint_at(ui, picture);
                        }
                        None => {
                            ui.painter().text(
                                picture.center(),
                                egui::Align2::CENTER_CENTER,
                                char::from(Icon::Image),
                                FontId::new(24.0, icon_family()),
                                ui.visuals().weak_text_color(),
                            );
                        }
                    }
                    ui.vertical(|ui| {
                        ui.with_layout(start_align(lang), |ui| {
                            ui.label(plain(lang, t.slot(slot), 15.0));
                            ui.label(RichText::new(format!("{width}×{height}")).weak().small());
                            row(ui, lang, BUTTON_HEIGHT, |ui| {
                                if button(ui, lang, Icon::ImagePlus, t.choose_image).clicked()
                                    && let Some(file) = rfd::FileDialog::new()
                                        .add_filter(t.image_filter, &art::EXTENSIONS)
                                        .pick_file()
                                {
                                    let ctx = ui.ctx().clone();
                                    self.pick_image(&ctx, slot, &file);
                                }
                                if self.previews[slot as usize].is_some() {
                                    if named(button(ui, lang, Icon::Trash2, ""), t.remove)
                                        .on_hover_text(plain(lang, t.remove, 14.0))
                                        .clicked()
                                    {
                                        self.clear_image(slot);
                                    }
                                } else {
                                    ui.label(plain(lang, t.automatic, 14.0));
                                }
                            });
                        });
                    });
                });
            }
        });
    }

    fn form(&mut self, ui: &mut egui::Ui) {
        let (lang, t) = (self.lang, self.texts());
        let chosen = !self.request.input.as_os_str().is_empty();
        card(ui, lang, t.game, |ui| {
            if chosen {
                let name = self.request.input.file_name().unwrap_or_default();
                ui.label(RichText::new(name.to_string_lossy()).strong());
                ui.label(readable_size(self.size));
            } else {
                paragraph(ui, lang, t.drop_hint);
                ui.label(RichText::new(convert::EXTENSIONS.join(" · ").to_uppercase()).weak());
            }
            if button(ui, lang, Icon::Disc3, t.choose_game).clicked()
                && let Some(file) = rfd::FileDialog::new()
                    .add_filter(t.game_filter, &convert::EXTENSIONS)
                    .pick_file()
            {
                self.pick_game(file);
            }
        });

        if chosen {
            self.images(ui);
        }

        card(ui, lang, t.save_to, |ui| {
            if self.request.output.as_os_str().is_empty() {
                paragraph(ui, lang, t.save_default);
            } else {
                ui.label(self.request.output.display().to_string());
            }
            if button(ui, lang, Icon::FolderOpen, t.change_folder).clicked()
                && let Some(folder) = rfd::FileDialog::new().pick_folder()
            {
                self.request.output = folder;
                self.output_chosen = true;
            }
        });

        egui::CollapsingHeader::new(plain(lang, t.advanced, 15.0))
            .id_salt("advanced")
            .show(ui, |ui| {
                ui.with_layout(start_align(lang), |ui| self.advanced(ui));
            });
    }

    fn advanced(&mut self, ui: &mut egui::Ui) {
        let (lang, t) = (self.lang, self.texts());
        let label = ui.label(plain(lang, t.console_name, 14.0));
        ui.add(
            egui::TextEdit::singleline(&mut self.request.title)
                .char_limit(TITLE_MAX)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
        row(ui, lang, 32.0, |ui| {
            ui.label(plain(lang, t.emulator, 14.0));
            ui.radio_value(&mut self.request.rogue, false, "Jak v2");
            ui.radio_value(&mut self.request.rogue, true, "Rogue v1");
        });
        ui.checkbox(
            &mut self.request.native_resolution,
            plain(lang, t.native_resolution, 15.0),
        );
        ui.checkbox(
            &mut self.request.auto_art,
            plain(lang, t.download_cover, 15.0),
        );
        ui.add_space(8.0);
        match &self.request.external_converter {
            Some(exe) => {
                ui.label(plain(lang, t.external_converter, 14.0));
                ui.label(exe.display().to_string());
            }
            None => {
                ui.label(plain(lang, t.builtin_converter, 14.0));
            }
        }
        row(ui, lang, BUTTON_HEIGHT, |ui| {
            if button(ui, lang, Icon::FileCog, t.other_exe).clicked()
                && let Some(exe) = rfd::FileDialog::new()
                    .add_filter(t.program_filter, &["exe"])
                    .pick_file()
            {
                self.request.external_converter = Some(exe);
            }
            if self.request.external_converter.is_some()
                && button(ui, lang, Icon::Undo2, t.use_builtin).clicked()
            {
                self.request.external_converter = None;
            }
        });
    }

    fn status(&mut self, ui: &mut egui::Ui) {
        let (lang, t) = (self.lang, self.texts());
        match &self.result {
            Some(Ok(package)) => card(ui, lang, t.ready, |ui| {
                ui.label(with_icon(lang, Icon::CircleCheck, t.done, 15.0));
                ui.label(package.display().to_string());
                if button(ui, lang, Icon::FolderOpen, t.show_in_folder).clicked() {
                    show_in_folder(package);
                }
            }),
            Some(Err(Error::Failed(failure, detail))) => card(ui, lang, t.failed, |ui| {
                ui.visuals_mut().override_text_color = Some(ui.visuals().error_fg_color);
                ui.label(
                    RichText::new(char::from(Icon::TriangleAlert).to_string())
                        .family(icon_family())
                        .size(20.0),
                );
                paragraph(ui, lang, t.failure(*failure));
                if let Some(detail) = detail {
                    ui.label(detail);
                }
            }),
            Some(Err(Error::Cancelled)) => {
                ui.with_layout(start_align(lang), |ui| paragraph(ui, lang, t.cancelled));
            }
            None => {}
        }
        if !self.log.is_empty() {
            egui::CollapsingHeader::new(plain(lang, t.details, 15.0))
                .id_salt("details")
                .show(ui, |ui| {
                    for line in &self.log {
                        ui.monospace(line);
                    }
                });
        }
    }

    fn action_bar(&mut self, ui: &mut egui::Ui) {
        let (lang, t) = (self.lang, self.texts());
        ui.add_space(12.0);
        if let Some(task) = &self.task {
            let seconds = task.start.elapsed().as_secs();
            let n = task.stage as u8;
            ui.with_layout(start_align(lang), |ui| {
                ui.label(plain(lang, &t.step(n), 15.0));
                ui.label(plain(lang, t.stage(task.stage), 15.0));
                ui.label(format!("{:02}:{:02}", seconds / 60, seconds % 60));
            });
            let fraction = f32::from(n) / f32::from(Stage::TOTAL + 1);
            ui.add(egui::ProgressBar::new(fraction).animate(true));
            let cancel = egui::Button::new(with_icon(lang, Icon::CircleStop, t.cancel, 17.0))
                .min_size([ui.available_width(), 52.0].into());
            if ui.add(cancel).clicked() {
                task.cancel.store(true, Ordering::Relaxed);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        } else {
            let ready = !self.request.input.as_os_str().is_empty();
            let mut job = with_icon(lang, Icon::Play, t.convert, 17.0);
            for section in &mut job.sections {
                section.format.color = Color32::WHITE;
            }
            let start = egui::Button::new(job)
                .fill(ACCENT)
                .min_size([ui.available_width(), 52.0].into());
            // The button lines its text up with the layout it sits in.
            let start = ui.with_layout(start_align(lang), |ui| ui.add_enabled(ready, start));
            if start.inner.clicked() {
                let ctx = ui.ctx().clone();
                self.start(&ctx);
            }
        }
        ui.add_space(12.0);
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive();
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(file) = dropped
            && self.task.is_none()
        {
            self.pick_game(file);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::bottom("action").show(ui, |ui| self.action_bar(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.add_space(8.0);
                    self.header(ui);
                    let idle = self.task.is_none();
                    // The result goes on top so it is never hidden below the fold.
                    self.status(ui);
                    ui.add_enabled_ui(idle, |ui| self.form(ui));
                });
        });
    }

    fn on_exit(&mut self) {
        // Closing mid-conversion stops the converter and removes the temporary files.
        if let Some(task) = self.task.take() {
            task.cancel.store(true, Ordering::Relaxed);
            let _ = task.thread.join();
        }
    }
}
