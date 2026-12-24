use std::collections::HashMap;
use crate::cli_pg::CliPG;
use crate::videojoc::Videojoc;
use crate::videojoc::EstatSincronitzacio;
use eframe::App;
use eframe::egui::{self, Align2, Color32, CornerRadius, Label, RichText};
use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{GenericNamespaced, ListenerOptions};
use rfd::FileDialog;
use serde::{Deserialize, Serialize};
use single_instance::SingleInstance;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

const SOCKET_NAME: &str = "clipg_socket";

/*
TODO: :
- Mostrar caratula (https://crates.io/crates/steamgriddb_api)
- Fer en segon pla el tema de revisar si esta pendent de sincronitzar
- Revisar abans de sincronitzar si queden menys de X MB per no ferho i ensenyar un avis
- Controlar repetits (per path, no per nom)
- Poder triar colors i mode fosc
- Avis de nova versi disponible
*/

pub const COLOR_PRINCIPAL: Color32 = Color32::from_rgb(0,128,128); // Teal Fosc
pub const  COLOR_SECONDARI: Color32 = Color32::from_rgb(144, 228, 193);  // Teal Clar
pub const COLOR_PRINCIPAL_PERILL: Color32 = Color32::from_rgb(217, 83, 79);  // Vermell
pub const COLOR_AVIS: Color32 = Color32::from_rgb(184, 128, 0);  // Groc fosc
pub const COLOR_FONS: Color32 = Color32::from_rgb(240, 247, 242); // Snow White (blanc gris)
pub const COLOR_FONS_CLAR: Color32 = Color32::from_rgb(255, 255, 255);  // Blanc

pub const CORNER_RADIOUS: u8 = 8;
pub const BUTTON_MIN_WIDTH: f32 = 40.0;
pub const ICON_PAPERERA: &str = "🗑";
pub const ICON_EDITAR: &str = "🛠";
pub const ICON_SINCRONITZAR: &str = "🔄";
pub const ICON_MINIMITZAR: &str = "-";
pub const ICON_INFORMACIO: &str = "ⓘ";
pub const ICON_BUSCAR: &str = "🔍";

#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
enum AppMode {
    Dashboard,
    EditarJoc,
    Configuracio,
}
#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
enum ModeVistaJocs {
    Card,
    Row
}
impl Default for AppMode {
    fn default() -> Self {
        AppMode::Dashboard
    }
}
#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
enum ConfigTancarAplicacio {
    BackgroundApp,
    CloseApp,
}
impl Default for ConfigTancarAplicacio {
    fn default() -> Self {
        ConfigTancarAplicacio::BackgroundApp
    }
}
enum SyncCommand {
    Stop,
    SetupSyncData(Option<PathBuf>),
    UpdateInterval(u64),
}
struct VideojocUi {
    videojoc: Videojoc,
    mode_vista: Option<ModeVistaJocs>
}
impl VideojocUi {
    pub fn new(videojoc: &Videojoc) -> Self {
        VideojocUi {
            videojoc: Videojoc::from(videojoc),
            mode_vista: None
        }
    }
    pub fn from(videojoc_ui: &VideojocUi) -> Self {
        VideojocUi {
            videojoc: Videojoc::from(&videojoc_ui.videojoc),
            mode_vista: videojoc_ui.mode_vista.clone()
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct PgGUI {
    #[serde(skip)]
    clipg_config_path: Option<PathBuf>,
    #[serde(skip)]
    mode_actual: AppMode,
    #[serde(skip)]
    mode_anterior: AppMode,
    #[serde(skip)]
    estat_servidor: String,
    #[serde(skip)]
    activitat: String,
    #[serde(skip)]
    joc_afegit: String,
    #[serde(skip)]
    joc_afegit_nom: String,
    #[serde(skip)]
    servidor_espai_lliure: String,
    #[serde(skip)]
    pcgamingwiki_buscador: String,
    #[serde(skip)]
    pcgamingwiki_buscador_resultats: HashMap<String, String>,
    #[serde(skip)]
    videojocs_remots: Vec<(String,String,bool)>,
    #[serde(skip)]
    videojocs_locals: Vec<VideojocUi>,
    #[serde(skip)]
    quit_app: bool,
    #[serde(skip)]
    single_instance_thread_started: bool,
    #[serde(skip)]
    sync_tx: Option<Sender<SyncCommand>>,
    #[serde(skip)]
    sync_thread_started: bool,
    #[serde(skip)]
    sync_result_rx: Option<Receiver<String>>,
    // Coses que si que es guarden al tancar la app
    config_url: String,
    config_usuari: String,
    config_contrasenya: String,
    config_tancar_aplicacio: ConfigTancarAplicacio,
    config_sincronitzar_al_tancar: bool,
    config_sincronitzar_cada_x_minuts: u64,
    config_mode_vista_jocs: ModeVistaJocs,
}
impl Default for PgGUI {
    fn default() -> Self {
        Self {
            clipg_config_path: None,
            mode_actual: AppMode::Dashboard,
            mode_anterior: AppMode::Dashboard,
            estat_servidor: String::new(),
            activitat: String::new(),
            joc_afegit: String::new(),
            joc_afegit_nom: String::new(),
            pcgamingwiki_buscador: String::new(),
            pcgamingwiki_buscador_resultats: HashMap::new(),
            videojocs_remots: Vec::new(),
            videojocs_locals: Vec::new(),
            servidor_espai_lliure: String::new(),
            config_url: String::new(),
            config_usuari: String::new(),
            config_contrasenya: String::new(),
            config_tancar_aplicacio: ConfigTancarAplicacio::BackgroundApp,
            config_sincronitzar_al_tancar: false,
            config_sincronitzar_cada_x_minuts: 0,
            config_mode_vista_jocs: ModeVistaJocs::Card,
            quit_app: false,
            single_instance_thread_started: false,
            sync_thread_started: false,
            sync_tx: None,
            sync_result_rx: None,
        }
    }
}
// Metodes per inicialitxar i configurar comportaments la UI
impl PgGUI {
    pub fn start_pg_gui(clipg_config_path: Option<PathBuf>) -> Result<(), eframe::Error> {
        let instance = SingleInstance::new("clipg").unwrap();
        if !instance.is_single() {
            PgGUI::notify_activate_to_existing_instance();
            return Ok(());
        }
        println!("Instancia principal: iniciant UI.");
        let options = PgGUI::get_default_egui_options(&clipg_config_path);
        eframe::run_native(
            "CliPG: Sincronitzacio de partides guardades",
            options,
            Box::new(|cc| {
                let app: PgGUI = if let Some(storage) = cc.storage {
                    eframe::get_value(storage, eframe::APP_KEY).unwrap_or_default()
                } else {
                    PgGUI::default()
                };

                Ok(Box::new(app))
            }),
        )
    }
    fn get_default_egui_options(clipg_config_path: &Option<PathBuf>) -> eframe::NativeOptions {
        let mut res = eframe::NativeOptions::default();
        res.persist_window = true;
        res.persistence_path = clipg_config_path.clone();
        res
    }
    fn setup_signals(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.setup_signal_close(ctx, _frame);
        self.setup_single_instance_activate(ctx, _frame);
        self.setup_sync_thread();
        if let Some(rx) = &self.sync_result_rx {
            while let Ok(res) = rx.try_recv() {
                self.activitat = res;
            }
        }
    }
    fn notify_activate_to_existing_instance() {
        println!("Instancia secundaria: intentant activar instancia principal.");
        let name = SOCKET_NAME.to_ns_name::<GenericNamespaced>().unwrap();
        if let Ok(mut conn) = LocalSocketStream::connect(name) {
            let _ = conn.write_all(b"activate");
        }
    }
    fn start_single_instance_thread(&mut self, ctx: &egui::Context) {
        self.single_instance_thread_started = true;
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let name = SOCKET_NAME.to_ns_name::<GenericNamespaced>().unwrap();
            let listener = ListenerOptions::new().name(name).create_sync().expect("No es pot crear el socket IPC.");
            println!("Instancia principal: IPC listener iniciat.");
            for conn in listener.incoming() {
                match conn {
                    Ok(mut conn) => {
                        let mut buf = [0; 16];
                        let _ = conn.read(&mut buf);
                        println!("Instancia principal: activant finestra.");
                        PgGUI::activate_window(&ctx2);
                    }
                    Err(e) => {
                        eprintln!("Error IPC: {e}.");
                    }
                }
            }
        });
    }
    fn start_sync_thread(&mut self) {
        println!("Iniciant thread de sincronitzacio en segon pla...");
        self.sync_thread_started = true;
        let (tx_cmd, rx_cmd): (Sender<SyncCommand>, Receiver<SyncCommand>) = mpsc::channel();
        let (tx_res, rx_res) = mpsc::channel::<String>();
        self.sync_tx = Some(tx_cmd);
        self.sync_result_rx = Some(rx_res);
        std::thread::spawn(move || {
            println!("Iniciant thread de sincronitzacio en segon pla... Fet!");
            let mut interval: u64 = 0;
            let sleep_interval = 60;
            let mut clipg_config_path: Option<PathBuf> = None;
            let mut last_sync = std::time::Instant::now();
            loop {
                while let Ok(cmd) = rx_cmd.try_recv() {
                    match cmd {
                        SyncCommand::Stop => {
                            println!("Thread de sincronitzacio en segon pla aturat.");
                            return;
                        }
                        SyncCommand::SetupSyncData(config_path) => {
                            clipg_config_path = config_path;
                            if let Some(path) = &clipg_config_path {
                                println!("Path de sincronitzacio configurat a {}.", path.display());
                            } else {
                                println!("Path de sincronitzacio eliminat.");
                            }
                        }
                        SyncCommand::UpdateInterval(v) => {
                            interval = v;
                            println!("Interval de sincronitzacio periodica configurat a {} segons.", interval);
                        }
                    }
                }
                if interval == 0 {
                    println!("TS: interval a 0, dormim una mica");
                    std::thread::sleep(std::time::Duration::from_secs(sleep_interval));
                    continue;
                }
                // Esperar fins que toqui sincronitzar
                println!("TS: {}/{}", last_sync.elapsed().as_secs(), interval);
                if last_sync.elapsed().as_secs() >= interval {
                    let res = Self::static_sincronitzar_tots(clipg_config_path.clone());
                    println!("Sincronitzacio periodica completada:");
                    println!("{res}");
                    let _ = tx_res.send(res);
                    last_sync = std::time::Instant::now();
                }
                std::thread::sleep(std::time::Duration::from_secs(sleep_interval));
            }
        });
    }
    fn setup_single_instance_activate(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.single_instance_thread_started {
            println!("Instancia principal: iniciant thread d'instancia única.");
            self.start_single_instance_thread(ctx);
        }
    }
    fn setup_sync_thread(&mut self) {
        if !self.sync_thread_started && self.config_sincronitzar_cada_x_minuts > 0 {
            self.start_sync_thread();
            self.config_sync_thread();
        }
    }
    fn config_sync_thread(&mut self) {
        if let Some(tx) = &self.sync_tx {
            if self.config_sincronitzar_cada_x_minuts == 0 {
                tx.send(SyncCommand::Stop).ok();
                self.sync_thread_started = false;
            } else {
                tx.send(SyncCommand::SetupSyncData(self.clipg_config_path.clone())).ok();
                tx.send(SyncCommand::UpdateInterval(self.config_sincronitzar_cada_x_minuts * 60)).ok();
            }
        } else {
            self.setup_sync_thread();
        }
    }
    fn activate_window(ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    fn setup_style(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let theme = ctx.system_theme().unwrap_or(egui::Theme::Light);
        ctx.set_theme(theme);

        ctx.all_styles_mut(|style| {
            let visuals = &mut style.visuals;

            visuals.panel_fill = COLOR_FONS;
            visuals.window_fill = COLOR_FONS;
            visuals.faint_bg_color = COLOR_FONS;
            visuals.extreme_bg_color = COLOR_FONS;

            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(12.0, 6.0);
            style.spacing.interact_size = egui::vec2(36.0, 30.0);
            style.spacing.indent = 18.0;

            style.visuals.widgets.inactive.corner_radius = CornerRadius::same(CORNER_RADIOUS);
            style.visuals.widgets.hovered.corner_radius = CornerRadius::same(CORNER_RADIOUS);
            style.visuals.widgets.active.corner_radius = CornerRadius::same(CORNER_RADIOUS);
            style.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(CORNER_RADIOUS);
        });
    }
    fn setup_signal_close(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.config_tancar_aplicacio == ConfigTancarAplicacio::CloseApp {
                self.quit_app = true;
            }
            if !self.quit_app {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            } else {
                self.quit_app = false;
                if self.config_sincronitzar_al_tancar {
                    self.sincronitzar_tots();
                }
            }
        }
    }
}
// Metodes amb logica de aplicacio
impl PgGUI {
    fn get_estat_servidor(&mut self) -> String {
        if self.estat_servidor.is_empty() {
            let clipg = CliPG::default(self.clipg_config_path.clone());
            let conectat = if clipg.api.probar_connexio() { "✔ Conectat" } else { "❌ Desconectat" };
            self.estat_servidor = format!("{} ({})", conectat, clipg.config.server.url,);
            self.config_url = clipg.config.server.url;
            self.config_usuari = clipg.config.server.usuari;
            self.config_contrasenya = clipg.config.server.contrasenya;
        }
        self.estat_servidor.clone()
    }
    fn get_activitat(&mut self) -> String {
        self.activitat.clone()
    }
    fn sincronitzar_tots(&mut self) {
        self.activitat = Self::static_sincronitzar_tots(self.clipg_config_path.clone());
        for v in self.videojocs_locals.iter_mut() {
            v.videojoc.sincronitzacio_pendent = EstatSincronitzacio::Sincronitzat;
        }
    }
    fn static_sincronitzar_tots(clipg_config_path: Option<PathBuf>) -> String {
        println!("Sincronitzant jocs...");
        let mut clipg = CliPG::default(clipg_config_path);
        let res = clipg.sync_all(false);
        println!("Sincronitzant jocs... Fet!");
        res.trim().to_string()
    }
    fn sincronitzar_joc(&mut self, joc: &mut Videojoc) {
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        let res = clipg.sync_joc(joc, false);
        self.activitat = res.trim().to_string();
    }
    fn eliminar_joc(&mut self, joc: &mut Videojoc) {
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        let nom_joc = joc.nom.to_str().unwrap().to_string();
        clipg.eliminar_joc(nom_joc.clone());
        self.activitat = format!("'{nom_joc}' eliminat correctament");
    }
    fn eliminar_joc_remot(&mut self, joc: &String) {
        if let Some(index) = self.videojocs_locals.iter().position(|v| v.videojoc.nom.to_str().unwrap() == joc.as_str()) {
            let mut videojoc = self.videojocs_locals.remove(index);
            self.eliminar_joc(&mut videojoc.videojoc);
        }
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        clipg.eliminar_joc_remot(joc.clone());
        self.activitat = format!("'{joc}' eliminat correctament del nuvol");
    }
    fn afegir_joc(&mut self, path_joc: String, nom_joc: String) {
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        clipg.afegir_joc(path_joc, Some(nom_joc.clone()));
        self.activitat = format!("'{nom_joc}' afegit correctament");
    }
    fn buscar_videojocs_pcgamingwiki(&mut self, nom_joc: String) -> HashMap<String, String> {
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        clipg.buscar_videojocs_pcgamingwiki(nom_joc)
    }
    fn get_videojoc_pcgamingwiki(&self, id_joc: String) -> Option<String> {
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        clipg.get_videojoc_pcgamingwiki(id_joc)
    }
    fn guardar_configuracio(&mut self, url: String, usuari: String, contrasenya: String, storage: &mut dyn eframe::Storage) {
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        clipg.config.server.url = url;
        clipg.config.server.usuari = usuari;
        clipg.config.server.contrasenya = contrasenya;
        CliPG::save_config(&clipg.config, self.clipg_config_path.clone());
        self.save(storage);
    }
    fn restaurar_configuracio(&mut self, storage: &mut dyn eframe::Storage) {
        if let Some(loaded) = eframe::get_value::<PgGUI>(storage, eframe::APP_KEY) {
            self.config_tancar_aplicacio = loaded.config_tancar_aplicacio;
            self.config_sincronitzar_al_tancar = loaded.config_sincronitzar_al_tancar;
            self.config_sincronitzar_cada_x_minuts = loaded.config_sincronitzar_cada_x_minuts;
            self.config_mode_vista_jocs = loaded.config_mode_vista_jocs;
        }
    }
    fn get_videojocs_remots(&mut self, ometre_viedojocs_locals: bool) -> Vec<(String,String,bool)> {
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        clipg.get_videojocs_remots(ometre_viedojocs_locals)
    }
    fn get_espai_lliure(&mut self) -> String {
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        let aux = clipg.get_espai_lliure();
        format!("espai lliure {aux} MB")
    }
}
// Metodes amb components i contruccio de la UI
impl PgGUI {
    fn ui_card<F: FnOnce(&mut egui::Ui)>(
        ui: &mut egui::Ui,
        title: Option<&str>,
        subtitle: Option<&str>,
        add: F,
    ) {
        let dark = ui.visuals().dark_mode;

        let background = if dark {
            egui::Color32::from_rgb(35, 38, 45)
        } else {
            COLOR_FONS_CLAR
        };

        let border = if dark {
            egui::Color32::from_rgb(58, 63, 72)
        } else {
            COLOR_PRINCIPAL
        };

        egui::Frame::group(ui.style())
            .fill(background)
            .stroke(egui::Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(CORNER_RADIOUS))
            .inner_margin(8.0)
            .show(ui, |ui| {
                if let Some(title) = title {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(
                            RichText::new(title)
                                .strong()
                                .size(17.0),
                        );
                        if let Some(subtitle) = subtitle {
                            Self::ui_label_secundari_truncate(ui, subtitle);
                        }
                    });
                    ui.add_space(2.0);
                    ui.separator();
                    ui.add_space(2.0);
                }
                add(ui);
            });
    }
    fn ui_primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
        ui.add(
            egui::Button::new(
                RichText::new(text)
                    .color(COLOR_FONS_CLAR)
                    .strong()
            )
                .fill(COLOR_PRINCIPAL)
                .corner_radius(CORNER_RADIOUS)
                .stroke(egui::Stroke::new(1.0, COLOR_PRINCIPAL)).min_size(egui::vec2(BUTTON_MIN_WIDTH, 0.0))
        )
    }
    fn ui_danger_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
        ui.add(
            egui::Button::new(
                RichText::new(text)
                    .color(COLOR_FONS_CLAR)
                    .strong()
            )
                .fill(COLOR_PRINCIPAL_PERILL)
                .corner_radius(CORNER_RADIOUS)
                .stroke(egui::Stroke::new(1.0, COLOR_PRINCIPAL_PERILL)).min_size(egui::vec2(BUTTON_MIN_WIDTH, 0.0))
        )
    }
    fn ui_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
        let dark = ui.visuals().dark_mode;

        let background = if dark {
            egui::Color32::from_rgb(55, 60, 70)
        } else {
            COLOR_FONS_CLAR
        };

        ui.add(
            egui::Button::new(
                RichText::new(text).strong().color(COLOR_PRINCIPAL)
            )
                .fill(background)
                .corner_radius(CORNER_RADIOUS)
                .stroke(egui::Stroke::new(1.0, COLOR_PRINCIPAL)).min_size(egui::vec2(BUTTON_MIN_WIDTH, 0.0))
        )
    }
    fn ui_danger_secondary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
        let dark = ui.visuals().dark_mode;
        let background = if dark {
            egui::Color32::from_rgb(55, 60, 70)
        } else {
            COLOR_FONS_CLAR
        };

        ui.add(
            egui::Button::new(RichText::new(text).color(COLOR_PRINCIPAL_PERILL).strong())
                .fill(background)
                .corner_radius(CORNER_RADIOUS)
                .stroke(egui::Stroke::new(1.0, COLOR_PRINCIPAL_PERILL)).min_size(egui::vec2(BUTTON_MIN_WIDTH, 0.0))
        )
    }
    fn ui_secondary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
        let dark = ui.visuals().dark_mode;
        let background = if dark {
            egui::Color32::from_rgb(55, 60, 70)
        } else {
            COLOR_FONS_CLAR
        };

        ui.add(
            egui::Button::new(RichText::new(text).color(COLOR_PRINCIPAL).strong())
                .fill(background)
                .corner_radius(CORNER_RADIOUS)
                .stroke(egui::Stroke::new(1.0, COLOR_PRINCIPAL)).min_size(egui::vec2(BUTTON_MIN_WIDTH, 0.0))
        )
    }
    fn ui_neutral_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
        let dark = ui.visuals().dark_mode;
        let background = if dark {
            egui::Color32::from_rgb(55, 60, 70)
        } else {
            egui::Color32::TRANSPARENT
        };

        ui.add(
            egui::Button::new(RichText::new(text).color(COLOR_PRINCIPAL).strong())
                .fill(background)
                .corner_radius(CORNER_RADIOUS)
                .stroke(egui::Stroke::new(1.0, COLOR_PRINCIPAL)).min_size(egui::vec2(BUTTON_MIN_WIDTH, 0.0))
        )
    }
    fn ui_list_row<F: FnOnce(&mut egui::Ui)>(ui: &mut egui::Ui, background: Option<egui::Color32>, add: F) {
        let dark = ui.visuals().dark_mode;
        let background = background.unwrap_or_else(|| {
            if dark {
                egui::Color32::from_rgb(43, 47, 55)
            } else {
                COLOR_FONS
            }
        });

        egui::Frame::new()
            .fill(background)
            .corner_radius(CornerRadius::same(CORNER_RADIOUS))
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |frame_ui| {
                frame_ui.set_width(frame_ui.available_width());
                frame_ui.horizontal(|row_ui| {
                    row_ui.set_width(row_ui.available_width());
                    add(row_ui);
                });
            });
    }
    fn inner_ui_text_secundari(text: &str) -> egui::RichText {
        egui::RichText::new(text).weak().italics()
    }
    fn ui_label_secundari(ui: &mut egui::Ui, text: &str) -> egui::Response {
        ui.add(Label::new(Self::inner_ui_text_secundari(text)).wrap())
    }
    fn ui_label_secundari_truncate(ui: &mut egui::Ui, text: &str) -> egui::Response {
        ui.add(Label::new(Self::inner_ui_text_secundari(text)).truncate())
    }
    fn inner_ui_textedit_singleline<'a>(text: &'a mut String, hint_text: Option<String>, code_edit: bool) -> egui::TextEdit<'a> {
        let mut res = egui::TextEdit::singleline(text).clip_text(false).align(Align2::LEFT_CENTER);
        if code_edit {
            res = res.code_editor();
        }
        if hint_text.is_some() {
            res = res.hint_text(hint_text.unwrap());
        }
        res
    }
    fn inner_ui_textedit_singleline_extend(ui: &mut egui::Ui, text: &mut String, hint_text: Option<String>, code_edit: bool) -> egui::Response {
        let amplada = ui.available_width() - ui.spacing().interact_size.x - ui.spacing().item_spacing.x;
        ui.add_sized(egui::vec2(amplada, ui.available_height()), Self::inner_ui_textedit_singleline(text, hint_text, code_edit))
    }
    fn ui_textedit_singleline_extend(ui: &mut egui::Ui, text: &mut String, hint_text: Option<String>) -> egui::Response {
        Self::inner_ui_textedit_singleline_extend(ui, text, hint_text, false)
    }
    fn ui_textedit_singleline_code_editor_extend(ui: &mut egui::Ui, text: &mut String) -> egui::Response {
        Self::inner_ui_textedit_singleline_extend(ui, text, None, true)
    }
    fn ui_videojoc_row(ui: &mut egui::Ui, pg_ui: &mut PgGUI, joc_index: usize) {
        Self::ui_list_row(ui, None,|row_ui| {
            let mut joc = VideojocUi::from(pg_ui.videojocs_locals.get_mut(joc_index).unwrap());
            row_ui.strong(joc.videojoc.nom.clone().to_str().unwrap());
            row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |right_ui| {
                let eliminar_response = Self::ui_danger_secondary_button(right_ui, ICON_PAPERERA);
                egui::Popup::from_toggle_button_response(&eliminar_response).show(|ui| {
                    ui.label(format!("Eliminar '{0}'?", joc.videojoc.nom.clone().to_str().unwrap()));
                    Self::ui_label_secundari(ui, "Aquesta acció no elimina cap fitxer, només el treu del llistat de videojocs a sincronitzar. Els fitxers continuaran disponibles al servidor i a l'ordinador.");
                    ui.add_space(8.0);
                    if Self::ui_danger_button(ui, "Eliminar").clicked() {
                        pg_ui.eliminar_joc(&mut joc.videojoc);
                        pg_ui.setup_dashboard_prehook();
                    }
                });
                if Self::ui_secondary_button(right_ui, ICON_EDITAR).clicked() {
                    pg_ui.joc_afegit = joc.videojoc.local_folder.clone().display().to_string();
                    pg_ui.joc_afegit_nom = joc.videojoc.nom.clone().into_string().unwrap();
                    pg_ui.mode_actual = AppMode::EditarJoc;
                }
                if Self::ui_button(right_ui, ICON_SINCRONITZAR).clicked() {
                    pg_ui.sincronitzar_joc(&mut joc.videojoc);
                    pg_ui.setup_dashboard_prehook();
                }
                if Self::ui_neutral_button(right_ui, ICON_INFORMACIO).clicked() {
                    pg_ui.videojocs_locals.get_mut(joc_index).unwrap().mode_vista = Some(ModeVistaJocs::Card);
                }
            });
        });
    }
    fn ui_videojoc_card(ui: &mut egui::Ui, pg_ui: &mut PgGUI, joc_index: usize) {
        egui::Frame::group(ui.style())
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(CornerRadius::same(CORNER_RADIOUS))
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    // Info joc
                    let mut joc = VideojocUi::from(pg_ui.videojocs_locals.get_mut(joc_index).unwrap());
                    let caratula: Option<&egui::TextureHandle> = None;
                    let mida = joc.videojoc.mida.clone();
                    let pendent_sync = joc.videojoc.sincronitzacio_pendent;
                    if let Some(texture) = caratula {
                        ui.add(egui::Image::new((texture.id(), egui::vec2(72.0, 96.0))).fit_to_exact_size(egui::vec2(72.0, 96.0)));
                    } else {
                        egui::Frame::new()
                            .fill(ui.visuals().widgets.noninteractive.bg_fill)
                            .corner_radius(CornerRadius::same(4))
                            .show(ui, |ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(72.0, 96.0),
                                    egui::Layout::centered_and_justified(egui::Direction::TopDown),
                                    |ui| {ui.weak("Sense\ncaràtula")},
                                );
                            });
                    }
                    ui.add_space(4.0);
                    ui.vertical(
                        |ui| {
                            ui.strong(RichText::new(joc.videojoc.nom.to_str().unwrap()).size(16.0));
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                match pendent_sync {
                                    EstatSincronitzacio::NoSincronitzat => ui.colored_label(COLOR_AVIS, "Pendent de sincronitzar"),
                                    EstatSincronitzacio::Sincronitzat => ui.colored_label(COLOR_PRINCIPAL, "Sincronitzat"),
                                    EstatSincronitzacio::Desconegut => ui.colored_label(COLOR_PRINCIPAL_PERILL, "No connectat")
                                };
                                Self::ui_label_secundari(ui, format!("{mida}").as_str());
                            });
                            ui.add_space(4.0);
                            Self::ui_label_secundari(ui, joc.videojoc.local_folder.clone().display().to_string().as_str());
                        },
                    );
                    // Accions
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                            let v = &mut Videojoc::from(&joc.videojoc);
                            ui.horizontal(|ui| {
                                if Self::ui_button(ui, ICON_SINCRONITZAR).clicked() {
                                    pg_ui.sincronitzar_joc(v);
                                    pg_ui.setup_dashboard_prehook();
                                }
                                if Self::ui_neutral_button(ui, ICON_MINIMITZAR).clicked() {
                                    pg_ui.videojocs_locals.get_mut(joc_index).unwrap().mode_vista = Some(ModeVistaJocs::Row);
                                }
                            });
                            if Self::ui_secondary_button(ui, ICON_EDITAR).clicked() {
                                pg_ui.joc_afegit = joc.videojoc.local_folder.clone().display().to_string();
                                pg_ui.joc_afegit_nom = joc.videojoc.nom.clone().into_string().unwrap();
                                pg_ui.mode_actual = AppMode::EditarJoc;
                            }
                            let eliminar_response = Self::ui_danger_secondary_button(ui, ICON_PAPERERA);
                            egui::Popup::from_toggle_button_response(&eliminar_response).show(|ui| {
                                ui.label(format!("Eliminar '{0}'?", joc.videojoc.nom.to_str().unwrap()));
                                Self::ui_label_secundari(ui, "Aquesta acció no elimina cap fitxer, només el treu del llistat de videojocs a sincronitzar. Els fitxers continuaran disponibles al servidor i a l'ordinador.");
                                ui.add_space(8.0);
                                if Self::ui_danger_button(ui, "Eliminar").clicked() {
                                    pg_ui.eliminar_joc(&mut joc.videojoc);
                                    pg_ui.setup_dashboard_prehook();
                                }
                            });
                        });
                    });
                });
            });
    }
    fn setup_top_panel(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Fitxer", |ui| {
                if ui.button("Afegir joc").clicked() {
                    self.mode_actual = AppMode::EditarJoc;
                }
                if ui.button("Tancar i sortir").clicked() {
                    self.quit_app = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edita", |ui| {
                if ui.button("Preferències").clicked() {
                    self.mode_actual = AppMode::Configuracio;
                }
            });
            ui.menu_button("Visualitza", |ui| {
                if ui.radio_value(&mut self.config_mode_vista_jocs, ModeVistaJocs::Card, "Vista de cartes").clicked() {
                    self.guardar_configuracio(self.config_url.clone(), self.config_usuari.clone(), self.config_contrasenya.clone(), _frame.storage_mut().unwrap());
                    self.setup_dashboard_prehook();
                };
                if ui.radio_value(&mut self.config_mode_vista_jocs, ModeVistaJocs::Row, "Vista de llista").clicked() {
                    self.guardar_configuracio(self.config_url.clone(), self.config_usuari.clone(), self.config_contrasenya.clone(), _frame.storage_mut().unwrap());
                    self.setup_dashboard_prehook();
                };
            });
        });
    }
    fn setup_dashboard_prehook(&mut self) {
        // Resetegem el llistat de videojocs locals a sincornitzar
        let mut clipg = CliPG::default(self.clipg_config_path.clone());
        clipg.load_local_jocs(true);
        self.videojocs_locals.clear();
        for v in clipg.vjocs {
            self.videojocs_locals.push(VideojocUi::new(&v));
        }
        self.pcgamingwiki_buscador_resultats = HashMap::new();
        self.pcgamingwiki_buscador = String::from("");
    }
    fn setup_dashboard(&mut self, centered_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.setup_dashboard_videojocs_habilitats(centered_ui);
        self.setup_dashboard_servidor_status(centered_ui);
        self.setup_dashboard_activitat(centered_ui);
    }
    fn setup_dashboard_videojocs_habilitats(&mut self, centered_ui: &mut egui::Ui) {
        centered_ui.add_space(8.0);
        Self::ui_card(centered_ui, Some("🎮 Videojocs a sincronitzar"), None, |group_ui| {
            egui::ScrollArea::vertical().id_salt("dashboard_videojocs").show(group_ui, |scroll_ui| {
                Self::ui_list_row(scroll_ui, None,|row_ui| {
                    if Self::ui_button(row_ui, "+ Afegir joc").clicked() {
                        self.mode_actual = AppMode::EditarJoc;
                    }
                    row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |right_ui| {
                        if Self::ui_primary_button(right_ui, "🔄 Sincronitzar tots").clicked() {
                            self.sincronitzar_tots();
                        }
                    });
                });
                scroll_ui.add_space(8.0);
                if self.videojocs_locals.is_empty() {
                    scroll_ui.add_space(8.0);
                    scroll_ui.vertical_centered(|ui| {
                        ui.weak("Encara no hi ha cap joc configurat.");
                        ui.weak("Fes servir «Afegir joc» per començar.");
                    });
                }
                for i in 0..self.videojocs_locals.len()  {
                    let joc = self.videojocs_locals.get(i).unwrap();
                    let mode_visualitzacio = joc.mode_vista.unwrap_or(self.config_mode_vista_jocs);
                    match mode_visualitzacio {
                        ModeVistaJocs::Card => Self::ui_videojoc_card(scroll_ui, self, i),
                        ModeVistaJocs::Row => {
                            Self::ui_videojoc_row(scroll_ui, self, i);
                            // scroll_ui.separator();
                        }
                    }
                }
            });
        });
    }
    fn setup_dashboard_servidor_status(&mut self, centered_ui: &mut egui::Ui) {
        centered_ui.add_space(8.0);
        Self::ui_card(centered_ui, None, None, |ui| {
            ui.horizontal_wrapped(|ui| {
                let estat_servidor = self.get_estat_servidor();
                let color;
                if estat_servidor.contains("Desconectat") {
                    color = egui::Color32::DARK_RED;
                } else {
                    color = egui::Color32::DARK_GREEN;
                }
                ui.label("Estat servidor:");
                ui.colored_label(color, format!("{}", estat_servidor));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if Self::ui_button(ui, "⚙ Editar").clicked() {
                        self.mode_actual = AppMode::Configuracio;
                    }
                });
            });
        });
    }
    fn setup_dashboard_activitat(&mut self, centered_ui: &mut egui::Ui) {
        centered_ui.add_space(8.0);
        Self::ui_card(centered_ui, None, None, |group_ui| {
            egui::ScrollArea::vertical().id_salt("dashboard_activitat").auto_shrink([false, false]).show(group_ui, |scroll_ui| {
                scroll_ui.with_layout(egui::Layout::top_down(egui::Align::Min), |log_ui| {
                    let res = self.get_activitat();
                    for line in res.split("\n") {
                        log_ui.label(line);
                    }
                });
            });
        });
    }
    fn setup_configuracio_prehook(&mut self) {}
    fn setup_configuracio(&mut self, centered_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        centered_ui.add_space(8.0);
        Self::ui_card(centered_ui, Some("⚙ Configuració"), None, |group_ui| {
            group_ui.vertical_centered_justified(|vui| {
                vui.add_space(4.0);
                vui.horizontal(|ui| {
                    ui.label("En tancar la finestra:");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.config_tancar_aplicacio, ConfigTancarAplicacio::BackgroundApp, "Executar en segon pla");
                        ui.radio_value(&mut self.config_tancar_aplicacio, ConfigTancarAplicacio::CloseApp, "Tancar la aplicació");
                    });
                });
                vui.add_space(4.0);
                vui.horizontal(|ui| {
                    ui.label("Sincronitzar al tancar la aplicació:");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.config_sincronitzar_al_tancar, "");
                    });
                });
                vui.add_space(4.0);
                vui.horizontal(|ui| {
                    ui.label("Sincronitzar periòdicament cada X minuts:");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.config_sincronitzar_cada_x_minuts)
                                .speed(1)
                                .range(0..=40320)
                                .suffix("    (clica per editar)"),
                        );
                        Self::ui_label_secundari_truncate(ui, "deixar a 0 per desactivar la sincornització periòdica");
                    });
                });
                vui.add_space(4.0);
                vui.horizontal(|ui| {
                    ui.label("Mode de visualització:");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.config_mode_vista_jocs, ModeVistaJocs::Card, "Cartes");
                        ui.radio_value(&mut self.config_mode_vista_jocs, ModeVistaJocs::Row, "Llista");
                    });
                });
                vui.add_space(8.0);
                vui.horizontal(|hui| {
                    hui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Self::ui_primary_button(ui, "Desar").clicked() {
                            self.guardar_configuracio(self.config_url.clone(), self.config_usuari.clone(), self.config_contrasenya.clone(), _frame.storage_mut().unwrap());
                            self.estat_servidor = String::new();
                            self.mode_actual = AppMode::Dashboard;
                        }
                        if Self::ui_danger_button(ui, "Cancel·lar").clicked() {
                            self.restaurar_configuracio(_frame.storage_mut().unwrap());
                            self.estat_servidor = String::new();
                            self.mode_actual = AppMode::Dashboard;
                        }
                    });
                });
            });
            group_ui.add_space(8.0);
        });
        centered_ui.add_space(8.0);
        Self::ui_card(centered_ui, Some("☁ Servidor"), None, |group_ui| {
            group_ui.vertical_centered_justified(|vui| {
                vui.add_space(4.0);
                vui.horizontal(|ui| {
                    ui.label("URL:");
                    Self::ui_textedit_singleline_code_editor_extend(ui, &mut self.config_url);
                });
                vui.add_space(4.0);
                vui.horizontal(|ui| {
                    ui.label("Usuari:");
                    Self::ui_textedit_singleline_code_editor_extend(ui, &mut self.config_usuari);
                });
                vui.add_space(4.0);
                vui.horizontal(|ui| {
                    ui.label("Contrasenya:");
                    Self::ui_textedit_singleline_code_editor_extend(ui, &mut self.config_contrasenya);
                });
                vui.add_space(8.0);
                vui.horizontal(|hui| {
                    hui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Self::ui_primary_button(ui, "Desar").clicked() {
                            self.guardar_configuracio(self.config_url.clone(), self.config_usuari.clone(), self.config_contrasenya.clone(), _frame.storage_mut().unwrap());
                            self.estat_servidor = String::new();
                            self.mode_actual = AppMode::Dashboard;
                        }
                        if Self::ui_danger_button(ui, "Cancel·lar").clicked() {
                            self.restaurar_configuracio(_frame.storage_mut().unwrap());
                            self.estat_servidor = String::new();
                            self.mode_actual = AppMode::Dashboard;
                        }
                    });
                });
            });
            group_ui.add_space(8.0);
        });
    }
    fn setup_editar_joc_prehook(&mut self) {
        // Resetegem el llistat de videojocs disponibles al nuvol
        self.videojocs_remots = self.get_videojocs_remots(false);
        self.servidor_espai_lliure = self.get_espai_lliure();
    }
    fn setup_editar_joc(&mut self, centered_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        centered_ui.add_space(8.0);
        Self::ui_card(centered_ui, Some("🔍 Cercar joc a PCGamingWiki"), None, |group_ui| {
            group_ui.vertical(|vui| {
                vui.horizontal(|ui| {
                    let response = Self::ui_textedit_singleline_extend(ui, &mut self.pcgamingwiki_buscador, Some("Nom del joc...".to_string()));
                    if (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || (Self::ui_neutral_button(ui, ICON_BUSCAR).clicked()) {
                        self.pcgamingwiki_buscador_resultats = self.buscar_videojocs_pcgamingwiki(self.pcgamingwiki_buscador.clone());
                    }
                });
                egui::ScrollArea::vertical().max_height(3.0 * 30.0).show(vui, |scroll_ui| {
                    let mut resultats: Vec<_> = self.pcgamingwiki_buscador_resultats
                        .iter()
                        .map(|(joc, joc_id)| (joc.clone(), joc_id.clone()))
                        .collect();
                    resultats.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                    for (joc, joc_id) in resultats {
                        Self::ui_list_row(scroll_ui, None,|row_ui| {
                            row_ui.strong(joc.clone());
                            row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |right_ui| {
                                if Self::ui_button(right_ui, "Seleccionar").clicked() {
                                    self.joc_afegit_nom = joc.clone();
                                    let joc_path = self.get_videojoc_pcgamingwiki(joc_id.clone());
                                    if joc_path.is_some() {
                                        self.joc_afegit = joc_path.unwrap();
                                    }
                                }
                            });
                        });
                    }
                });
            });
        });
        centered_ui.add_space(8.0);
        Self::ui_card(centered_ui, Some("🎮 Afegir Joc"), None, |group_ui| {
            group_ui.vertical_centered_justified(|vui| {
                vui.add_space(4.0);
                vui.horizontal(|hui| {
                    hui.label("Partides guardades:");
                    if self.joc_afegit.is_empty() {
                        if Self::ui_button(hui, "Seleccionar carpeta on es guarden les partides").clicked() {
                            if let Some(path) = FileDialog::new().pick_folder() {
                                let folder_path = Some(path.display().to_string());
                                let v = Videojoc::new(folder_path.unwrap());
                                self.joc_afegit = v.local_folder.display().to_string();
                                self.joc_afegit_nom = v.nom.into_string().unwrap();
                            }
                        }
                    } else {
                        Self::ui_textedit_singleline_extend(hui, &mut self.joc_afegit, None);
                        if Self::ui_button(hui, "🛠").clicked() {
                            if let Some(path) = FileDialog::new().set_directory(self.joc_afegit.clone()).pick_folder() {
                                let folder_path = Some(path.display().to_string());
                                let v = Videojoc::new(folder_path.unwrap());
                                self.joc_afegit = v.local_folder.display().to_string();
                                self.joc_afegit_nom = v.nom.into_string().unwrap();
                            }
                        }
                    }
                });
                vui.add_space(4.0);
                vui.horizontal(|ui| {
                    ui.label("Nom:");
                    Self::ui_textedit_singleline_extend(ui, &mut self.joc_afegit_nom, Some("selecciona primer la carpeta...".to_string()));
                });
                vui.add_space(8.0);
                vui.horizontal(|hui| {
                    hui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Self::ui_primary_button(ui, "Afegir").clicked() {
                            self.afegir_joc(self.joc_afegit.clone(), self.joc_afegit_nom.clone());
                            self.joc_afegit = String::new();
                            self.joc_afegit_nom = String::new();
                            self.mode_actual = AppMode::Dashboard;
                        }
                        if Self::ui_danger_button(ui, "Cancel·lar").clicked() {
                            self.joc_afegit = String::new();
                            self.joc_afegit_nom = String::new();
                            self.mode_actual = AppMode::Dashboard;
                        }
                    });
                });
            });
        });
        centered_ui.add_space(8.0);
        let servidor_espai_lliure = self.servidor_espai_lliure.clone();
        Self::ui_card(centered_ui, Some("☁ Disponibles al núvol"), Some(&servidor_espai_lliure), |group_ui| {
            egui::ScrollArea::vertical().max_height(group_ui.available_height()).show(group_ui, |scroll_ui| {
                let mut videojocs_remots = Vec::new();
                for joc in self.videojocs_remots.iter() {
                    videojocs_remots.push(joc.clone());
                }
                if videojocs_remots.is_empty() {
                    scroll_ui.vertical_centered(|ui| {
                        ui.weak("No hi ha cap joc disponible al núvol.");
                    });
                }
                for joc in videojocs_remots.iter() {
                    let jbacground;
                    if joc.2 {
                        jbacground = Some(COLOR_SECONDARI);
                    }else {
                        jbacground = None;
                    }
                    Self::ui_list_row(scroll_ui, jbacground, |row_ui| {
                        row_ui.strong(joc.0.clone());
                        row_ui.weak(joc.1.clone());
                        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |right_ui| {
                            let eliminar_response = Self::ui_danger_secondary_button(right_ui, ICON_PAPERERA);
                            egui::Popup::from_toggle_button_response(&eliminar_response).show(|ui| {
                                ui.label("Eliminar tota la informacio del joc guardada al nuvol?");
                                Self::ui_label_secundari(ui, "Atenció, aquesta opció no es pot desfer!");
                                ui.add_space(8.0);
                                if Self::ui_danger_button(ui, "Eliminar").clicked() {
                                    self.eliminar_joc_remot(&joc.0);
                                    self.setup_editar_joc_prehook();
                                }
                            });
                        });
                    });
                }
            });
        });
    }
}
// Bucle principal de egui
impl eframe::App for PgGUI {
    fn ui(&mut self, egui_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &egui_ui.ctx().clone();
        self.setup_signals(ctx, _frame);
        self.setup_style(ctx, _frame);
        egui::Panel::top("menu_bar").show(egui_ui, |ui| {
            self.setup_top_panel(ctx, ui, _frame);
        });
        egui::CentralPanel::default().show(egui_ui, |main_ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(main_ui, |content_ui| {
                content_ui.vertical_centered(|main_vertical_ui| {
                    main_vertical_ui.with_layout(egui::Layout::top_down(egui::Align::Center), |centered_ui| {
                        let content_width = centered_ui.available_width();
                        centered_ui.set_width(content_width);
                        match self.mode_actual {
                            AppMode::Dashboard => {
                                if self.mode_anterior != AppMode::Dashboard || self.videojocs_locals.is_empty() {
                                    self.setup_dashboard_prehook();
                                    self.mode_anterior = AppMode::Dashboard;
                                }
                                self.setup_dashboard(centered_ui, _frame);
                            }
                            AppMode::Configuracio => {
                                if self.mode_anterior != AppMode::Configuracio {
                                    self.setup_configuracio_prehook();
                                    self.mode_anterior = AppMode::Configuracio;
                                }
                                self.setup_configuracio(centered_ui, _frame);
                            }
                            AppMode::EditarJoc => {
                                if self.mode_anterior != AppMode::EditarJoc {
                                    self.setup_editar_joc_prehook();
                                    self.mode_anterior = AppMode::EditarJoc;
                                }
                                self.setup_editar_joc(centered_ui, _frame);
                            }
                        };
                    });
                });
            });
        });
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        println!("Guardant opcions.");
        if let Some(loaded) = eframe::get_value::<PgGUI>(storage, eframe::APP_KEY) {
            println!(
                "Comprovem si hem de iniciar thread: {} vs {}",
                self.config_sincronitzar_cada_x_minuts, loaded.config_sincronitzar_cada_x_minuts,
            );
            if self.config_sincronitzar_cada_x_minuts != loaded.config_sincronitzar_cada_x_minuts {
                self.config_sync_thread();
            }
        }
        eframe::set_value(storage, eframe::APP_KEY, self);
    }
}
