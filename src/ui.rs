use super::*;
use crate::{
    ai::{Job, Provider},
    music::*,
};
use nih_plug_egui::egui::*;
use std::f32::consts::TAU;

mod desk;
mod emerald;
mod graphite;
mod original;
mod porcelain;
mod silver;
use desk::*;

pub const WIDTH: u32 = 1120;
pub const HEIGHT: u32 = 704;

/// A choice kept for this Windows user, in every project.
pub fn preference(name: &str) -> Option<std::path::PathBuf> {
    let folder = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("Goa-Gen");
    Some(folder.join(name))
}
pub fn remember(name: &str, value: &str) -> std::io::Result<()> {
    let file = preference(name).ok_or(std::io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(file.parent().unwrap())?;
    std::fs::write(file, value)
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Skin {
    #[default]
    Original,
    Silver,
    Porcelain,
    Graphite,
    Emerald,
}

/// Colours for the window, its menus and its dialogs. Each skin adds its own on top.
pub struct Palette {
    light: bool,
    base: Color32,
    panel: Color32,
    field: Color32,
    line: Color32,
    ink: Color32,
    sub: Color32,
    /// Filled buttons, and the text on them.
    accent: Color32,
    on_accent: Color32,
    /// Coloured text on a panel.
    note: Color32,
    warn: Color32,
    select: Color32,
}

type Layer = fn(&mut Ui, &mut Desk);

impl Skin {
    const ALL: [Self; 5] = [
        Self::Original,
        Self::Silver,
        Self::Porcelain,
        Self::Graphite,
        Self::Emerald,
    ];
    const FILE: &'static str = "skin.txt";
    fn load() -> Self {
        let saved = preference(Self::FILE).and_then(|f| std::fs::read_to_string(f).ok());
        let saved = saved.unwrap_or_default();
        let known = |s: &Self| s.name() == saved.trim();
        Self::ALL.into_iter().find(known).unwrap_or_default()
    }
    fn name(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Silver => "Silver Box",
            Self::Porcelain => "Porcelain",
            Self::Graphite => "Graphite",
            Self::Emerald => "Emerald",
        }
    }
    fn about(self) -> &'static str {
        match self {
            Self::Original => "Dark, with mint accents",
            Self::Silver => "Metal, knobs and step lights",
            Self::Porcelain => "Light, a colour per track",
            Self::Graphite => "Dark, with a big piano roll",
            Self::Emerald => "Green, with a tile per track",
        }
    }
    fn palette(self) -> &'static Palette {
        match self {
            Self::Original => &original::PALETTE,
            Self::Silver => &silver::PALETTE,
            Self::Porcelain => &porcelain::PALETTE,
            Self::Graphite => &graphite::PALETTE,
            Self::Emerald => &emerald::PALETTE,
        }
    }
    /// The part that always works, then the part that rests while a request runs.
    fn layers(self) -> (Layer, Layer) {
        match self {
            Self::Original => (original::live, original::setup),
            Self::Silver => (silver::live, silver::setup),
            Self::Porcelain => (porcelain::live, porcelain::setup),
            Self::Graphite => (graphite::live, graphite::setup),
            Self::Emerald => (emerald::live, emerald::setup),
        }
    }
    fn miniature(self, m: &Mini) {
        match self {
            Self::Original => original::miniature(m),
            Self::Silver => silver::miniature(m),
            Self::Porcelain => porcelain::miniature(m),
            Self::Graphite => graphite::miniature(m),
            Self::Emerald => emerald::miniature(m),
        }
    }
    /// Text, strong text and display text, from the fonts that come with Windows. A missing file
    /// leaves egui's own font in its place.
    fn fonts(self) -> FontDefinitions {
        let files = match self {
            Self::Original => ["", "", ""],
            Self::Silver => ["bahnschrift", "bahnschrift", "consolab"],
            Self::Porcelain | Self::Graphite => ["segoeui", "seguisb", "seguisb"],
            Self::Emerald => ["segoeui", "seguisb", "pala"],
        };
        let mut fonts = FontDefinitions::default();
        let folder = std::env::var_os("WINDIR").unwrap_or_default();
        let folder = std::path::Path::new(&folder).join("Fonts");
        let families = [FontFamily::Proportional, strong(0.).family, display(0.).family];
        for (family, file) in families.into_iter().zip(files) {
            let mut list = fonts.families[&FontFamily::Proportional].clone();
            if !file.is_empty() {
                if let Ok(bytes) = std::fs::read(folder.join(file).with_extension("ttf")) {
                    // These carry their line gap below the letters, so they would sit too high.
                    let y_offset_factor = match file {
                        "pala" => 0.3,
                        "bahnschrift" | "consolab" => 0.16,
                        _ => 0.,
                    };
                    let data = FontData::from_owned(bytes).tweak(FontTweak {
                        y_offset_factor,
                        ..Default::default()
                    });
                    fonts.font_data.insert(file.into(), Arc::new(data));
                    list.insert(0, file.into());
                }
            }
            fonts.families.insert(family, list);
        }
        fonts
    }
}

fn configure(ctx: &Context, skin: Skin) {
    let c = skin.palette();
    let mut v = if c.light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    v.panel_fill = c.base;
    v.window_fill = c.panel;
    v.window_stroke = Stroke::new(1.0f32, c.line);
    v.override_text_color = Some(c.ink);
    v.extreme_bg_color = c.base;
    v.faint_bg_color = c.field;
    v.widgets.inactive.bg_fill = c.field;
    v.widgets.inactive.weak_bg_fill = c.field;
    v.widgets.hovered.weak_bg_fill = c.line;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0f32, c.accent);
    v.widgets.active.bg_stroke = Stroke::new(1.0f32, c.accent);
    v.selection.bg_fill = c.select;
    v.selection.stroke = Stroke::new(1.0f32, c.accent);
    if skin != Skin::Original {
        // Controls that rest fade towards this.
        v.widgets.noninteractive.weak_bg_fill = c.panel;
    }
    ctx.set_visuals(v);
    ctx.set_fonts(skin.fonts());
    ctx.style_mut(|s| {
        s.spacing.button_padding = vec2(6., 3.);
        s.spacing.interact_size.y = 22.;
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(13.));
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(13.));
    });
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}

// Drawing shared by the skins.

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}
fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}
fn write(ui: &Ui, at: Pos2, side: Align2, font: FontId, color: Color32, text: impl ToString) {
    ui.painter().text(at, side, text, font, color);
}
/// Text that starts at `x` and is centred on `y`.
fn label(ui: &Ui, x: f32, y: f32, size: f32, color: Color32, text: impl ToString) {
    let font = FontId::proportional(size);
    write(ui, pos2(x, y), Align2::LEFT_CENTER, font, color, text);
}
fn centred(ui: &Ui, h: &Hit, font: FontId, color: Color32) {
    write(ui, h.r.center(), Align2::CENTER_CENTER, font, color, h.text);
}
/// A line with round ends.
fn rail(ui: &Ui, x: std::ops::RangeInclusive<f32>, y: f32, width: f32, color: Color32) {
    let bar = Rect::from_x_y_ranges(x, y - width / 2. ..=y + width / 2.);
    ui.painter().rect_filled(bar, width / 2., color);
}
/// The dots that mark something to drag.
fn grip(ui: &Ui, x: f32, y: f32, color: Color32) {
    for (dx, dy) in [(0., -5.), (0., 0.), (0., 5.), (5., -5.), (5., 0.), (5., 5.)] {
        ui.painter()
            .circle_filled(pos2(x + dx, y + dy), 1.35, color);
    }
}
/// A triangle to start, a square to stop.
fn play_icon(ui: &Ui, at: Pos2, playing: bool, color: Color32) {
    if playing {
        let square = Rect::from_center_size(at, vec2(9., 9.));
        ui.painter().rect_filled(square, 1, color);
    } else {
        let corners = [vec2(-4., -6.), vec2(6., 0.), vec2(-4., 6.)];
        let corners = corners.map(|d| at + d).to_vec();
        ui.painter()
            .add(Shape::convex_polygon(corners, color, Stroke::NONE));
    }
}
fn chevron(ui: &Ui, x: f32, y: f32, color: Color32) {
    let points = [vec2(-4., -2.), vec2(0., 2.), vec2(4., -2.)];
    let points = points.map(|d| pos2(x, y) + d).to_vec();
    ui.painter()
        .add(Shape::line(points, Stroke::new(1.6f32, color)));
}
/// Points on a circle, clockwise from the top.
fn around(center: Pos2, r: f32, angle: f32) -> Pos2 {
    center + vec2(angle.sin(), -angle.cos()) * r
}
/// Knobs and rings turn from here to the same angle on the other side.
const SWEEP: f32 = -2.35;
fn arc(ui: &Ui, center: Pos2, r: f32, to: f32, width: f32, color: Color32) {
    let steps = (to * 40.).ceil().max(1.) as usize;
    let at = |i: usize| SWEEP * (1. - 2. * to * i as f32 / steps as f32);
    let points: Vec<_> = (0..=steps).map(|i| around(center, r, at(i))).collect();
    for end in [points[0], points[steps]] {
        ui.painter().circle_filled(end, width / 2., color);
    }
    ui.painter()
        .add(Shape::line(points, Stroke::new(width, color)));
}
/// The mark of the plugin.
fn lotus(p: &Painter, center: Pos2, r: f32, color: Color32) {
    for i in 0..8 {
        let a = i as f32 * TAU / 8.;
        let tip = around(center, r, a);
        // A quadratic curve out to the tip on one side and back on the other.
        let edge = |side: f32, t: f32| {
            let bend = around(center, r * 0.62, a + side * 0.42);
            let u = 1. - t;
            let v = center.to_vec2() * u * u + bend.to_vec2() * 2. * u * t + tip.to_vec2() * t * t;
            v.to_pos2()
        };
        let mut petal: Vec<_> = (0..=8).map(|k| edge(-1., k as f32 / 8.)).collect();
        petal.extend((1..8).rev().map(|k| edge(1., k as f32 / 8.)));
        let color = color.gamma_multiply(if i % 2 == 0 { 1. } else { 0.55 });
        p.add(Shape::convex_polygon(petal, color, Stroke::NONE));
    }
}

/// A small picture of a skin, drawn with the current loop. Sizes are those of the real window.
struct Mini<'a> {
    p: &'a Painter,
    at: Rect,
    song: &'a Song,
}
impl Mini<'_> {
    fn scale(&self) -> f32 {
        self.at.width() / WIDTH as f32
    }
    fn spot(&self, x: f32, y: f32) -> Pos2 {
        self.at.min + vec2(x, y) * self.scale()
    }
    fn fill(&self, area: [f32; 4], round: f32, color: Color32) {
        let [x, y, w, h] = area;
        let area = Rect::from_min_size(self.spot(x, y), vec2(w, h) * self.scale());
        self.p.rect_filled(area, round * self.scale(), color);
    }
    fn notes(&self, i: usize, area: [f32; 4], height: f32, color: impl Fn(&Note) -> Color32) {
        let [x, y, w, h] = area;
        let notes = &self.song.tracks[i];
        let low = notes.iter().map(|n| n.pitch).min().unwrap_or(0) as f32;
        let high = notes.iter().map(|n| n.pitch).max().unwrap_or(0) as f32;
        for n in notes {
            let up = (n.pitch as f32 - low) / (high - low).max(7.);
            let step = w / 128.;
            let left = x + n.start as f32 * step;
            let top = y + (1. - up) * (h - height);
            let width = (n.len as f32 * step - 1.).max(5.);
            self.fill([left, top, width, height], 0., color(n));
        }
    }
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

#[derive(Default)]
pub struct Panel {
    skin: Skin,
    /// The track in Graphite's piano roll.
    lane: usize,
    keys: [String; 3],
    /// Uses the provider's own signed-in app instead of a key.
    auto: [bool; 3],
    /// Off in tests, so they never touch the user's stored keys and choices.
    vault: bool,
    vault_error: bool,
    setup: Option<Provider>,
    key_error: bool,
    auto_error: bool,
    settings: bool,
    page: usize,
    checks: [Option<Arc<Mutex<Option<ai::Models>>>>; 3],
    check_task: Option<ai::Task>,
    update: Option<Arc<Mutex<Option<ai::Update>>>>,
    filter: String,
}

/// The providers that connect through their own app.
const AUTO_FILE: &str = "automatic.txt";

fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 1024 && key.bytes().all(|b| b.is_ascii_graphic())
}

impl Panel {
    /// Runs each time the window opens, so a skin chosen in another window shows here too.
    pub fn open(&mut self, ctx: &Context) {
        if !cfg!(test) {
            self.vault = true;
            self.skin = Skin::load();
            #[cfg(windows)]
            for p in Provider::ALL {
                if let Some(key) = windows_ui::load_key(p) {
                    self.keys[p as usize] = key;
                }
            }
            let saved = preference(AUTO_FILE).and_then(|f| std::fs::read_to_string(f).ok());
            for p in Provider::ALL.into_iter().filter(|p| p.app().is_some()) {
                self.auto[p as usize] = match &saved {
                    Some(names) => names.split_whitespace().any(|n| n == p.name()),
                    None => self.key(p).trim().is_empty(),
                };
            }
        }
        configure(ctx, self.skin);
    }

    fn connect(&mut self, p: Provider, auto: bool) {
        self.auto[p as usize] = auto;
        self.checks[p as usize] = None;
        self.key_error = false;
        let on = Provider::ALL.into_iter().filter(|p| self.auto[*p as usize]);
        let names: Vec<_> = on.map(Provider::name).collect();
        self.auto_error = self.vault && remember(AUTO_FILE, &names.join(" ")).is_err();
    }

    fn start_check(&mut self, p: Provider, key: Option<String>) {
        let slot = Arc::new(Mutex::new(None));
        self.check_task = Some(ai::Task::Check(p, key, Arc::downgrade(&slot)));
        self.checks[p as usize] = Some(slot);
        self.filter.clear();
    }

    fn key(&self, p: Provider) -> String {
        let input = &self.keys[p as usize];
        if input.trim().is_empty() {
            std::env::var(p.env()).unwrap_or_default()
        } else {
            input.clone()
        }
    }

    fn setup(&mut self, ctx: &Context, s: &mut Settings, mut p: Provider) {
        let c=self.skin.palette();
        let modal=Modal::new(Id::new("credentials"))
            .frame(Frame::window(&ctx.style()).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(466.);
                ui.visuals_mut().widgets.inactive.bg_stroke=Stroke::new(1.0f32,c.line);
                ui.heading("API settings");
                ui.add_space(6.);
                ui.horizontal(|ui|{
                    for provider in Provider::ALL {
                        let check=self.checks[provider as usize].as_ref().and_then(|slot|slot.lock().as_ref().map(Result::is_ok));
                        let state=match check{
                            Some(true)=>"  •  Works",
                            Some(false)=>"  •  Problem",
                            None if self.auto[provider as usize]=>"",
                            None if !self.key(provider).trim().is_empty()=>"  •  Key set",
                            None=>"",
                        };
                        let tab=Button::new(format!("{}{state}",provider.name())).selected(p==provider);
                        // A fixed width keeps the tabs still when a status appears.
                        if ui.add_sized([150.,26.],tab)
                            .on_hover_text("Edit this provider’s connection and model without changing the active providers.").clicked(){
                            p=provider;
                            self.setup=Some(p);
                            self.key_error=false;
                            self.filter.clear();
                        }
                    }
                });
                let i=p as usize;
                ui.add_space(8.);
                if let Some(app)=p.app(){
                    ui.horizontal(|ui|{
                        ui.label("Connect with");
                        for (auto,name,tip) in [
                            (true,app,format!("Use {app} on this computer with the account it is signed in to. No key needed.")),
                            (false,"API key","Use a key from the provider. Each request is billed to that key.".to_owned()),
                        ]{
                            if ui.add(Button::new(name).selected(self.auto[i]==auto)).on_hover_text(tip).clicked() && self.auto[i]!=auto{
                                self.connect(p,auto);
                            }
                        }
                    });
                    if self.auto_error{ui.colored_label(c.warn,"This choice could not be saved. It works until you close the plugin.");}
                    ui.add_space(6.);
                }
                if self.auto[i]{
                    let app=p.app().unwrap_or(p.name());
                    if self.checks[i].is_none(){self.start_check(p,None);}
                    let state=self.checks[i].as_ref().and_then(|slot|slot.lock().as_ref().map(Result::is_ok));
                    ui.horizontal(|ui|match state{
                        None=>{ui.spinner();ui.label(format!("Looking for {app}…"));}
                        Some(ok)=>{
                            if ok{ui.colored_label(c.note,format!("Connected through {app}"));}
                            if ui.button("Check again").on_hover_text("Look for the app and its sign-in. Sends no prompt.").clicked(){
                                self.start_check(p,None);
                            }
                        }
                    });
                }else{
                    ui.label(format!("{} API key",p.name()));
                    let prompt=if std::env::var(p.env()).is_ok_and(|v|!v.trim().is_empty()){"Using environment key"}else{"Type your API key or use Paste"};
                    let key=&mut self.keys[i];
                    let mut edited=false;
                    ui.horizontal(|ui|{
                        let input=TextEdit::singleline(key).id(Id::new(("secret",i))).password(true).char_limit(1024).vertical_align(Align::Center).hint_text(RichText::new(prompt).color(c.sub));
                        edited=ui.add_sized([332.,30.],input).on_hover_text("Click here, then type or press Ctrl+V. Kept in Windows Credential Manager, never in your projects.").changed();
                        #[cfg(windows)]
                        if ui.button("Paste").on_hover_text("Put the key from the clipboard here.").clicked(){
                            use copypasta::{ClipboardContext,ClipboardProvider};
                            let value=ClipboardContext::new().and_then(|mut c|c.get_contents());
                            match value.as_deref().map(str::trim){
                                Ok(v) if valid_key(v)=>{*key=v.into();edited=true;}
                                _=>self.key_error=true,
                            }
                        }
                        if ui.button("Clear").on_hover_text("Remove the stored key. An environment key is used if one is set.").clicked(){
                            key.clear();edited=true;
                        }
                    });
                    if edited{
                        self.checks[i]=None;self.key_error=false;self.filter.clear();
                        #[cfg(windows)]
                        if self.vault{self.vault_error=windows_ui::save_key(p,key.trim()).is_err();}
                    }
                    if self.vault_error{ui.colored_label(c.warn,"Windows could not store this key. It works until you close the plugin.");}
                    if self.key_error{ui.colored_label(c.warn,"Enter a single API key without spaces.");}
                    let key=self.key(p);
                    let key=key.trim();
                    let valid=valid_key(key);
                    let pending=self.checks[i].as_ref().is_some_and(|slot|slot.lock().is_none());
                    ui.add_space(5.);
                    ui.horizontal(|ui|{
                        let hint="Check access and fetch the model list without sending a music prompt.";
                        if ui.add_enabled(valid && !pending,Button::new("Check key & list models"))
                            .on_hover_text(hint).on_disabled_hover_text(if pending{"Waiting for the provider."}else{"Enter a key or set the environment variable first."}).clicked(){
                            self.start_check(p,Some(key.into()));
                        }
                        if pending{ui.spinner();ui.label("Checking access…");}
                        if !valid{ui.colored_label(c.sub, format!("Or set {}",p.env()));}
                    });
                }
                let reply=self.checks[i].as_ref().map(|slot|slot.lock());
                let result=reply.as_deref().and_then(Option::as_ref);
                if let Some(Err(err))=result{ui.colored_label(c.warn,err);}
                ui.add_space(8.);
                ui.label("Selected model ID");
                let id=&mut s.models[i];
                ui.horizontal(|ui|{
                    ui.add_sized([365.,29.],TextEdit::singleline(id).id_salt(("model",i)).char_limit(256).vertical_align(Align::Center))
                        .on_hover_text("Choose from the list or enter a model ID manually. Saved with this project.");
                    if ui.button("Default").on_hover_text(format!("Restore {}",p.model())).clicked(){*id=p.model().into();}
                });
                if p==Provider::Codex{
                    ui.horizontal(|ui|{
                        for (model,name) in [("gpt-6.3-astra","GPT-6.3 Astra"),("gpt-6.2-sol","GPT-6.2 Sol"),("gpt-6.1-terra","GPT-6.1 Terra")]{
                            if ui.selectable_label(*id==model,name).on_hover_text(format!("Select {model} if your key has access.")).clicked(){*id=model.into();}
                        }
                    });
                }
                if let Some(Ok(ids))=result.filter(|_|!self.auto[i]){
                    ui.add_space(6.);
                    ui.colored_label(c.note,format!("Key works   •   {} models available",ids.len()));
                    ui.add_sized([466.,26.],TextEdit::singleline(&mut self.filter).vertical_align(Align::Center).hint_text(RichText::new("Search models…").color(c.sub)).id_salt(("search",i)))
                        .on_hover_text("Filter the list by model ID.");
                    let term=self.filter.trim().to_ascii_lowercase();
                    Frame::new().fill(c.base).inner_margin(5).show(ui,|ui|{
                        ui.set_width(456.);
                        let matches:Vec<_>=ids.iter().filter(|name|term.is_empty() || name.to_ascii_lowercase().contains(&term)).collect();
                        if matches.is_empty(){ui.colored_label(c.sub, "No matching models. You can still enter an ID above.");}
                        ScrollArea::vertical().id_salt((i,&term)).max_height(108.).auto_shrink([false,false]).show_rows(ui,22.,matches.len(),|ui,range|{
                            for name in &matches[range]{
                                if ui.add_sized([ui.available_width(),22.],Button::new(name.as_str()).selected(id==*name).truncate())
                                    .on_hover_text(format!("Use {name} for {}",p.name())).clicked(){id.clone_from(*name);}
                            }
                        });
                    });
                    ui.colored_label(c.sub, "Choose a text model. Listing access does not verify generation access or quota.");
                }
                ui.add_space(6.);
                ui.colored_label(c.sub, if self.auto[i]{
                    "Generate sends your prompt and settings through this app. It counts towards the limits of the account you are signed in to."
                }else{
                    "Keys are stored for your Windows account and never saved in projects. Generate sends your prompt and settings to each active provider. Each may charge for its request."
                });
                ui.add_space(8.);
                if ui.add_sized([466.,31.],Button::new(RichText::new("Done").color(c.on_accent)).fill(c.accent))
                    .on_hover_text("Close settings and keep your selections.").clicked(){self.setup=None;}
            });
        if modal.should_close() {
            self.setup = None;
        }
    }

    fn show_settings(&mut self, ctx: &Context, w: &mut Workspace) {
        let c = self.skin.palette();
        let mut pick = self.skin;
        let modal = Modal::new(Id::new("settings"))
            .frame(Frame::window(&ctx.style()).inner_margin(24))
            .show(ctx, |ui| {
                ui.set_width(576.);
                ui.heading("Settings");
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    for (i, (name, tip)) in [
                        ("Skins", "Choose how the plugin looks."),
                        ("Tips", "Short hints for making and moving loops."),
                        ("About", "Version, updates and contact."),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let tab = Button::new(name).selected(self.page == i);
                        if ui.add_sized([96., 26.], tab).on_hover_text(tip).clicked() {
                            self.page = i;
                        }
                    }
                });
                ui.add_space(12.);
                // One height for every page, so the window keeps still.
                ui.allocate_ui_with_layout(
                    vec2(576., 428.),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_min_height(428.);
                        match self.page {
                            0 => skins(ui, c, &mut pick, &w.project.song),
                            1 => tips(ui),
                            _ => about(ui, c, &mut self.update, &mut self.check_task),
                        }
                    },
                );
                ui.add_space(8.);
                let close = Button::new(RichText::new("Close").color(c.on_accent)).fill(c.accent);
                if ui
                    .add_sized([576., 32.], close)
                    .on_hover_text("Return to the arrangement.")
                    .clicked()
                {
                    self.settings = false;
                }
            });
        if modal.should_close() {
            self.settings = false;
        }
        if pick != self.skin {
            self.skin = pick;
            configure(ctx, pick);
            if self.vault {
                if let Err(e) = remember(Skin::FILE, pick.name()) {
                    w.error = true;
                    w.status = format!("Skin applied, but it could not be saved: {e}");
                }
            }
        }
    }

    fn show(&mut self, ctx: &Context, params: &Parameters) -> Ask {
        let c = self.skin.palette();
        let (live, setup) = self.skin.layers();
        let w = &mut *params.store.0.lock();
        let busy = w.busy;
        let heard = |p: &Project| (p.mix, p.kick, p.settings.bpm);
        let before = heard(&w.project);
        let ask = CentralPanel::default()
            .frame(Frame::new().fill(c.base))
            .show(ctx, |ui| {
                let mut desk = Desk {
                    p: params,
                    w,
                    panel: self,
                    c,
                    ask: Ask::default(),
                };
                live(ui, &mut desk);
                ui.add_enabled_ui(!busy, |ui| setup(ui, &mut desk));
                desk.ask
            })
            .inner;
        if let Some(provider) = self.setup {
            self.setup(ctx, &mut w.project.settings, provider);
        }
        if self.settings {
            self.show_settings(ctx, w);
        }
        if before != heard(&w.project) {
            w.publish();
        }
        ask
    }

    pub fn draw(&mut self, ctx: &Context, setter: &ParamSetter, params: &Arc<Parameters>) {
        let ask = self.show(ctx, params);
        // The host may read the project while a parameter changes, so nothing is locked here.
        if let Some(on) = ask.sync {
            set(setter, &params.sync, on);
        }
        if let Some(on) = ask.monitor {
            set(setter, &params.monitor, on);
        }
        if let Some(gain) = ask.level {
            set(setter, &params.level, gain);
        }
        #[cfg(windows)]
        if let Some(lane) = ask.drag {
            let mut w = params.store.0.lock();
            let result = midi::drag_file(&w.project.song, w.project.settings.bpm, lane)
                .map_err(|_| "Could not write the temporary MIDI file.")
                .and_then(|file| windows_ui::queue(file, params.clone()));
            if let Err(e) = result {
                w.status = e.into();
                w.error = true;
            }
        }
        if ask.export {
            let mut w = params.store.0.lock();
            if !w.exporting {
                w.exporting = true;
                let (song, bpm) = (w.project.song.clone(), w.project.settings.bpm);
                drop(w);
                background(params, move |p| export_midi(p, song, bpm));
            }
        }
        let generate = ask.job.map(|job| ai::Task::Generate(Box::new(job)));
        for task in generate.into_iter().chain(self.check_task.take()) {
            background(params, move |p| run(p, task));
        }
        #[cfg(windows)]
        params
            .view
            .typing
            .store(ctx.wants_keyboard_input(), Relaxed);
    }
}

fn skins(ui: &mut Ui, c: &Palette, pick: &mut Skin, song: &Song) {
    ui.spacing_mut().item_spacing = vec2(16., 22.);
    let size = vec2(180., 160.);
    for row in Skin::ALL.chunks(3) {
        ui.horizontal(|ui| {
            for skin in row {
                let (r, response) = ui.allocate_exact_size(size, Sense::click());
                let at = Rect::from_min_size(r.min, vec2(r.width(), r.width() * 704. / 1120.));
                skin.miniature(&Mini {
                    p: &ui.painter().with_clip_rect(at),
                    at,
                    song,
                });
                let used = *pick == *skin;
                let hot = response.hovered() || response.has_focus();
                let ring = match (used, hot) {
                    (true, _) => Stroke::new(2.5f32, c.accent),
                    (_, true) => Stroke::new(1.5f32, c.sub),
                    _ => Stroke::new(1.0f32, c.line),
                };
                ui.painter()
                    .rect_stroke(at.expand(1.), 3, ring, StrokeKind::Outside);
                let y = at.bottom() + 15.;
                label(ui, r.left(), y, 14., c.ink, skin.name());
                if used {
                    let right = pos2(r.right(), y);
                    let font = FontId::proportional(12.);
                    write(ui, right, Align2::RIGHT_CENTER, font, c.note, "In use");
                }
                let text = Rect::from_min_max(pos2(r.left(), y + 9.), r.max);
                let font = FontId::proportional(12.);
                lines(ui, text, font, c.sub, skin.about().into(), 1);
                if response
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(format!("Use {}.", skin.name()))
                    .clicked()
                {
                    *pick = *skin;
                }
            }
        });
    }
    let note = "The skin applies to every project. Windows that are already open change when you reopen them.";
    ui.colored_label(c.sub, note);
}

const EMAIL: &str = "dakagoaprojects@gmail.com";
const WEBSITE: &str = "https://dakagoa.com/";

fn tips(ui: &mut Ui) {
    for (heading, tip) in [
        ("Start a groove", "Try G Phrygian Dominant at 145 BPM with SeqBass and 303/ACID. Enable Kick to hear the space between bass hits."),
        ("Audition a phrase", "Use Preview while the DAW is stopped. Click a note to hear it, or solo a lane with S."),
        ("Connect an AI", "Open API settings. Claude and Codex can use the app you are signed in to on this computer. For a key, click the key field and type or paste. Check key & list models shows whether it works."),
        ("Combine providers", "Switch on several providers and they compose at the same time, sharing the tracks. If one fails, you keep what the others wrote."),
        ("Blend artists", "Primary guides melody. B2B guides rhythm and acid. Artist loops start from style notes only, and the plugin then varies the melody to keep it original."),
        ("Bring MIDI into your DAW", "Drag the handle of a track for just that sound, or the Drag button at the top for the full loop. Turn Monitor off when routing to an external synth."),
        ("Make it bigger", "Pick an interface size at the top. Everything is redrawn sharply, and the size is remembered."),
        ("Set a number", "Drag it, or click it and type. Knobs turn when you drag up or down."),
    ] {
        ui.label(RichText::new(heading).font(strong(14.)));
        ui.label(tip);
        ui.add_space(4.);
    }
}

fn about(
    ui: &mut Ui,
    c: &Palette,
    update: &mut Option<Arc<Mutex<Option<ai::Update>>>>,
    task: &mut Option<ai::Task>,
) {
    ui.heading("Goa-Gen AI MIDI");
    ui.colored_label(c.note, format!("Version {}", GoaGen::VERSION));
    ui.add_space(6.);
    let link = |text: &str| RichText::new(text).color(c.note).underline();
    let found = update.as_ref().map(|slot| slot.lock().clone());
    let pending = matches!(found, Some(None));
    ui.horizontal(|ui| {
        let check = ui
            .add_enabled(!pending, Button::new("Check for updates"))
            .on_hover_text("Ask GitHub for the newest version. Nothing is installed.");
        if check.clicked() {
            let slot = Arc::new(Mutex::new(None));
            *task = Some(ai::Task::Update(Arc::downgrade(&slot)));
            *update = Some(slot);
        }
        match found {
            None => {}
            Some(None) => {
                ui.spinner();
                ui.label("Checking…");
            }
            Some(Some(Ok(None))) => {
                ui.label("You have the newest version.");
            }
            Some(Some(Ok(Some(version)))) => {
                ui.label(format!("Version {version} is available."));
                ui.hyperlink_to(link("Download"), ai::RELEASES);
            }
            Some(Some(Err(problem))) => {
                ui.colored_label(c.warn, problem);
            }
        }
    });
    ui.add_space(10.);
    ui.label("A Goa trance sequencer that writes four-bar MIDI loops with Gemini, Codex and Claude, plays them with a built-in synth, and hands each sound to your DAW.");
    ui.add_space(6.);
    ui.label("API keys are kept in Windows Credential Manager. They are never saved in projects.");
    ui.add_space(12.);
    ui.label(RichText::new("How the AI works").font(strong(14.)));
    ui.label("Goa-Gen does not train AI on recordings or artists, and has no songs or samples inside. Every loop is written live, from your text and settings. It is not perfect, but it is enough as a starting point to give you some ideas.");
    ui.add_space(16.);
    ui.label("For any suggestions feel free to contact me");
    ui.hyperlink_to(link(EMAIL), format!("mailto:{EMAIL}"))
        .on_hover_text("Write an email in your mail app or webmail.");
    ui.add_space(6.);
    ui.hyperlink_to(link(WEBSITE), WEBSITE)
        .on_hover_text("Open the website in your browser.");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(rect(0., 0., WIDTH as f32, HEIGHT as f32)),
            events,
            ..Default::default()
        }
    }
    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        }
    }

    /// The whole window in one skin, with a note in every track.
    struct Bench {
        ctx: Context,
        params: Arc<Parameters>,
        panel: Panel,
        controls: Vec<(String, Rect)>,
        shapes: Vec<epaint::ClippedShape>,
        opened: Vec<String>,
    }
    impl Bench {
        fn new(skin: Skin) -> Self {
            let ctx = Context::default();
            configure(&ctx, skin);
            let params = GoaGen::default().params;
            for (i, lane) in params.store.0.lock().project.song.tracks.iter_mut().enumerate() {
                *lane = vec![Note {
                    start: 120,
                    len: 2,
                    pitch: 48 + i as u8,
                    vel: 100,
                }];
            }
            let panel = Panel {
                skin,
                keys: ["fake-gemini", "fake-codex", "fake-claude"].map(String::from),
                ..Default::default()
            };
            params.step.store(20., Relaxed);
            let mut bench = Self {
                ctx,
                params,
                panel,
                controls: vec![],
                shapes: vec![],
                opened: vec![],
            };
            bench.settle();
            bench
        }
        fn frame(&mut self, events: Vec<Event>) -> Ask {
            let ctx = self.ctx.clone();
            let mut ask = Ask::default();
            ctx.data_mut(|d| d.remove_temp::<Vec<(String, Rect)>>(Id::NULL));
            let out = ctx.run(input(events), |ctx| ask = self.panel.show(ctx, &self.params));
            self.shapes = out.shapes;
            for command in out.platform_output.commands {
                if let OutputCommand::OpenUrl(link) = command {
                    self.opened.push(link.url);
                }
            }
            self.controls = ctx.data(|d| d.get_temp(Id::NULL)).unwrap();
            ask
        }
        fn settle(&mut self) {
            for _ in 0..3 {
                self.frame(vec![]);
            }
        }
        fn find(&self, name: &str) -> Rect {
            let found = self.controls.iter().find(|(n, _)| n == name);
            found.unwrap_or_else(|| panic!("no {name}")).1
        }
        fn click(&mut self, name: &str) -> Ask {
            self.click_at(self.find(name).center())
        }
        /// egui finds the control under the pointer one frame late, behind the last explanation.
        fn point(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![]);
        }
        fn click_at(&mut self, pos: Pos2) -> Ask {
            self.point(pos);
            self.frame(vec![button(pos, true)]);
            let ask = self.frame(vec![button(pos, false)]);
            self.frame(vec![Event::PointerGone]);
            ask
        }
        /// Presses at the centre of a control and moves away before letting go.
        fn pull(&mut self, name: &str, by: Vec2) -> Ask {
            let pos = self.find(name).center();
            self.point(pos);
            self.frame(vec![button(pos, true)]);
            let ask = self.frame(vec![Event::PointerMoved(pos + by)]);
            self.frame(vec![button(pos + by, false)]);
            self.frame(vec![Event::PointerGone]);
            ask
        }
        fn set(&mut self, change: impl FnOnce(&mut Settings)) {
            change(&mut self.params.store.0.lock().project.settings);
        }
        fn settings(&self) -> Settings {
            self.params.store.0.lock().project.settings.clone()
        }
        fn texts(&self) -> Vec<(Rect, String)> {
            let text = |s: &epaint::ClippedShape| match &s.shape {
                epaint::Shape::Text(t) if !t.galley.text().trim().is_empty() => {
                    let area = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                    Some((area, t.galley.text().to_owned()))
                }
                _ => None,
            };
            self.shapes.iter().filter_map(text).collect()
        }
    }

    #[test]
    fn every_skin_offers_every_control_without_overlaps() {
        let mut wanted: Vec<String> = "Preview,Host sync,Kick,Monitor,Output,Settings,Export MIDI,\
            Root key,Scale,Tempo,Complexity,Density,Variation,Low octave,High octave,\
            Swap,Clear,Primary artist,B2B artist,Select all,Reset mix,\
            Gemini,Codex,Claude,Model,API settings,Prompt,Generate,Status"
            .split(',')
            .map(String::from)
            .collect();
        if cfg!(windows) {
            wanted.extend(["Interface size", "Drag MIDI"].map(String::from));
        }
        for track in TRACKS {
            for control in ["Generate", "Mute", "Solo", "Level", "Drag"] {
                wanted.push(format!("{control} {track}"));
            }
        }
        for skin in Skin::ALL {
            let bench = Bench::new(skin);
            for name in &wanted {
                bench.find(name);
            }
            let window = rect(0., 0., WIDTH as f32, HEIGHT as f32);
            for (i, (name, r)) in bench.controls.iter().enumerate() {
                assert!(window.contains_rect(*r), "{skin:?}: {name} leaves the window");
                assert!(r.width() >= 15. && r.height() >= 15., "{skin:?}: {name} is tiny");
                for (other, o) in &bench.controls[i + 1..] {
                    // A number may sit on its own knob, and a row of controls on a track.
                    let nested = name == other || name.starts_with("Track ");
                    let both = r.intersect(*o);
                    let apart = both.width() <= 0. || both.height() <= 0.;
                    assert!(nested || apart, "{skin:?}: {name} covers {other}");
                }
            }
            for (area, text) in bench.texts() {
                assert!(window.contains_rect(area), "{skin:?}: {text:?} is cut off");
                assert!(!text.contains("use of"), "{skin:?}: {text}");
            }
        }
    }

    #[test]
    fn every_button_works_in_every_skin() {
        for skin in Skin::ALL {
            let mut b = Bench::new(skin);
            assert_eq!(b.click("Host sync").sync, Some(false));
            assert_eq!(b.click("Monitor").monitor, Some(false));
            assert!(b.click("Export MIDI").export);
            b.click("Preview");
            assert!(b.params.preview.load(Relaxed));
            let playing = |b: &Bench| b.texts().iter().any(|(_, t)| t == "Stop");
            assert!(playing(&b));
            b.click("Preview");
            assert!(!playing(&b));

            b.click("Kick");
            b.click("Mute Arp");
            b.click("Solo FX");
            {
                let project = &b.params.store.0.lock().project;
                assert!(!project.kick && project.mix[4].mute && project.mix[9].solo);
            }
            b.click("Reset mix");
            assert!(b.params.store.0.lock().project.mix == [Default::default(); N]);

            let was = b.settings().selected;
            for i in 0..N {
                b.click(&format!("Generate {}", TRACKS[i]));
                assert_ne!(b.settings().selected[i], was[i], "{skin:?} {i}");
            }
            b.click("Select all");
            assert_eq!(b.settings().selected, [true; N]);
            b.click("Select all");
            assert_eq!(b.settings().selected.iter().filter(|x| **x).count(), 1);
            b.click("Generate Lead");
            assert!(b.settings().selected[0], "the last part has to stay");

            b.params
                .store
                .0
                .lock()
                .project
                .settings
                .apply_artists([Some(0), Some(1)]);
            b.click("Swap");
            assert_eq!(b.settings().artists, [Some(1), Some(0)]);
            b.click("Clear");
            assert_eq!(b.settings().artists, [None; 2]);

            for name in ["Root key", "Scale", "Primary artist", "B2B artist"] {
                if skin == Skin::Silver && name == "Root key" {
                    continue; // A knob here.
                }
                b.click(name);
                assert!(b.ctx.memory(|m| m.any_popup_open()), "{skin:?} {name}");
                b.ctx.memory_mut(|m| m.close_popup());
                b.settle();
            }
            let pos = b.find("Prompt").center();
            b.click_at(pos);
            b.frame(vec![Event::Text("fast".into())]);
            assert_eq!(b.settings().prompt, "fast", "{skin:?}");
            b.click("API settings");
            assert!(b.panel.setup.take().is_some());
            b.settle();
            b.click("Settings");
            assert!(b.panel.settings);
        }
    }

    #[test]
    fn every_number_moves_in_every_skin() {
        for skin in Skin::ALL {
            let mut b = Bench::new(skin);
            b.set(|s| (s.bpm, s.complexity, s.density, s.variation) = (120, 5, 5, 5));
            for dial in [
                Dial::Tempo,
                Dial::Complexity,
                Dial::Density,
                Dial::Variation,
                Dial::Low,
                Dial::High,
            ] {
                b.set(|s| (s.low, s.high) = (3, 6));
                let before = dial.get(&b.settings());
                let away = if dial == Dial::High { -1. } else { 1. };
                for _ in 0..2 {
                    b.pull(dial.name(), vec2(30. * away, 0.));
                }
                let after = dial.get(&b.settings());
                assert!((after - before) * away as f64 > 0., "{skin:?} {}", dial.name());
            }
            let s = b.settings();
            assert!(s.low <= s.high && (80..=200).contains(&s.bpm));
            assert!(b.pull("Output", vec2(-20., 0.)).level.unwrap() < -3.);
            for _ in 0..3 {
                b.pull("Level Pad", vec2(-24., 0.));
            }
            assert!(b.params.store.0.lock().project.mix[6].db < -6, "{skin:?}");
        }
    }

    #[test]
    fn drag_controls_target_only_the_populated_lane() {
        for skin in Skin::ALL {
            let mut b = Bench::new(skin);
            let away = vec2(24., 8.);
            assert_eq!(b.pull("Drag MIDI", away).drag, Some(None));
            for (i, track) in TRACKS.into_iter().enumerate() {
                let ask = b.pull(&format!("Drag {track}"), away);
                assert_eq!(ask.drag, Some(Some(i)), "{skin:?}");
            }
            let gone = b.find("Drag Pad").center();
            b.params.store.0.lock().project.song.tracks[6].clear();
            b.settle();
            assert!(b.controls.iter().all(|(n, _)| n != "Drag Pad"));
            b.point(gone);
            b.frame(vec![button(gone, true)]);
            let ask = b.frame(vec![Event::PointerMoved(gone + away)]);
            assert_eq!(ask.drag, None, "{skin:?}");
        }
    }

    #[test]
    fn providers_dispatch_only_their_own_key_and_rest_while_busy() {
        for skin in Skin::ALL {
            let mut b = Bench::new(skin);
            for name in ["Codex", "Claude", "Gemini"] {
                b.click(name);
            }
            let job = b.click("Generate").job.unwrap();
            assert_eq!(
                job.requests,
                [
                    (Provider::Codex, Some("fake-codex".into())),
                    (Provider::Claude, Some("fake-claude".into()))
                ]
            );
            let project = serde_json::to_string(&b.params.store.0.lock().project).unwrap();
            assert!(!project.contains("fake-"));
            let busy = b.texts().into_iter().find(|(_, t)| t == "Generating…");
            assert!(b.find("Generate").contains_rect(busy.unwrap().0), "{skin:?}");
            let frozen = b.settings();
            for name in ["Claude", "Generate Pad", "Tempo", "Select all"] {
                b.pull(name, vec2(9., 0.));
                b.click(name);
            }
            assert!(b.click("Generate").job.is_none());
            assert!(b.settings() == frozen, "{skin:?}");
            b.params.store.0.lock().busy = false;
            b.settle();
            b.click("Claude");
            let job = b.click("Generate").job.unwrap();
            assert_eq!(job.requests, [(Provider::Codex, Some("fake-codex".into()))]);
            b.params.store.0.lock().busy = false;
            b.panel.auto[Provider::Codex as usize] = true;
            b.settle();
            let job = b.click("Generate").job.unwrap();
            assert_eq!(job.requests, [(Provider::Codex, None)]);
        }
    }

    #[test]
    fn settings_switch_skins_and_show_tips_and_version() {
        let mut b = Bench::new(Skin::Original);
        b.click("Settings");
        b.settle();
        let spot = |b: &Bench, wanted: &str| {
            let texts = b.texts();
            let found = texts.iter().rev().find(|(_, t)| t == wanted);
            found.unwrap_or_else(|| panic!("no {wanted}")).0.center()
        };
        for skin in Skin::ALL.into_iter().rev() {
            let pos = spot(&b, skin.name());
            b.click_at(pos);
            b.settle();
            assert!(b.panel.skin == skin && b.panel.settings);
            for (page, wanted) in [
                ("Tips", "Combine providers"),
                ("About", concat!("Version ", env!("CARGO_PKG_VERSION"))),
                ("Skins", "In use"),
            ] {
                let pos = spot(&b, page);
                b.click_at(pos);
                b.settle();
                spot(&b, wanted);
                let bottom = spot(&b, "Close").y;
                for (area, text) in b.texts() {
                    let inside = area.top() >= 0. && area.bottom() <= HEIGHT as f32;
                    assert!(inside, "{skin:?}: {text:?} is cut off");
                }
                assert!(bottom < 690.);
            }
        }
        let pos = spot(&b, "About");
        b.click_at(pos);
        b.settle();
        for link in [EMAIL, WEBSITE] {
            let pos = spot(&b, link);
            b.click_at(pos);
        }
        let mail = "mailto:dakagoaprojects@gmail.com";
        assert_eq!(b.opened, [mail, "https://dakagoa.com/"]);
        let pos = spot(&b, "Check for updates");
        b.click_at(pos);
        let Some(ai::Task::Update(slot)) = b.panel.check_task.take() else {
            panic!("no update check")
        };
        spot(&b, "Checking…");
        *slot.upgrade().unwrap().lock() = Some(Ok(Some("9.0.0".into())));
        b.settle();
        spot(&b, "Version 9.0.0 is available.");
        let pos = spot(&b, "Download");
        b.click_at(pos);
        assert_eq!(b.opened.last().unwrap(), ai::RELEASES);
        let pos = spot(&b, "Close");
        b.click_at(pos);
        assert!(!b.panel.settings);
    }

    #[test]
    fn an_app_connects_without_a_key_and_can_be_switched_off() {
        let mut b = Bench::new(Skin::Porcelain);
        b.panel.auto[Provider::Claude as usize] = true;
        b.panel.setup = Some(Provider::Claude);
        b.settle();
        let Some(ai::Task::Check(Provider::Claude, None, slot)) = b.panel.check_task.take() else {
            panic!("no automatic check")
        };
        *slot.upgrade().unwrap().lock() = Some(Ok(vec![]));
        b.settle();
        assert!(b.panel.check_task.is_none(), "checks once");
        let spot = |b: &Bench, wanted: &str| {
            let found = b.texts().into_iter().rev().find(|(_, t)| t == wanted);
            found.unwrap_or_else(|| panic!("no {wanted}")).0.center()
        };
        spot(&b, "Connected through Claude Code");
        let pos = spot(&b, "API key");
        b.click_at(pos);
        b.settle();
        assert_eq!(b.panel.auto, [false; 3]);
        spot(&b, "Claude API key");
        b.panel.setup = Some(Provider::Gemini);
        b.settle();
        assert!(b.texts().iter().all(|(_, t)| t != "Connect with"));
    }

    #[test]
    fn hovering_a_provider_shows_what_it_used_and_what_is_left() {
        let mut b = Bench::new(Skin::Graphite);
        b.panel.auto[Provider::Claude as usize] = true;
        let tip = |b: &mut Bench, name: &str| {
            b.frame(vec![Event::PointerGone]);
            b.point(b.find(name).center());
            b.settle();
            let mut all = b.texts().into_iter().map(|(_, t)| t);
            all.find(|t| t.starts_with("Toggle providers")).expect("no tip")
        };
        assert!(tip(&mut b, "Claude").ends_with("Reading how much is left…"));
        let asked = b.panel.check_task.take();
        assert!(matches!(asked, Some(ai::Task::Usage(Provider::Claude))));
        let limits = |session, week| Ok(vec![("Session".into(), session), ("Week".into(), week)]);
        b.params.store.0.lock().usage[2].limits = Some(limits(48, 60));
        let text = tip(&mut b, "Claude");
        assert!(text.contains("Session: 52% left\nWeek: 40% left\nGenerate once"), "{text}");
        assert!(b.panel.check_task.is_none(), "asks once a minute at most");
        b.params.store.0.lock().usage[2].record(&limits(48, 60), limits(51, 60));
        let text = tip(&mut b, "Claude");
        assert!(text.contains("Session: 49% left  •  last generation 3%"), "{text}");
        assert!(text.contains("Week: 40% left  •  last generation under 1%"), "{text}");
        // The session limit was reset during the generation.
        b.params.store.0.lock().usage[2].record(&limits(97, 60), limits(2, 60));
        assert!(tip(&mut b, "Claude").contains("Session: 98% left\n"));
        b.params.store.0.lock().usage[0].tokens = Some(12_045);
        let text = tip(&mut b, "Gemini");
        assert!(text.contains("Last generation: 12,045 tokens\nGemini does not"), "{text}");
        assert!(b.panel.check_task.is_none());
    }

    #[test]
    fn a_long_prompt_shrinks_and_scrolls_inside_its_box() {
        for skin in Skin::ALL {
            let mut b = Bench::new(skin);
            b.set(|s| s.prompt = "rolling bass ".repeat(90));
            b.settle();
            let field = b.find("Prompt").expand(3.);
            for s in &b.shapes {
                if let epaint::Shape::Text(t) = &s.shape {
                    if t.galley.text().starts_with("rolling") {
                        let clip = s.clip_rect;
                        assert!(field.contains_rect(clip), "{skin:?} {field:?} {clip:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_track_opens_in_the_piano_roll() {
        let mut b = Bench::new(Skin::Graphite);
        let row = b.find("Track Drone");
        b.click_at(row.left_center() + vec2(60., 0.));
        assert_eq!(b.panel.lane, 10);
        b.params.store.0.lock().project.song.tracks[10].clear();
        b.settle();
        let told = |(_, t): &(Rect, String)| t.starts_with("Drone is not in this loop.");
        assert!(b.texts().iter().any(told));
    }

    #[test]
    fn checking_and_selecting_a_model_is_provider_specific() {
        let ctx = Context::default();
        configure(&ctx, Skin::Original);
        let mut settings = Settings::default();
        let mut panel = Panel {
            setup: Some(Provider::Codex),
            ..Default::default()
        };
        panel.keys[1] = "fake-key".into();
        let mut frame = |panel: &mut Panel, events: Vec<Event>| {
            ctx.run(
                RawInput {
                    screen_rect: Some(rect(0., 0., 1120., 704.)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    panel.setup(ctx, &mut settings, Provider::Codex);
                },
            )
        };
        let mut click = |panel: &mut Panel, label: &str| {
            for _ in 0..3 {
                let _ = frame(panel, vec![]);
            }
            let out = frame(panel, vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    epaint::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!((0.0..704.).contains(&pos.y));
            for pressed in [true, false] {
                let _ = frame(
                    panel,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::default(),
                        },
                    ],
                );
            }
        };
        click(&mut panel, "Check key & list models");
        let Some(ai::Task::Check(p, _, slot)) = panel.check_task.take() else {
            panic!()
        };
        assert_eq!(p, Provider::Codex);
        *slot.upgrade().unwrap().lock() = Some(Ok(vec!["test-model".into()]));
        click(&mut panel, "test-model");
        click(&mut panel, "Clear");
        assert!(slot.upgrade().is_none());
        assert_eq!(settings.models[1], "test-model");
        assert_eq!(settings.models[0], Provider::Gemini.model());
        assert_eq!(settings.models[2], Provider::Claude.model());
    }
    #[test]
    fn key_field_accepts_typing_and_paste() {
        let ctx = Context::default();
        configure(&ctx, Skin::Original);
        let mut s = Settings::default();
        let p = Provider::Codex;
        let mut panel = Panel {
            setup: Some(p),
            ..Default::default()
        };
        let mut frame = |events| {
            let input = RawInput {
                screen_rect: Some(rect(0., 0., WIDTH as f32, HEIGHT as f32)),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| panel.setup(ctx, &mut s, p));
        };
        for _ in 0..3 {
            frame(Vec::new());
        }
        let id = Id::new(("secret", p as usize));
        let pos = ctx.read_response(id).unwrap().rect.center();
        for pressed in [true, false] {
            frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::default(),
                },
            ]);
        }
        assert!(ctx.memory(|m| m.has_focus(id)));
        frame(vec![
            Event::Text("test-".into()),
            Event::Paste("paste".into()),
        ]);
        assert_eq!(panel.keys[1], "test-paste");
        assert!(!valid_key("bad key"));
    }
}
