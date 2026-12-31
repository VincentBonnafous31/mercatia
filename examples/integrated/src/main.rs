#[path = "../../validation_view.rs"]
mod validation_view;

use mercatia_core::{camera::Viewport, globe::Globe};
use mercatia_egui::widget::GlobeWidget;
use mercatia_wgpu::renderer::RenderMode;
use std::path::PathBuf;
type AnyError = Box<dyn std::error::Error + Send + Sync>;
fn value(args: &[String], name: &str) -> Result<String, AnyError> {
    args.windows(2)
        .find(|a| a[0] == name)
        .map(|a| a[1].clone())
        .ok_or_else(|| format!("missing {name}").into())
}
struct App {
    widget: GlobeWidget,
    error: Option<String>,
    frames: u64,
    limit: Option<u64>,
    trace_picks: bool,
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.horizontal(|ui| {
            ui.heading("Mercatia");
            ui.label("Globe synthétique hors connexion");
            if ui.button("Vue initiale (R)").clicked()
                && let Err(e) = self.widget.globe.reset()
            {
                self.error = Some(e.to_string());
            }
            if self.trace_picks
                && let Some(diagnostic) = self.widget.globe.diagnostics.last()
            {
                ui.label(diagnostic);
            }
        });
        ui.horizontal(|ui| {
            for (label, lon, lat, distance) in [
                ("Zone témoin", 6.0, 45.0, 30_000.0),
                ("Antiméridien", 180.0, 10.0, 80_000.0),
                ("Pôle", 0.0, 89.9, 500_000.0),
            ] {
                if ui.button(label).clicked()
                    && let Err(error) = self.widget.globe.focus(lon, lat, distance)
                {
                    self.error = Some(error.to_string());
                }
            }
            ui.label(format!(
                "Survol : {:?} · Sélection : {:?}",
                self.widget.globe.scene.hovered(),
                self.widget.globe.scene.selected()
            ));
        });
        ui.label(
            "Glisser : rotation · Molette : zoom · Glisser avec le bouton droit : inclinaison",
        );
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if !self.trace_picks
            && let Some(diagnostic) = self.widget.globe.diagnostics.last()
        {
            ui.label(diagnostic);
        }
        match self.widget.show(ui) {
            Ok(response) => {
                if self.trace_picks
                    && let (Some(pixel), Some(result)) = (response.pointer, response.selection)
                {
                    validation_view::trace_pick(pixel, &self.widget.globe.camera, &result);
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        self.frames += 1;
        if self.limit.is_some_and(|limit| self.frames >= limit) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
fn run() -> Result<(), AnyError> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!(
            "mercatia-demo generate --output PATH --seed N\nmercatia-demo view --data PATH --cache PATH [--frames N]"
        );
        println!("mercatia-demo generate-profile --scenario A|B|C --seed N --output FILE");
        println!(
            "mercatia-demo run --data PATH --cache PATH --output PATH [--scenario A|B|C] [--seed N] [--render-mode s5|geometry|textures|hybrid]"
        );
        println!("mercatia-demo report --input PATH");
        println!("mercatia-demo calibrate-presentation --data PATH --cache PATH --output PATH");
        println!(
            "Validation options for view: --orbit LON,LAT,DISTANCE,HEADING,TILT --height PIXELS --trace-picks"
        );
        return Ok(());
    }
    match args[0].as_str() {
        "generate" => {
            let path = PathBuf::from(value(&args, "--output")?);
            let seed = value(&args, "--seed")?.parse()?;
            mercatia_demo::generate::generate(&path, seed)?;
            println!("Generated local synthetic tiles: {}", path.display());
            Ok(())
        }
        "generate-profile" => {
            use std::io::Write;
            let scenario = value(&args, "--scenario")?.parse()?;
            let seed = value(&args, "--seed")?.parse()?;
            let path = PathBuf::from(value(&args, "--output")?);
            let profile = mercatia_demo::profiles::Profile::new(scenario, seed);
            let manifest = profile.manifest()?;
            std::fs::File::create_new(&path)?.write_all(&manifest)?;
            println!("Generated S5 workload recipe: {}", path.display());
            Ok(())
        }
        "run" => {
            let mode_options = args.iter().filter(|arg| *arg == "--render-mode").count();
            if mode_options > 1 {
                return Err("--render-mode can be supplied only once".into());
            }
            let mode = if mode_options == 1 {
                value(&args, "--render-mode")?.parse()?
            } else {
                RenderMode::S5
            };
            let scenario = args
                .iter()
                .any(|arg| arg == "--scenario")
                .then(|| value(&args, "--scenario"))
                .transpose()?
                .map(|scenario| scenario.parse())
                .transpose()?;
            let seed = args
                .iter()
                .any(|arg| arg == "--seed")
                .then(|| value(&args, "--seed"))
                .transpose()?
                .map(|seed| seed.parse())
                .transpose()?
                .unwrap_or(1);
            mercatia_demo::runner::run(
                &PathBuf::from(value(&args, "--data")?),
                &PathBuf::from(value(&args, "--cache")?),
                &PathBuf::from(value(&args, "--output")?),
                scenario,
                seed,
                mode,
            )
        }
        "snapshot" => {
            let mode = args
                .iter()
                .any(|a| a == "--render-mode")
                .then(|| value(&args, "--render-mode"))
                .transpose()?
                .map(|mode| mode.parse())
                .transpose()?
                .unwrap_or_default();
            let data = PathBuf::from(value(&args, "--data")?);
            let cache = PathBuf::from(value(&args, "--cache")?);
            let output = PathBuf::from(value(&args, "--output")?);
            if args.iter().any(|a| a == "--reference") {
                mercatia_demo::snapshot::snapshot_reference(&data, &cache, &output, mode)?;
            } else if args.iter().any(|a| a == "--scenario") {
                mercatia_demo::snapshot::snapshot_profile(
                    &data,
                    &cache,
                    &output,
                    value(&args, "--scenario")?.parse()?,
                    value(&args, "--at-ms")?.parse()?,
                    mode,
                )?;
            } else {
                mercatia_demo::snapshot::snapshot_mode(
                    &data,
                    &cache,
                    &output,
                    args.windows(2)
                        .find(|a| a[0] == "--focus")
                        .map(|a| a[1].as_str()),
                    mode,
                )?;
            }
            Ok(())
        }
        "calibrate-presentation" => mercatia_demo::runner::calibrate(
            &PathBuf::from(value(&args, "--data")?),
            &PathBuf::from(value(&args, "--cache")?),
            &PathBuf::from(value(&args, "--output")?),
        ),
        "report" => mercatia_demo::report::write_report(
            &PathBuf::from(value(&args, "--input")?),
            std::io::stdout().lock(),
        ),
        "view" => {
            let data = PathBuf::from(value(&args, "--data")?);
            let cache = PathBuf::from(value(&args, "--cache")?);
            let limit = args
                .windows(2)
                .find(|a| a[0] == "--frames")
                .map(|a| a[1].parse())
                .transpose()?;
            let mut globe = Globe::open(&data, &cache, Viewport::new(1280, 720)?)?;
            if args.iter().any(|a| a == "--orbit") {
                validation_view::Orbit::parse(&value(&args, "--orbit")?)?.apply(&mut globe)?;
            }
            let height = if args.iter().any(|a| a == "--height") {
                value(&args, "--height")?.parse::<u16>()?
            } else {
                800
            };
            Viewport::new(1280, u32::from(height))?;
            let trace_picks = args.iter().any(|a| a == "--trace-picks");
            let mode = args
                .iter()
                .any(|a| a == "--render-mode")
                .then(|| value(&args, "--render-mode"))
                .transpose()?
                .map(|name| name.parse::<RenderMode>())
                .transpose()?
                .unwrap_or_default();
            let options = eframe::NativeOptions {
                renderer: eframe::Renderer::Wgpu,
                viewport: egui::ViewportBuilder::default()
                    .with_inner_size([1280.0, f32::from(height)]),
                ..Default::default()
            };
            eframe::run_native(
                "Mercatia S5",
                options,
                Box::new(move |cc| {
                    let state = cc
                        .wgpu_render_state
                        .clone()
                        .ok_or("wgpu render state unavailable")?;
                    let mut widget = GlobeWidget::new(state, globe)?;
                    widget.configure_render_mode(mode)?;
                    Ok(Box::new(App {
                        widget,
                        error: None,
                        frames: 0,
                        limit,
                        trace_picks,
                    }))
                }),
            )
            .map_err(|e| e.to_string().into())
        }
        command => Err(format!("unsupported command {command}; use --help").into()),
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
