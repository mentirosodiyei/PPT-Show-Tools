//! Window that reproduces the macOS app: same layout, controls, colours,
//! texts and behaviour, in light or dark mode following the system.
use crate::package::{extension, file_name};
use crate::settings::{Settings, SizeChoice, PIXEL_RANGE, SIZE_CHOICES};
use crate::tools::ToolReport;
use crate::verifier::FileValidation;
use crate::{tools, Error};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Rect, RichText, Sense, Stroke};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

// ---------- macOS look ----------

/// Colours measured on the macOS app (light and dark appearance).
struct Palette {
    bg: Color32,
    separator: Color32,
    text: Color32,
    secondary: Color32,
    button: Color32,
    button_hover: Color32,
    button_down: Color32,
    disabled_fill: Color32,
    disabled_text: Color32,
    accent: Color32,
    accent_down: Color32,
    selection: Color32,
    segment: Color32,
    divider: Color32,
    field: Color32,
    field_stroke: Color32,
    sheet: Color32,
    orange: Color32,
    red: Color32,
}
fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: hex(0x1E1E1E),
            separator: hex(0x2E2E2E),
            text: hex(0xDDDDDD),
            secondary: hex(0x969696),
            button: hex(0x303030),
            button_hover: hex(0x383838),
            button_down: hex(0x464646),
            disabled_fill: hex(0x262626),
            disabled_text: hex(0x5A5A5A),
            accent: hex(0x007AFF),
            accent_down: hex(0x0063D1),
            selection: hex(0x0059D1),
            segment: hex(0x303030),
            divider: hex(0x646464),
            field: hex(0x262626),
            field_stroke: hex(0x3E3E3E),
            sheet: hex(0x282828),
            orange: hex(0xFF9F0A),
            red: hex(0xFF453A),
        }
    } else {
        Palette {
            bg: hex(0xFFFFFF),
            separator: hex(0xE5E5E5),
            text: hex(0x262626),
            secondary: hex(0x808080),
            button: hex(0xEBEBEB),
            button_hover: hex(0xE2E2E2),
            button_down: hex(0xD4D4D4),
            disabled_fill: hex(0xF5F5F5),
            disabled_text: hex(0xBFBFBF),
            accent: hex(0x007AFF),
            accent_down: hex(0x0062CC),
            selection: hex(0x0064E1),
            segment: hex(0xEBEBEB),
            divider: hex(0xB4B4B4),
            field: hex(0xFFFFFF),
            field_stroke: hex(0xD4D4D4),
            sheet: hex(0xFFFFFF),
            orange: hex(0xFF9500),
            red: hex(0xFF3B30),
        }
    }
}

fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

const BODY: f32 = 13.0;
const CALLOUT: f32 = 12.0;

#[derive(PartialEq, Clone, Copy)]
enum ButtonKind {
    Normal,
    /// Blue default action, also triggered by Enter (`.keyboardShortcut(.defaultAction)`).
    Default,
}

/// macOS push button: 24 pt high, 12 pt side padding, 6 pt corner radius.
fn mac_button(ui: &mut egui::Ui, p: &Palette, label: &str, kind: ButtonKind, enabled: bool) -> egui::Response {
    let enabled = enabled && ui.is_enabled();
    let galley = ui.painter().layout_no_wrap(label.to_string(), regular(BODY), p.text);
    let size = vec2(galley.size().x + 24.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let down = enabled && response.is_pointer_button_down_on();
    let (fill, text) = if !enabled {
        (p.disabled_fill, p.disabled_text)
    } else if kind == ButtonKind::Default {
        (if down { p.accent_down } else { p.accent }, Color32::WHITE)
    } else {
        (if down { p.button_down } else if response.hovered() { p.button_hover } else { p.button }, p.text)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    let galley = ui.painter().layout_no_wrap(label.to_string(), regular(BODY), text);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, text);
    response
}

/// macOS checkbox: 14 pt rounded square, blue with a white tick when on.
fn checkbox(ui: &mut egui::Ui, p: &Palette, on: &mut bool, text: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(text.to_string(), regular(BODY), p.text);
    let (rect, response) = ui.allocate_exact_size(vec2(22.0 + galley.size().x, 22.0), Sense::click());
    let square = Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), vec2(14.0, 14.0));
    if *on {
        ui.painter().rect_filled(square, CornerRadius::same(3), p.accent);
        let c = square.center();
        ui.painter().line(vec![pos2(c.x - 3.5, c.y + 0.2), pos2(c.x - 1.0, c.y + 2.8), pos2(c.x + 3.8, c.y - 2.8)], Stroke::new(1.8_f32, Color32::WHITE));
    } else {
        ui.painter().rect(square, CornerRadius::same(3), p.field, Stroke::new(1.0_f32, p.field_stroke), egui::StrokeKind::Inside);
    }
    ui.painter().galley(pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
    if response.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// Rounded macOS text field with a grey placeholder.
fn text_field(ui: &mut egui::Ui, p: &Palette, buffer: &mut String, hint: &str, width: f32, id: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(6), p.field, Stroke::new(1.0_f32, p.field_stroke), egui::StrokeKind::Inside);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 4.0))));
    let edit = egui::TextEdit::singleline(buffer).id(egui::Id::new(id)).frame(false).font(regular(BODY)).text_color(p.text).hint_text(RichText::new(hint).color(p.secondary)).desired_width(width - 16.0);
    child.add(edit).changed()
}

/// macOS pop-up button: the current choice and up/down chevrons on the right.
fn popup_button(ui: &mut egui::Ui, p: &Palette, label: &str) -> egui::Response {
    let enabled = ui.is_enabled();
    let galley = ui.painter().layout_no_wrap(label.to_string(), regular(BODY), p.text);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 40.0, 24.0), if enabled { Sense::click() } else { Sense::hover() });
    let down = enabled && response.is_pointer_button_down_on();
    let fill = if !enabled { p.disabled_fill } else if down { p.button_down } else if response.hovered() { p.button_hover } else { p.button };
    let text = if enabled { p.text } else { p.disabled_text };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    ui.painter().galley(pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, text);
    let (x, y) = (rect.right() - 14.0, rect.center().y);
    let stroke = Stroke::new(1.5_f32, text);
    ui.painter().line(vec![pos2(x - 3.5, y - 2.0), pos2(x, y - 5.5), pos2(x + 3.5, y - 2.0)], stroke);
    ui.painter().line(vec![pos2(x - 3.5, y + 2.0), pos2(x, y + 5.5), pos2(x + 3.5, y + 2.0)], stroke);
    response
}

fn label(ui: &mut egui::Ui, text: &str, font: FontId, color: Color32) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(text).font(font).color(color)).wrap().selectable(true))
}

/// Segmented picker as in macOS: equal segments, blue selection, dividers.
fn segmented(ui: &mut egui::Ui, p: &Palette, labels: &[&str], selected: usize) -> Option<usize> {
    let widths: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap(l.to_string(), regular(BODY), p.text).size().x).collect();
    let segment = widths.iter().cloned().fold(0.0, f32::max) + 24.0;
    let (rect, _) = ui.allocate_exact_size(vec2(segment * labels.len() as f32, 24.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), p.segment);
    let mut clicked = None;
    for (i, text) in labels.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + i as f32 * segment, rect.top()), vec2(segment, 24.0));
        let response = ui.interact(r, ui.id().with(("segment", i)), if ui.is_enabled() { Sense::click() } else { Sense::hover() });
        if i == selected {
            ui.painter().rect_filled(r, CornerRadius::same(6), p.accent);
        } else if i > 0 && i - 1 != selected {
            ui.painter().vline(r.left(), r.y_range().shrink(5.0), Stroke::new(1.0_f32, p.divider));
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *text, regular(BODY), if i == selected { Color32::WHITE } else { p.text });
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// macOS radio button: 16 pt circle, blue with a white dot when selected.
fn radio(ui: &mut egui::Ui, p: &Palette, selected: bool, text: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(text.to_string(), regular(BODY), p.text);
    let (rect, response) = ui.allocate_exact_size(vec2(22.0 + galley.size().x, 22.0), Sense::click());
    let center = pos2(rect.left() + 8.0, rect.center().y);
    if selected {
        ui.painter().circle_filled(center, 8.0, p.accent);
        ui.painter().circle_filled(center, 3.0, Color32::WHITE);
    } else {
        ui.painter().circle(center, 7.5, p.field, Stroke::new(1.0_f32, p.field_stroke));
    }
    ui.painter().galley(pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
    response.clicked()
}

/// Rounded macOS text field for a whole number of pixels.
fn number_field(ui: &mut egui::Ui, p: &Palette, value: &mut i64, buffer: &mut String, id: &str) -> bool {
    let enabled = ui.is_enabled();
    let (rect, _) = ui.allocate_exact_size(vec2(80.0, 24.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(6), p.field, Stroke::new(1.0_f32, p.field_stroke), egui::StrokeKind::Inside);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 4.0))));
    let edit = egui::TextEdit::singleline(buffer).id(egui::Id::new(id)).frame(false).font(regular(BODY)).text_color(if enabled { p.text } else { p.secondary }).desired_width(64.0);
    let response = child.add_enabled(enabled, edit);
    if response.changed() {
        buffer.retain(|c| c.is_ascii_digit());
        if let Ok(v) = buffer.parse::<i64>() {
            *value = v;
            return true;
        }
    }
    false
}

fn spinner_row(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(16.0).color(p.secondary));
        ui.label(RichText::new(text).font(regular(BODY)).color(p.text));
    });
}

// ---------- App state ----------

#[derive(PartialEq, Clone, Copy)]
enum Function {
    Merge,
    Pdf,
    Resize,
    Notes,
    Images,
    Media,
}
const FUNCTIONS: [Function; 6] = [Function::Merge, Function::Pdf, Function::Resize, Function::Notes, Function::Images, Function::Media];
impl Function {
    fn title(self) -> &'static str {
        match self {
            Function::Merge => "Merge",
            Function::Pdf => "PDF to PowerPoint",
            Function::Resize => "Resize slides",
            Function::Notes => "Extract notes",
            Function::Images => "Images to PowerPoint",
            Function::Media => "Extract media",
        }
    }
    fn action(self) -> &'static str {
        match self {
            Function::Merge => "Merge…",
            Function::Pdf => "Convert to PowerPoint…",
            Function::Resize => "Resize…",
            Function::Notes => "Extract notes…",
            Function::Images => "Create presentation…",
            Function::Media => "Extract media…",
        }
    }
}

#[derive(Clone)]
struct Job {
    inputs: Vec<PathBuf>,
    output: PathBuf,
    fixed: Option<(i64, i64)>,
    powerpoint: bool,
}
enum Msg {
    Progress(String),
    Merged(Job, std::result::Result<(bool, usize, Vec<FileValidation>), Error>),
    Tool(std::result::Result<ToolReport, String>),
    /// Result of an update check; `manual` when the user asked for it.
    Update(bool, std::result::Result<Option<crate::updater::Release>, String>),
    UpdateReady(std::result::Result<PathBuf, String>),
}
/// macOS NSAlert equivalent: title, text and buttons (first one is the default).
#[derive(Clone)]
struct Alert {
    title: String,
    text: String,
    buttons: Vec<&'static str>,
}

struct App {
    function: Function,
    settings: Settings,
    width_text: String,
    height_text: String,
    files: Vec<PathBuf>,
    images: Vec<PathBuf>,
    advance_text: String,
    some_slides: bool,
    slides_text: String,
    selected: Option<usize>,
    source: Option<PathBuf>,
    busy: bool,
    status: String,
    merge_result: Option<PathBuf>,
    validation: Vec<FileValidation>,
    tool_report: Option<ToolReport>,
    show_checks: bool,
    show_settings: bool,
    alert: Option<Alert>,
    icon: Option<egui::TextureHandle>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    snapshot: Option<(PathBuf, u32)>,
    pending_update: Option<crate::updater::Release>,
    show_update: bool,
    auto_updates: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

const MERGE_HINT: &str = "Add the presentations in the order you want to merge them.";

impl App {
    fn new() -> App {
        let (tx, rx) = channel();
        // Deletes logs older than 30 days (installed app only).
        std::thread::spawn(|| {
            crate::reports::prepare();
        });
        let settings = Settings::load();
        let mut app = App {
            function: Function::Merge,
            width_text: settings.custom_width.to_string(),
            height_text: settings.custom_height.to_string(),
            settings,
            files: vec![],
            images: vec![],
            advance_text: "5".into(),
            some_slides: false,
            slides_text: String::new(),
            selected: None,
            source: None,
            busy: false,
            status: MERGE_HINT.into(),
            merge_result: None,
            validation: vec![],
            tool_report: None,
            show_checks: false,
            show_settings: false,
            alert: None,
            icon: None,
            tx,
            rx,
            snapshot: None,
            pending_update: None,
            show_update: false,
            auto_updates: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        };
        app.auto_updates.store(app.settings.check_updates, std::sync::atomic::Ordering::Relaxed);
        // The previous version, renamed aside by an update.
        crate::updater::clean_up();
        // First check a few seconds after start-up, then every 12 hours; nothing
        // is sent to GitHub while automatic checks are off.
        if std::env::var_os("PPTSHOWTOOLS_SNAPSHOT").is_none() {
            let (tx, enabled) = (app.tx.clone(), app.auto_updates.clone());
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(5));
                loop {
                    if enabled.load(std::sync::atomic::Ordering::Relaxed) {
                        let result = crate::updater::latest().map_err(|e| e.to_string());
                        if tx.send(Msg::Update(false, result)).is_err() {
                            break;
                        }
                    }
                    std::thread::sleep(crate::updater::CHECK_INTERVAL);
                }
            });
        }
        app.snapshot_setup();
        app
    }

    fn explanation(&self) -> String {
        let size = self.settings.summary();
        let automatic = self.settings.slide_size == SizeChoice::Automatic;
        match self.function {
            Function::Merge => format!("Combines the presentations in the order shown. Each one keeps its masters, themes, animations, transitions, media and embedded fonts, and is adapted to the slide size first. Slide size: {size}."),
            Function::Pdf if automatic => "One slide per PDF page, as an image, using the first page's proportion; text is not editable. Slide size: Automatic.".into(),
            Function::Pdf => format!("One slide per PDF page, as an image fitted to {size}; text is not editable."),
            Function::Resize if automatic => "Widens the slides to 16:9 without changing the design: the content is scaled as a whole and centred, and only the background extends into the new margins. Choose another size in Settings.".into(),
            Function::Resize => format!("Adapts the slides to {size}: the design does not change: the content is scaled as a whole and centred, and only the background extends into the new margins (photos with their own colours, videos with a blurred copy)."),
            Function::Notes => "One black 16:9 slide per original slide, with its speaker notes as editable white text. Slides without notes show “No Notes on this slide”.".into(),
            Function::Media => "Copies the pictures, sounds and videos placed on the chosen slides into a new folder, byte for byte. Pictures from layouts and masters (logos, template backgrounds) are not included.".into(),
            Function::Images => format!("One slide per picture, or several per slide. Pictures are never cropped or stretched; JPEG, PNG and GIF go in unchanged. Slide size: {}.", if automatic { "16:9 (1280 × 720 px)".to_string() } else { size }),
        }
    }

    fn set_function(&mut self, f: Function) {
        if f == self.function {
            return;
        }
        self.function = f;
        self.source = None;
        self.tool_report = None;
        self.selected = None;
        self.status = match f {
            Function::Merge => MERGE_HINT.into(),
            Function::Images => "Add pictures or folders; they go in the order shown.".into(),
            _ => "Choose the original file.".into(),
        };
    }

    fn add(&mut self, urls: Vec<PathBuf>) {
        for url in urls {
            let e = extension(&url);
            if (e == "pptx" || e == "pptm") && !self.files.contains(&url) {
                self.files.push(url);
            }
        }
    }

    /// Dropped files go where the current function needs them (anywhere on the window).
    fn receive(&mut self, urls: Vec<PathBuf>) {
        match self.function {
            Function::Merge => {
                let before = self.files.len();
                let presentations = urls.iter().any(|u| ["pptx", "pptm"].contains(&extension(u).as_str()));
                self.add(urls);
                if self.files.len() == before {
                    self.status = if presentations { "Already in the list." } else { "Only PowerPoint files (PPTX or PPTM) can be merged." }.into();
                }
            }
            Function::Images => self.add_images(urls),
            f => {
                let wanted: &[&str] = if f == Function::Pdf { &["pdf"] } else { &["pptx", "pptm"] };
                match urls.into_iter().find(|u| wanted.contains(&extension(u).as_str())) {
                    Some(url) => {
                        self.source = Some(url);
                        self.tool_report = None;
                        self.status = if f == Function::Media { "Ready to extract.".into() } else { "Ready to create a new copy.".into() };
                    }
                    None => self.status = if f == Function::Pdf { "Drop a PDF file here.".into() } else { "Drop a PowerPoint file (PPTX or PPTM) here.".into() },
                }
            }
        }
    }

    /// Folders are expanded into their pictures right away, so the list shows the real order.
    fn add_images(&mut self, urls: Vec<PathBuf>) {
        for url in crate::images::image_files(&urls) {
            if !self.images.contains(&url) {
                self.images.push(url);
            }
        }
        self.status = if self.images.is_empty() { "No pictures found there.".into() } else { format!("{} pictures, in the order shown.", self.images.len()) };
    }

    fn start_images(&mut self, ctx: &egui::Context) {
        let fixed = match self.settings.fixed_size() {
            Ok(f) => f,
            Err(e) => {
                self.status = e.to_string();
                return;
            }
        };
        let inputs = self.images.clone();
        let layout = crate::images::ImageLayout::parse(&self.settings.image_layout).unwrap_or(crate::images::ImageLayout::One);
        let transition = self.settings.image_transition.clone();
        let advance = (self.settings.image_advance > 0).then_some(self.settings.image_advance as f64);
        let background = self.settings.image_background.clone();
        let shuffle = self.settings.image_shuffle;
        let folder = inputs.first().and_then(|f| f.parent().map(Path::to_path_buf));
        let name = folder.as_ref().map(|f| file_name(f)).filter(|n| !n.is_empty()).unwrap_or_else(|| "Pictures".into());
        let mut dialog = rfd::FileDialog::new().set_file_name(format!("{name}.pptx")).add_filter("PowerPoint", &["pptx"]);
        if let Some(dir) = &folder {
            dialog = dialog.set_directory(dir);
        }
        let Some(output) = dialog.save_file() else { return };
        self.busy = true;
        self.tool_report = None;
        self.merge_result = None;
        self.status = "Creating and checking…".into();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::images::images_to_ppt(&inputs, &output, fixed, layout, &transition, advance, &background, shuffle).map_err(|e| {
                let log = crate::reports::log_failure(&output, &e.to_string());
                format!("STOPPED: {e}\nLog: {log}")
            });
            let _ = tx.send(Msg::Tool(result));
            ctx.request_repaint();
        });
    }

    fn start_merge(&mut self, ctx: &egui::Context, job: Job) {
        self.busy = true;
        self.merge_result = None;
        self.validation.clear();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let progress = |m: String| {
                let _ = tx.send(Msg::Progress(m));
                ctx.request_repaint();
            };
            let outcome = if job.powerpoint {
                if crate::powerpoint::available() {
                    crate::powerpoint::merge(&job.inputs, &job.output, job.fixed, &progress).map(|r| (r.passed(), r.power_point_slides, r.validation()))
                } else {
                    Err(Error::Fail("Microsoft PowerPoint was not found.".into()))
                }
            } else {
                crate::merge::merge(&job.inputs, &job.output, job.fixed).map(|r| (r.structural_validation_passed(), r.total_slides, r.validation))
            };
            let _ = tx.send(Msg::Merged(job, outcome));
            ctx.request_repaint();
        });
    }

    fn merge(&mut self, ctx: &egui::Context, powerpoint: bool) {
        let fixed = match self.settings.fixed_size() {
            Ok(f) => f,
            Err(e) => {
                self.status = e.to_string();
                return;
            }
        };
        let macro_first = !powerpoint && self.files.first().map(|f| extension(f) == "pptm").unwrap_or(false);
        let ext = if macro_first { "pptm" } else { "pptx" };
        let mut dialog = rfd::FileDialog::new().set_file_name(format!("Merged presentation.{ext}"));
        if let Some(dir) = self.files.first().and_then(|f| f.parent()) {
            dialog = dialog.set_directory(dir);
        }
        dialog = if powerpoint {
            dialog.add_filter("PowerPoint (PPTX)", &["pptx"])
        } else if macro_first {
            dialog.add_filter("PowerPoint with macros (PPTM)", &["pptm"]).add_filter("PowerPoint (PPTX)", &["pptx"])
        } else {
            dialog.add_filter("PowerPoint (PPTX)", &["pptx"]).add_filter("PowerPoint with macros (PPTM)", &["pptm"])
        };
        if let Some(output) = dialog.save_file() {
            self.start_merge(ctx, Job { inputs: self.files.clone(), output, fixed, powerpoint });
        }
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Progress(m) => self.status = m,
            Msg::Merged(job, Ok((passed, slides, validation))) => {
                self.busy = false;
                self.merge_result = Some(job.output.clone());
                self.validation = validation;
                // No window opens by itself: the details are behind “Checks per file”.
                self.status = if passed {
                    format!("{slides} slides{}. Structural checks passed; visual and playback review pending.", if job.powerpoint { " saved by PowerPoint" } else { "" })
                } else {
                    "Import NOT correct: differences found. Open “Checks per file” before using the output.".into()
                };
            }
            Msg::Merged(_, Err(Error::Fail(message))) => {
                self.busy = false;
                self.status = message;
            }
            Msg::Update(manual, result) => match result {
                Ok(Some(release)) => {
                    if manual || (release.version_text() != self.settings.skipped_version && !self.busy && !self.show_update) {
                        if manual {
                            self.status = format!("PPT Show Tools {} is available.", release.version_text());
                        }
                        self.pending_update = Some(release);
                        self.show_update = true;
                    }
                }
                Ok(None) if manual => self.status = format!("PPT Show Tools {} is the latest version.", crate::updater::current_version()),
                Err(e) if manual => self.status = format!("Could not check for updates: {e}"),
                _ => {}
            },
            Msg::UpdateReady(result) => {
                let page = self.pending_update.as_ref().map(|r| r.page.clone()).unwrap_or_default();
                #[cfg(not(windows))]
                // Linux: installed in the download thread; start the new version.
                let outcome = result.and_then(|program| std::process::Command::new(program).spawn().map(|_| ()).map_err(|e| e.to_string()));
                #[cfg(windows)]
                let outcome = result.and_then(|file| {
                    if crate::reports::installed() {
                        // The installer replaces this copy and opens the new version.
                        crate::updater::start_installer(&file).map_err(|e| e.to_string())
                    } else {
                        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                        let folder = exe.parent().map(Path::to_path_buf).ok_or("No app folder.")?;
                        crate::updater::install_portable(&file, &folder).map_err(|e| e.to_string())?;
                        std::process::Command::new(&exe).spawn().map(|_| ()).map_err(|e| e.to_string())
                    }
                });
                match outcome {
                    Ok(()) => std::process::exit(0),
                    Err(e) => {
                        self.busy = false;
                        self.status = format!("The update was not installed: {e} You can download it from GitHub.");
                        if !page.is_empty() {
                            open_url(&page);
                        }
                    }
                }
            }
            Msg::Tool(result) => {
                self.busy = false;
                match result {
                    Ok(report) if self.function == Function::Media => {
                        self.status = format!("{}, copied into “{}”.", report.checks.first().cloned().unwrap_or_default(), file_name(Path::new(&report.output)));
                        self.tool_report = Some(report);
                    }
                    Ok(report) if self.function == Function::Images => {
                        self.status = format!("{}. Checks passed; review the appearance in PowerPoint.", report.checks.first().cloned().unwrap_or_default());
                        self.tool_report = Some(report);
                    }
                    Ok(report) => {
                        self.status = format!("{} slides created. Checks passed; review the appearance and the warnings in the report.", report.pages.len());
                        self.tool_report = Some(report);
                    }
                    Err(message) => self.status = message,
                }
            }
        }
    }

    fn start_media(&mut self, ctx: &egui::Context, source: PathBuf) {
        let mut kinds = vec![];
        if self.settings.media_images {
            kinds.push(crate::media::MediaKind::Images);
        }
        if self.settings.media_audio {
            kinds.push(crate::media::MediaKind::Audio);
        }
        if self.settings.media_video {
            kinds.push(crate::media::MediaKind::Video);
        }
        let slides = if self.some_slides { self.slides_text.clone() } else { "all".into() };
        let mut dialog = rfd::FileDialog::new().set_title("Choose where to create the media folder");
        if let Some(dir) = source.parent() {
            dialog = dialog.set_directory(dir);
        }
        let Some(destination) = dialog.pick_folder() else { return };
        self.busy = true;
        self.tool_report = None;
        self.merge_result = None;
        self.status = "Extracting and checking…".into();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::media::extract_media(&source, &destination, &kinds, &slides).map_err(|e| {
                let log = crate::reports::log_failure(&destination.join("media"), &e.to_string());
                format!("STOPPED: {e}\nLog: {log}")
            });
            let _ = tx.send(Msg::Tool(result));
            ctx.request_repaint();
        });
    }

    fn start_tool(&mut self, ctx: &egui::Context) {
        let Some(source) = self.source.clone() else { return };
        if self.function == Function::Media {
            return self.start_media(ctx, source);
        }
        let fixed = match self.settings.fixed_size() {
            Ok(f) => f,
            Err(e) => {
                self.status = e.to_string();
                return;
            }
        };
        let task = self.function;
        let ext = if task == Function::Resize { extension(&source) } else { "pptx".into() };
        let suffix = match task {
            Function::Notes => " notes",
            Function::Resize => " resized",
            _ => "",
        };
        let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut dialog = rfd::FileDialog::new().set_file_name(format!("{stem}{suffix}.{ext}")).add_filter("PowerPoint", &[ext.as_str()]);
        if let Some(dir) = source.parent() {
            dialog = dialog.set_directory(dir);
        }
        let Some(output) = dialog.save_file() else { return };
        self.busy = true;
        self.tool_report = None;
        self.merge_result = None;
        self.status = "Converting and checking…".into();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match task {
                Function::Pdf => tools::pdf_to_ppt(&source, &output, fixed),
                Function::Resize => tools::resize(&source, &output, fixed),
                _ => tools::extract_notes(&source, &output),
            };
            let result = result.map_err(|e| {
                let log = crate::reports::log_failure(&output, &e.to_string());
                format!("STOPPED: {e}\nLog: {log}")
            });
            let _ = tx.send(Msg::Tool(result));
            ctx.request_repaint();
        });
    }

    // ----- Page -----

    fn header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new("PPT Show Tools").font(bold(26.0)).color(p.text)).selectable(false));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if mac_button(ui, p, "Settings…", ButtonKind::Normal, true).clicked() {
                    self.show_settings = true;
                }
            });
        });
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new("Function").font(regular(BODY)).color(p.text));
            // A pop-up menu, as on the Mac: the list of functions keeps growing.
            let button = popup_button(ui, p, self.function.title());
            let id = ui.make_persistent_id("function-menu");
            if button.clicked() {
                ui.memory_mut(|m| m.toggle_popup(id));
            }
            let mut picked = None;
            egui::popup_below_widget(ui, id, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_min_width(200.0);
                for f in FUNCTIONS {
                    if ui.selectable_label(f == self.function, RichText::new(f.title()).font(regular(BODY))).clicked() {
                        picked = Some(f);
                    }
                }
            });
            if let Some(f) = picked {
                self.set_function(f);
            }
        });
        let text = self.explanation();
        label(ui, &text, regular(CALLOUT), p.secondary);
    }

    fn file_list(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let available = ui.available_rect_before_wrap();
        let (rect, _) = ui.allocate_exact_size(available.size(), Sense::hover());
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(10.0, 10.0))));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
            // Rows follow each other every 24 pt, as in the macOS List.
            ui.spacing_mut().item_spacing.y = 0.0;
            let list = if self.function == Function::Images { self.images.clone() } else { self.files.clone() };
            for i in 0..list.len() {
                let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), if ui.is_enabled() { Sense::click() } else { Sense::hover() });
                let selected = self.selected == Some(i);
                if selected {
                    ui.painter().rect_filled(row, CornerRadius::same(5), p.selection);
                }
                ui.painter().text(pos2(row.left() + 6.0, row.center().y), Align2::LEFT_CENTER, format!("{}. {}", i + 1, file_name(&list[i])), regular(BODY), if selected { Color32::WHITE } else { p.text });
                if response.clicked() {
                    self.selected = Some(i);
                }
            }
        });
    }

    fn merge_bottom(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette, modal: bool) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if mac_button(ui, p, "Add…", ButtonKind::Normal, true).clicked() {
                if let Some(files) = rfd::FileDialog::new().add_filter("PowerPoint", &["pptx", "pptm"]).pick_files() {
                    self.add(files);
                }
            }
            let sel = self.selected.filter(|i| *i < self.files.len());
            if mac_button(ui, p, "Up", ButtonKind::Normal, sel.is_some()).clicked() {
                if let Some(i) = sel.filter(|i| *i > 0) {
                    self.files.swap(i, i - 1);
                    self.selected = Some(i - 1);
                }
            }
            if mac_button(ui, p, "Down", ButtonKind::Normal, sel.is_some()).clicked() {
                if let Some(i) = sel.filter(|i| i + 1 < self.files.len()) {
                    self.files.swap(i, i + 1);
                    self.selected = Some(i + 1);
                }
            }
            if mac_button(ui, p, "Remove", ButtonKind::Normal, sel.is_some()).clicked() {
                if let Some(i) = sel {
                    self.files.remove(i);
                    self.selected = None;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let can = self.files.len() >= 2;
                let enter = can && ui.is_enabled() && !modal && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if mac_button(ui, p, "Merge…", ButtonKind::Default, can).clicked() || enter {
                    self.merge(ctx, false);
                }
                // There is no PowerPoint for Linux.
                if !cfg!(target_os = "linux") {
                    let help = "Merges the presentations and has Microsoft PowerPoint open and save the result. Your keyboard and mouse are not used.";
                    if mac_button(ui, p, "Merge and save with PowerPoint…", ButtonKind::Normal, can).on_hover_text(help).clicked() {
                        self.merge(ctx, true);
                    }
                }
            });
        });
        self.status_and_results(ui, p);
    }

    fn images_bottom(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette, modal: bool) {
        let before = self.settings.clone();
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("Layout").font(regular(BODY)).color(p.text));
                let titles: Vec<&str> = crate::images::LAYOUTS.iter().map(|l| l.title()).collect();
                let current = crate::images::LAYOUTS.iter().position(|l| crate::images::ImageLayout::parse(&self.settings.image_layout) == Some(*l)).unwrap_or(0);
                if let Some(i) = segmented(ui, p, &titles, current) {
                    self.settings.image_layout = ["one", "four", "random"][i].into();
                }
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("Transition").font(regular(BODY)).color(p.text));
                // macOS pop-up button: the current choice and a chevron; the menu lists the others.
                let title = crate::images::transition_title(&self.settings.image_transition);
                let button = popup_button(ui, p, &title);
                let id = ui.make_persistent_id("transition-menu");
                if button.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(id));
                }
                egui::popup_below_widget(ui, id, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_min_width(120.0);
                    for name in crate::images::TRANSITIONS {
                        let chosen = self.settings.image_transition == name;
                        if ui.selectable_label(chosen, RichText::new(crate::images::transition_title(name)).font(regular(BODY))).clicked() {
                            self.settings.image_transition = name.into();
                        }
                    }
                });
            });
            // With several pictures per slide the background shows: the user picks it.
            if self.settings.image_layout != "one" {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(RichText::new("Background").font(regular(BODY)).color(p.text));
                    let v = u32::from_str_radix(&self.settings.image_background, 16).unwrap_or(0);
                    let mut rgb = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
                    ui.spacing_mut().interact_size = vec2(44.0, 24.0);
                    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                        self.settings.image_background = format!("{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                    }
                });
            }
        });
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("Advance").font(regular(BODY)).color(p.text));
                if radio(ui, p, self.settings.image_advance == 0, "On click") {
                    self.settings.image_advance = 0;
                }
                if radio(ui, p, self.settings.image_advance > 0, "Every") {
                    self.settings.image_advance = self.advance_text.parse::<i64>().ok().filter(|n| (1..=3600).contains(n)).unwrap_or(5);
                }
                let mut seconds = self.settings.image_advance.max(1);
                let mut text = self.advance_text.clone();
                if number_field(ui, p, &mut seconds, &mut text, "advance") && (1..=3600).contains(&seconds) {
                    self.settings.image_advance = seconds;
                }
                self.advance_text = text;
                ui.label(RichText::new("s").font(regular(BODY)).color(p.text));
                ui.add_space(16.0);
                checkbox(ui, p, &mut self.settings.image_shuffle, "Random order");
            });
        });
        if self.settings != before {
            self.settings.save();
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if mac_button(ui, p, "Add images…", ButtonKind::Normal, true).clicked() {
                if let Some(files) = rfd::FileDialog::new().add_filter("Pictures", &crate::images::IMAGE_EXTENSIONS).pick_files() {
                    self.add_images(files);
                }
            }
            if mac_button(ui, p, "Add folder…", ButtonKind::Normal, true).clicked() {
                if let Some(folders) = rfd::FileDialog::new().pick_folders() {
                    self.add_images(folders);
                }
            }
            let sel = self.selected.filter(|i| *i < self.images.len());
            if mac_button(ui, p, "Up", ButtonKind::Normal, sel.is_some()).clicked() {
                if let Some(i) = sel.filter(|i| *i > 0) {
                    self.images.swap(i, i - 1);
                    self.selected = Some(i - 1);
                }
            }
            if mac_button(ui, p, "Down", ButtonKind::Normal, sel.is_some()).clicked() {
                if let Some(i) = sel.filter(|i| i + 1 < self.images.len()) {
                    self.images.swap(i, i + 1);
                    self.selected = Some(i + 1);
                }
            }
            if mac_button(ui, p, "Remove", ButtonKind::Normal, sel.is_some()).clicked() {
                if let Some(i) = sel {
                    self.images.remove(i);
                    self.selected = None;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can = !self.images.is_empty();
                let enter = can && ui.is_enabled() && !modal && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if mac_button(ui, p, "Create presentation…", ButtonKind::Default, can).clicked() || enter {
                    self.start_images(ctx);
                }
            });
        });
        self.status_and_results(ui, p);
    }

    fn file_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette, modal: bool) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if mac_button(ui, p, "Choose file…", ButtonKind::Normal, true).clicked() {
                let dialog = if self.function == Function::Pdf { rfd::FileDialog::new().add_filter("PDF", &["pdf"]) } else { rfd::FileDialog::new().add_filter("PowerPoint", &["pptx", "pptm"]) };
                if let Some(f) = dialog.pick_file() {
                    self.source = Some(f);
                    self.tool_report = None;
                    self.status = "Ready to create a new copy.".into();
                }
            }
            ui.label(RichText::new(self.source.as_ref().map(|s| file_name(s)).unwrap_or_else(|| "No file selected".into())).font(regular(BODY)).color(p.text));
        });
        if self.function == Function::Media {
            let before = self.settings.clone();
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.label(RichText::new("Extract").font(regular(BODY)).color(p.text));
                checkbox(ui, p, &mut self.settings.media_images, "Images");
                checkbox(ui, p, &mut self.settings.media_audio, "Audio");
                checkbox(ui, p, &mut self.settings.media_video, "Video");
            });
            if self.settings != before {
                self.settings.save();
            }
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("From").font(regular(BODY)).color(p.text));
                if radio(ui, p, !self.some_slides, "All slides") {
                    self.some_slides = false;
                }
                if radio(ui, p, self.some_slides, "Slides:") {
                    self.some_slides = true;
                }
                let mut text = self.slides_text.clone();
                if text_field(ui, p, &mut text, "1-3, 5, 8", 140.0, "slides") && !text.is_empty() {
                    self.some_slides = true;
                }
                self.slides_text = text;
            });
        }
        let note = if self.function == Function::Media { "The files are copied into a new folder; the presentation is not changed." } else { "A new file is created; the original is not changed. The checks run automatically." };
        label(ui, note, regular(CALLOUT), p.secondary);
        let any_kind = self.settings.media_images || self.settings.media_audio || self.settings.media_video;
        let can = self.source.is_some() && (self.function != Function::Media || any_kind);
        let enter = can && ui.is_enabled() && !modal && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if mac_button(ui, p, self.function.action(), ButtonKind::Default, can).clicked() || enter {
            self.start_tool(ctx);
        }
        self.status_and_results(ui, p);
        if let Some(report) = self.tool_report.clone() {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for c in &report.checks {
                    label(ui, &format!("✓ {c}"), regular(BODY), p.text);
                }
                for page in report.pages.iter().filter(|x| !x.warnings.is_empty()) {
                    label(ui, &format!("Slide {}: {}", page.source_page, page.warnings.join(" ")), regular(BODY), p.orange);
                }
                for l in &report.limitations {
                    label(ui, l, regular(10.0), p.secondary);
                }
            });
        }
    }

    fn status_and_results(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.busy {
            spinner_row(ui, p, if self.function == Function::Merge { "Merging…" } else { "Converting and checking…" });
        }
        label(ui, &self.status.clone(), regular(CALLOUT), p.text);
        if self.function == Function::Merge {
            if let Some(result) = self.merge_result.clone() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if mac_button(ui, p, "Show in Explorer", ButtonKind::Normal, true).clicked() {
                        reveal(&result);
                    }
                    if mac_button(ui, p, "Open in PowerPoint", ButtonKind::Normal, true).clicked() {
                        open(&result);
                    }
                    if mac_button(ui, p, "Checks per file", ButtonKind::Normal, true).clicked() {
                        self.show_checks = true;
                    }
                    if let Some(report) = crate::reports::file(&result, ".report.txt") {
                        if mac_button(ui, p, "Open report", ButtonKind::Normal, true).clicked() {
                            open(&report);
                        }
                    }
                });
            }
        } else if let Some(report) = self.tool_report.clone() {
            let output = PathBuf::from(&report.output);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mac_button(ui, p, "Show in Explorer", ButtonKind::Normal, true).clicked() {
                    reveal(&output);
                }
                if mac_button(ui, p, "Open", ButtonKind::Normal, true).clicked() {
                    open(&output);
                }
                if let Some(report) = crate::reports::file(&output, ".report.json") {
                    if mac_button(ui, p, "Open report", ButtonKind::Normal, true).clicked() {
                        open(&report);
                    }
                }
            });
        }
    }

    // ----- Updates -----

    fn check_for_updates(&mut self, ctx: &egui::Context) {
        self.status = "Checking for updates…".into();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Update(true, crate::updater::latest().map_err(|e| e.to_string())));
            ctx.request_repaint();
        });
    }

    fn install_update(&mut self, ctx: &egui::Context) {
        let Some(release) = self.pending_update.clone() else { return };
        self.busy = true;
        self.status = "Preparing the update…".into();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            #[cfg(not(windows))]
            let progress_tx_install = tx.clone();
            let progress_ctx = ctx.clone();
            let result = crate::updater::download(&release, &move |m| {
                let _ = progress_tx.send(Msg::Progress(m));
                progress_ctx.request_repaint();
            });
            #[cfg(not(windows))]
            let result = result.and_then(|file| {
                let _ = progress_tx_install.send(Msg::Progress("Installing the update…".into()));
                crate::updater::install_linux(&file)
            });
            let _ = tx.send(Msg::UpdateReady(result.map_err(|e| e.to_string())));
            ctx.request_repaint();
        });
    }

    fn update_sheet(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(release) = self.pending_update.clone() else { return };
        let (mut install, mut later, mut skip) = (false, false, false);
        Self::sheet(ctx, p, "update", 560.0, None, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            label(ui, &format!("PPT Show Tools {} is available", release.version_text()), bold(22.0), p.text);
            label(ui, &format!("You have version {}. The update is downloaded from GitHub, its signature and checksum are checked, and the app restarts.", crate::updater::current_version()), regular(BODY), p.secondary);
            egui::Frame::NONE.fill(p.field).stroke(Stroke::new(1.0_f32, p.field_stroke)).corner_radius(CornerRadius::same(6)).inner_margin(8.0).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(260.0).auto_shrink([false, false]).show(ui, |ui| {
                    label(ui, &crate::updater::plain_notes(&release.notes), regular(CALLOUT), p.text);
                });
            });
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if mac_button(ui, p, "Skip this version", ButtonKind::Normal, true).clicked() {
                    skip = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if mac_button(ui, p, "Install", ButtonKind::Default, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        install = true;
                    }
                    if mac_button(ui, p, "Not now", ButtonKind::Normal, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        later = true;
                    }
                });
            });
        });
        if skip {
            self.settings.skipped_version = release.version_text();
            self.settings.save();
        }
        if install || later || skip {
            self.show_update = false;
        }
        if install {
            self.install_update(ctx);
        }
    }

    // ----- Sheets and alerts -----

    fn backdrop(ctx: &egui::Context, id: &str) {
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new(id)).fade_in(false).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(40));
        });
    }

    /// macOS sheets slide out from the top of the window, centred.
    fn sheet(ctx: &egui::Context, p: &Palette, id: &str, width: f32, height: Option<f32>, content: impl FnOnce(&mut egui::Ui)) {
        Self::backdrop(ctx, &format!("{id}-backdrop"));
        let screen = ctx.screen_rect();
        let width = width.min(screen.width() - 40.0);
        egui::Area::new(egui::Id::new(id)).fade_in(false).order(egui::Order::Tooltip).fixed_pos(pos2(screen.center().x - width / 2.0, screen.top() + 8.0)).show(ctx, |ui| {
            egui::Frame::NONE.fill(p.sheet).corner_radius(CornerRadius::same(12)).shadow(egui::epaint::Shadow { offset: [0, 8], blur: 30, spread: 0, color: Color32::from_black_alpha(80) }).inner_margin(24.0).show(ui, |ui| {
                ui.set_width(width - 48.0);
                if let Some(h) = height {
                    ui.set_height(h.min(screen.height() - 40.0) - 48.0);
                }
                content(ui);
            });
        });
    }

    fn checks_sheet(&mut self, ctx: &egui::Context, p: &Palette) {
        let validation = self.validation.clone();
        let mut close = false;
        let height = 520.0_f32.min(ctx.screen_rect().height() - 40.0);
        Self::sheet(ctx, p, "checks", 700.0, Some(height), |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            label(ui, "Checks per file", bold(22.0), p.text);
            label(ui, "These checks are structural. They do not certify visual fidelity or playback in PowerPoint.", regular(BODY), p.secondary);
            egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(height - 48.0 - 110.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for check in &validation {
                    label(ui, &check.file, bold(BODY), p.text);
                    if check.issues.is_empty() {
                        label(ui, "Structural checks passed · review pending", regular(BODY), p.text);
                    } else {
                        label(ui, "IMPORT NOT CORRECT", regular(BODY), p.red);
                    }
                    label(ui, &format!("{} slides · {} with animation · {} resources verified", check.checked_slides, check.slides_with_animation, check.binary_resources_checked), regular(BODY), p.text);
                    for i in &check.issues {
                        label(ui, i, regular(BODY), p.red);
                    }
                    for r in &check.needs_review {
                        label(ui, r, regular(10.0), p.text);
                    }
                    ui.add_space(6.0);
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(line, CornerRadius::ZERO, p.separator);
                    ui.add_space(6.0);
                }
            });
            let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if mac_button(ui, p, "Close", ButtonKind::Normal, true).clicked() || escape {
                close = true;
            }
        });
        if close {
            self.show_checks = false;
        }
    }

    fn settings_sheet(&mut self, ctx: &egui::Context, p: &Palette) {
        let mut settings = self.settings.clone();
        let (mut wt, mut ht) = (self.width_text.clone(), self.height_text.clone());
        let mut done = false;
        let mut check_now = false;
        Self::sheet(ctx, p, "settings", 480.0, None, |ui| {
            ui.spacing_mut().item_spacing.y = 16.0;
            label(ui, "Settings", bold(22.0), p.text);
            label(ui, "Slide size", bold(BODY), p.text);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for choice in SIZE_CHOICES {
                    if radio(ui, p, settings.slide_size == choice, choice.title()) {
                        settings.slide_size = choice;
                    }
                }
            });
            let custom = settings.slide_size == SizeChoice::Custom;
            let valid = PIXEL_RANGE.contains(&settings.custom_width) && PIXEL_RANGE.contains(&settings.custom_height);
            {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    // Typing a size selects Custom, as on the Mac.
                    if number_field(ui, p, &mut settings.custom_width, &mut wt, "width") {
                        settings.slide_size = SizeChoice::Custom;
                    }
                    ui.label(RichText::new("×").font(regular(BODY)).color(p.text));
                    if number_field(ui, p, &mut settings.custom_height, &mut ht, "height") {
                        settings.slide_size = SizeChoice::Custom;
                    }
                    ui.label(RichText::new("px").font(regular(BODY)).color(p.text));
                    if valid {
                        ui.label(RichText::new(format!("{:.2} × {:.2} in", settings.custom_width as f64 / 96.0, settings.custom_height as f64 / 96.0)).font(regular(BODY)).color(p.secondary));
                    }
                });
            }
            if custom && !valid {
                label(ui, "Each side must be between 96 and 5376 px.", regular(BODY), p.red);
            }
            label(ui, "Automatic keeps the size every presentation shares (or their common proportion, at the largest size); with mixed proportions it uses 16:9. Typing a size selects Custom. Every presentation keeps its design at the chosen size: the content is scaled as a whole, without stretching or cropping, and centred; only the background extends into the new margins (photos with their own colours, videos with a blurred copy). Pixels are measured as in PowerPoint, at 96 per inch.", regular(10.0), p.secondary);
            label(ui, "Updates", bold(BODY), p.text);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                checkbox(ui, p, &mut settings.check_updates, "Check for updates automatically");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if mac_button(ui, p, "Check now", ButtonKind::Normal, true).clicked() {
                        check_now = true;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new(format!("PPT Show Tools {} · David Redondo García ·", env!("CARGO_PKG_VERSION"))).font(regular(10.0)).color(p.secondary));
                ui.hyperlink_to(RichText::new("github.com/mentirosodiyei/PPT-Show-Tools").font(regular(10.0)).color(p.accent), "https://github.com/mentirosodiyei/PPT-Show-Tools");
            });
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape));
                if mac_button(ui, p, "Done", ButtonKind::Default, true).clicked() || enter {
                    done = true;
                }
            });
        });
        if settings != self.settings {
            settings.save();
            self.auto_updates.store(settings.check_updates, std::sync::atomic::Ordering::Relaxed);
            self.settings = settings;
        }
        self.width_text = wt;
        self.height_text = ht;
        if done {
            self.show_settings = false;
        }
        if check_now {
            self.show_settings = false;
            self.check_for_updates(ctx);
        }
    }

    fn alert_window(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(alert) = self.alert.clone() else { return };
        Self::backdrop(ctx, "alert-backdrop");
        let width = 300.0;
        let mut chosen = None;
        egui::Area::new(egui::Id::new("alert")).fade_in(false).order(egui::Order::Tooltip).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            egui::Frame::NONE.fill(p.sheet).corner_radius(CornerRadius::same(14)).shadow(egui::epaint::Shadow { offset: [0, 8], blur: 30, spread: 0, color: Color32::from_black_alpha(90) }).inner_margin(20.0).show(ui, |ui| {
                ui.set_width(width - 40.0);
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    if let Some(icon) = &self.icon {
                        ui.add(egui::Image::new(icon).fit_to_exact_size(vec2(64.0, 64.0)));
                    }
                    ui.add(egui::Label::new(RichText::new(&alert.title).font(bold(BODY)).color(p.text)).wrap());
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(&alert.text).font(regular(11.0)).color(p.text)).wrap().selectable(true));
                    });
                    for (i, b) in alert.buttons.iter().enumerate() {
                        let (rect, response) = ui.allocate_exact_size(vec2(width - 40.0, 24.0), Sense::click());
                        let down = response.is_pointer_button_down_on();
                        let (fill, text) = if i == 0 { (if down { p.accent_down } else { p.accent }, Color32::WHITE) } else { (if down { p.button_down } else if response.hovered() { p.button_hover } else { p.button }, p.text) };
                        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, *b, regular(BODY), text);
                        if response.clicked() || (i == 0 && ui.input(|x| x.key_pressed(egui::Key::Enter))) {
                            chosen = Some(i);
                        }
                    }
                });
            });
        });
        if chosen.is_some() {
            self.alert = None;
        }
    }

    // ----- Screenshot hook used to compare with the macOS app -----

    fn snapshot_setup(&mut self) {
        let Ok(path) = std::env::var("PPTSHOWTOOLS_SNAPSHOT") else { return };
        self.snapshot = Some((PathBuf::from(path), 0));
        if let Ok(f) = std::env::var("PPTSHOWTOOLS_SNAP_FN") {
            if let Some(found) = FUNCTIONS.iter().find(|x| x.title() == f) {
                self.set_function(*found);
            }
        }
        if let Ok(files) = std::env::var("PPTSHOWTOOLS_SNAP_FILES") {
            self.files = files.split('|').map(PathBuf::from).collect();
            self.images = self.files.clone();
            self.selected = std::env::var("PPTSHOWTOOLS_SNAP_SEL").ok().and_then(|s| s.parse().ok());
        }
        // Simulated drop, one '|'-separated batch after another (';').
        if let Ok(batches) = std::env::var("PPTSHOWTOOLS_SNAP_DROP") {
            for batch in batches.split(';') {
                self.receive(batch.split('|').map(PathBuf::from).collect());
            }
        }
        if let Ok(layout) = std::env::var("PPTSHOWTOOLS_SNAP_LAYOUT") {
            self.settings.image_layout = layout;
            self.settings.image_background = "1F3864".into();
        }
        if let Ok(notes) = std::env::var("PPTSHOWTOOLS_SNAP_UPDATE") {
            self.pending_update = Some(crate::updater::preview("0.10.1", &notes));
            self.show_update = true;
        }
        if std::env::var("PPTSHOWTOOLS_SNAP_SETTINGS").is_ok() {
            self.show_settings = true;
        }
        if std::env::var("PPTSHOWTOOLS_SNAP_ALERT").is_ok() {
            self.alert = Some(Alert { title: "The import is not correct".into(), text: "Old.pptx:\nslide 1: text missing or changed.".into(), buttons: vec!["OK"] });
        }
    }

    fn snapshot_step(&mut self, ctx: &egui::Context) {
        let Some((path, frame)) = self.snapshot.as_mut() else { return };
        *frame += 1;
        if *frame == 5 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let path = path.clone();
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Screenshot { image, .. } = e {
                    let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                    if let Some(img) = image::RgbaImage::from_raw(image.width() as u32, image.height() as u32, rgba) {
                        let _ = img.save(&path);
                    }
                    std::process::exit(0);
                }
            }
        });
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(msg);
        }
        if self.icon.is_none() {
            if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icon-256.png")) {
                let img = img.to_rgba8();
                let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                self.icon = Some(ctx.load_texture("app-icon", color, Default::default()));
            }
        }
        let p = palette(ctx.theme() == egui::Theme::Dark);
        let modal = self.alert.is_some() || self.show_checks || self.show_settings || self.show_update;
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() && !self.busy && !modal {
            self.receive(dropped);
        }
        let page = egui::Frame::NONE.fill(p.bg).inner_margin(egui::Margin { left: 24, right: 24, top: 24, bottom: 24 });
        let enabled = !self.busy && !modal;
        if self.function == Function::Merge || self.function == Function::Images {
            egui::TopBottomPanel::bottom("merge-bottom").frame(egui::Frame::NONE.fill(p.bg).inner_margin(egui::Margin { left: 24, right: 24, top: 0, bottom: 24 })).show_separator_line(false).show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 16.0;
                ui.add_enabled_ui(enabled, |ui| if self.function == Function::Images { self.images_bottom(ui, ctx, &p, modal) } else { self.merge_bottom(ui, ctx, &p, modal) });
            });
            egui::CentralPanel::default().frame(page).show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 16.0;
                ui.add_enabled_ui(enabled, |ui| {
                    self.header(ui, &p);
                    self.file_list(ui, &p);
                });
            });
        } else {
            egui::CentralPanel::default().frame(page).show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 16.0;
                ui.add_enabled_ui(enabled, |ui| {
                    self.header(ui, &p);
                    self.file_content(ui, ctx, &p, modal);
                });
            });
        }
        if self.show_checks {
            self.checks_sheet(ctx, &p);
        }
        if self.show_settings {
            self.settings_sheet(ctx, &p);
        }
        if self.show_update {
            self.update_sheet(ctx, &p);
        }
        self.alert_window(ctx, &p);
        // Blue outline while files are dragged over the window, as on the Mac.
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) && !self.busy && !modal {
            let screen = ctx.screen_rect().shrink(6.0);
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop-outline"))).rect_stroke(screen, CornerRadius::same(10), Stroke::new(3.0_f32, p.accent), egui::StrokeKind::Inside);
        }
        self.snapshot_step(ctx);
    }
}

/// Opens a web page in the default browser.
fn open_url(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new(crate::windows_program("explorer.exe")).arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    xdg_open(std::ffi::OsStr::new(url));
}

/// Linux: the desktop's default application, started by full path.
#[cfg(target_os = "linux")]
fn xdg_open(target: &std::ffi::OsStr) {
    if let Some(tool) = ["/usr/bin/xdg-open", "/bin/xdg-open", "/usr/local/bin/xdg-open"].iter().map(Path::new).find(|p| p.is_file()) {
        let _ = std::process::Command::new(tool).arg(target).spawn();
    }
}

fn open(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new(crate::windows_program("explorer.exe")).arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    xdg_open(path.as_os_str());
}
fn reveal(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new(crate::windows_program("explorer.exe")).raw_arg(format!("/select,\"{}\"", path.display())).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    }
    // Linux: the file manager selects the file (FileManager1, supported by
    // Nautilus, Dolphin, Nemo, Caja and Thunar); otherwise its folder opens.
    #[cfg(target_os = "linux")]
    {
        let uri = format!("file://{}", path.to_string_lossy().bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>());
        let shown = ["/usr/bin/dbus-send", "/bin/dbus-send"].iter().map(Path::new).find(|p| p.is_file()).is_some_and(|tool| {
            std::process::Command::new(tool)
                .args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems"])
                .arg(format!("array:string:{uri}"))
                .arg("string:")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        });
        if !shown {
            if let Some(folder) = path.parent() {
                xdg_open(folder.as_os_str());
            }
        }
    }
}

/// Segoe UI on Windows (closest to San Francisco), in regular, semibold and
/// bold; on Linux the usual system sans-serif (Noto Sans, Liberation Sans,
/// DejaVu Sans), wherever the distribution keeps it.
fn fonts(ctx: &egui::Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let linux = |files: &[&str]| -> Vec<String> {
        let dirs = ["/usr/share/fonts/truetype/noto", "/usr/share/fonts/noto", "/usr/share/fonts/google-noto", "/usr/share/fonts/google-noto-vf", "/usr/share/fonts/truetype/liberation", "/usr/share/fonts/liberation-sans", "/usr/share/fonts/liberation", "/usr/share/fonts/TTF", "/usr/share/fonts/truetype/dejavu", "/usr/share/fonts/dejavu", "/usr/share/fonts/dejavu-sans-fonts"];
        files.iter().flat_map(|f| dirs.iter().map(move |d| format!("{d}/{f}"))).collect()
    };
    let sets: [(&str, Vec<String>); 3] = [
        ("regular", [vec![format!("{windir}\\Fonts\\segoeui.ttf"), "/System/Library/Fonts/Supplemental/Arial.ttf".into()], linux(&["NotoSans-Regular.ttf", "LiberationSans-Regular.ttf", "DejaVuSans.ttf"])].concat()),
        ("semibold", [vec![format!("{windir}\\Fonts\\seguisb.ttf"), "/System/Library/Fonts/Supplemental/Arial Bold.ttf".into()], linux(&["NotoSans-SemiBold.ttf", "NotoSans-Bold.ttf", "LiberationSans-Bold.ttf", "DejaVuSans-Bold.ttf"])].concat()),
        ("bold", [vec![format!("{windir}\\Fonts\\segoeuib.ttf"), "/System/Library/Fonts/Supplemental/Arial Bold.ttf".into()], linux(&["NotoSans-Bold.ttf", "LiberationSans-Bold.ttf", "DejaVuSans-Bold.ttf"])].concat()),
    ];
    let mut defs = egui::FontDefinitions::default();
    for (name, candidates) in sets {
        if let Some(data) = candidates.iter().find_map(|p| std::fs::read(p).ok()) {
            defs.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
        }
    }
    let fallback: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (family, name) in [(FontFamily::Proportional, "regular"), (FontFamily::Name("semibold".into()), "semibold"), (FontFamily::Name("bold".into()), "bold")] {
        let mut list = vec![];
        if defs.font_data.contains_key(name) {
            list.push(name.to_string());
        } else if defs.font_data.contains_key("regular") {
            list.push("regular".to_string());
        }
        list.extend(fallback.iter().cloned());
        defs.families.insert(family, list);
    }
    ctx.set_fonts(defs);
    ctx.style_mut(|s| {
        s.interaction.selectable_labels = true;
        s.visuals.selection.bg_fill = Color32::from_rgb(0xB3, 0xD7, 0xFF);
    });
}

pub fn run() -> std::result::Result<(), String> {
    let size = std::env::var("PPTSHOWTOOLS_SNAP_SIZE").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))).unwrap_or([850.0, 650.0]);
    let mut viewport = egui::ViewportBuilder::default().with_title("PPT Show Tools").with_app_id("PPT Show Tools").with_inner_size(size).with_min_inner_size([700.0, 520.0]).with_drag_and_drop(true);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    // Linux: OpenGL works on every desktop, including virtual machines without a GPU.
    #[cfg(target_os = "linux")]
    let options = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Glow, ..Default::default() };
    #[cfg(not(target_os = "linux"))]
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "PPT Show Tools",
        options,
        Box::new(|cc| {
            fonts(&cc.egui_ctx);
            if let Some(scale) = std::env::var("PPTSHOWTOOLS_SNAP_SCALE").ok().and_then(|v| v.parse::<f32>().ok()) {
                cc.egui_ctx.set_pixels_per_point(scale);
            }
            match std::env::var("PPTSHOWTOOLS_SNAP_THEME").as_deref() {
                Ok("light") => cc.egui_ctx.set_theme(egui::ThemePreference::Light),
                Ok("dark") => cc.egui_ctx.set_theme(egui::ThemePreference::Dark),
                _ => cc.egui_ctx.set_theme(egui::ThemePreference::System),
            }
            Ok(Box::new(App::new()))
        }),
    )
    .map_err(|e| e.to_string())
}
