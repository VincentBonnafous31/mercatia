//! Integrated S5 campaign with a fixed physical globe viewport.
use crate::{
    measurement::{
        events::{self, Event, Observation, OverlaySample, Phase, PreparationSample},
        memory::{Resident, Sampler},
        schema::Counts,
    },
    profiles::{Action, Interaction, Profile, Scenario, VIEWPORT},
};
use mercatia_core::{
    camera::Viewport,
    globe::Globe,
    lod::{LodBudget, ReferenceCenter, count_reference_centers},
    scene::ObjectId,
};
use mercatia_egui::widget::GlobeWidget;
use mercatia_wgpu::renderer::RenderMode;
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const POSITION: Duration = Duration::from_secs(10);
const NAVIGATION: Duration = Duration::from_secs(60);
const STATIONARY: Duration = Duration::from_secs(5);
const UPLOAD_BYTES: u64 = 16 * 1024 * 1024;
const MOVING_VERTICES: usize = 90_000;
const STATIONARY_VERTICES: usize = 350_000;
const ZONES: usize = 5_000;
const QUADS: usize = 50_000;

#[derive(Serialize)]
pub(crate) struct Manifest {
    schema_version: u32,
    render_mode: &'static str,
    pid: u32,
    os: &'static str,
    arch: &'static str,
    optimized: bool,
    calibration: bool,
    seed: u64,
    scenarios: Vec<Scenario>,
    physical_viewport: [u32; 2],
    gpu: String,
    driver: String,
    backend: String,
    upload_bytes: u64,
    moving_vertices: usize,
    stationary_vertices: usize,
    estimated_utc_start_ns: u64,
}

fn physical_viewport() -> mercatia_core::error::Result<Viewport> {
    Viewport::new(VIEWPORT[0], VIEWPORT[1])
}

fn navigation_sample(
    profile: &Profile,
    next_input: usize,
    elapsed_ms: u32,
) -> (u32, Option<Interaction>) {
    let input = profile
        .interactions()
        .get(next_input)
        .copied()
        .filter(|input| elapsed_ms >= input.at_ms);
    // The recipe's pointer pixel and expected hit belong to the same pose.
    (input.map_or(elapsed_ms, |input| input.at_ms), input)
}

struct Plan {
    data: PathBuf,
    cache: PathBuf,
    output: PathBuf,
    scenarios: Vec<Scenario>,
    seed: u64,
    calibration: bool,
    mode: RenderMode,
}

pub fn run(
    data: &Path,
    cache: &Path,
    output: &Path,
    scenario: Option<Scenario>,
    seed: u64,
    mode: RenderMode,
) -> Result<()> {
    launch(Plan {
        data: data.to_path_buf(),
        cache: cache.to_path_buf(),
        output: output.to_path_buf(),
        scenarios: scenario.map_or_else(
            || vec![Scenario::B, Scenario::A, Scenario::C],
            |scenario| vec![scenario],
        ),
        seed,
        calibration: false,
        mode,
    })
}

/// Short run through the same window and submission path, for capture qualification.
pub fn calibrate(data: &Path, cache: &Path, output: &Path) -> Result<()> {
    launch(Plan {
        data: data.to_path_buf(),
        cache: cache.to_path_buf(),
        output: output.to_path_buf(),
        scenarios: vec![Scenario::B],
        seed: 1,
        calibration: true,
        mode: RenderMode::S5,
    })
}

fn launch(plan: Plan) -> Result<()> {
    let output = &plan.output;
    if output.exists() && fs::read_dir(output)?.next().is_some() {
        return Err("campaign output directory must be empty".into());
    }
    fs::create_dir_all(output)?;
    let outcome = Arc::new(Mutex::new(None));
    let app_outcome = outcome.clone();
    let native = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default().with_fullscreen(true),
        ..Default::default()
    };
    eframe::run_native(
        "Mercatia S5 campaign",
        native,
        Box::new(move |cc| {
            let state = cc
                .wgpu_render_state
                .clone()
                .ok_or("wgpu render state unavailable")?;
            Ok(Box::new(Campaign::new(state, plan, app_outcome)?))
        }),
    )
    .map_err(|error| error.to_string())?;
    let mut outcome = outcome.lock().map_err(|_| "campaign status unavailable")?;
    match outcome.take() {
        Some(Ok(())) => Ok(()),
        Some(Err(error)) => Err(error.into()),
        None => Err("campaign closed before all passages completed".into()),
    }
}

struct Campaign {
    state: eframe::egui_wgpu::RenderState,
    plan: Plan,
    outcome: Arc<Mutex<Option<std::result::Result<(), String>>>>,
    epoch: Instant,
    scenario_index: usize,
    repetition: u32,
    sequence: u64,
    active: Option<Pass>,
    memory: Sampler,
    viewport_deadline: Instant,
}

impl Campaign {
    fn new(
        state: eframe::egui_wgpu::RenderState,
        plan: Plan,
        outcome: Arc<Mutex<Option<std::result::Result<(), String>>>>,
    ) -> Result<Self> {
        let epoch = Instant::now();
        let adapter = state.adapter.get_info();
        let manifest = Manifest {
            schema_version: 1,
            render_mode: plan.mode.name(),
            pid: std::process::id(),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            optimized: !cfg!(debug_assertions),
            calibration: plan.calibration,
            seed: plan.seed,
            scenarios: plan.scenarios.clone(),
            physical_viewport: VIEWPORT,
            gpu: adapter.name,
            driver: format!("{} {}", adapter.driver, adapter.driver_info),
            backend: format!("{:?}", adapter.backend),
            upload_bytes: UPLOAD_BYTES,
            moving_vertices: MOVING_VERTICES,
            stationary_vertices: STATIONARY_VERTICES,
            estimated_utc_start_ns: events::nanos(SystemTime::now().duration_since(UNIX_EPOCH)?),
        };
        serde_json::to_writer_pretty(File::create(plan.output.join("manifest.json"))?, &manifest)?;
        for &scenario in &plan.scenarios {
            let profile = Profile::new(scenario, plan.seed);
            fs::write(
                plan.output.join(format!("profile-{scenario:?}.json")),
                profile.manifest()?,
            )?;
        }
        let repetition = u32::from(plan.calibration);
        Ok(Self {
            state,
            plan,
            outcome,
            epoch,
            scenario_index: 0,
            repetition,
            sequence: 0,
            active: None,
            memory: Sampler::start(),
            viewport_deadline: epoch + Duration::from_secs(15),
        })
    }

    fn tick(&mut self, ui: &mut egui::Ui) -> Result<bool> {
        let Some(&scenario) = self.plan.scenarios.get(self.scenario_index) else {
            return Ok(true);
        };
        if self.active.is_none() {
            let available = ui.clip_rect().size() * ui.ctx().pixels_per_point();
            if (available.x + 0.01 < VIEWPORT[0] as f32 || available.y + 0.01 < VIEWPORT[1] as f32)
                && Instant::now() < self.viewport_deadline
            {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
                return Ok(false);
            }
            self.active = Some(Pass::new(
                &self.plan,
                &self.state,
                self.epoch,
                scenario,
                self.repetition,
                self.memory.resident(),
            )?);
        }
        if let Some(pass) = &mut self.active {
            self.sequence += 1;
            match pass.frame(ui, self.sequence) {
                Ok(false) => return Ok(false),
                Ok(true) => pass.finish()?,
                Err(error) => {
                    pass.invalidate(error.to_string());
                    pass.finish()?;
                }
            }
        }
        self.active.take();
        if self.plan.calibration {
            self.scenario_index = self.plan.scenarios.len();
            return Ok(true);
        }
        if self.repetition == 3 {
            self.scenario_index += 1;
            self.repetition = 0;
        } else {
            self.repetition += 1;
        }
        ui.ctx().request_repaint();
        Ok(false)
    }
}

impl eframe::App for Campaign {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let result = egui::Frame::NONE.show(ui, |ui| self.tick(ui)).inner;
        let outcome = match result {
            Ok(false) => return,
            Ok(true) => Ok(()),
            Err(error) => Err(error.to_string()),
        };
        if let Ok(mut status) = self.outcome.lock() {
            *status = Some(outcome);
        }
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

struct Pass {
    widget: GlobeWidget,
    profile: Profile,
    references: Vec<ReferenceCenter>,
    output: BufWriter<File>,
    epoch: Instant,
    phase: Phase,
    phase_start: Instant,
    scenario: Scenario,
    repetition: u32,
    input: usize,
    pending_visual: [Option<(usize, ObjectId)>; 2],
    visible_inputs: [Option<(usize, ObjectId)>; 2],
    incidents: Vec<String>,
    edit_step: u8,
    edit_results: [Option<u64>; 3],
    selected_before: Option<u64>,
    first_edit_submission: Option<Instant>,
    bounds_missed: bool,
    finalized: bool,
    resident: Resident,
    last_clock: Option<Instant>,
    calibration: bool,
}

impl Pass {
    fn new(
        plan: &Plan,
        state: &eframe::egui_wgpu::RenderState,
        epoch: Instant,
        scenario: Scenario,
        repetition: u32,
        resident: Resident,
    ) -> Result<Self> {
        let clock = Instant::now();
        let mut output = BufWriter::new(File::create_new(
            plan.output.join(format!("{scenario:?}-{repetition}.jsonl")),
        )?);
        events::write(
            &mut output,
            &Observation {
                at_ns: events::nanos(clock.duration_since(epoch)),
                scenario,
                repetition,
                phase: Phase::Loading,
                data: Event::Phase,
            },
        )?;
        output.flush()?;
        let profile = Profile::new(scenario, plan.seed);
        let references = profile
            .reference_centers()?
            .into_iter()
            .map(ReferenceCenter::from)
            .collect();
        let viewport = physical_viewport()?;
        let mut globe = Globe::open(
            &plan.data,
            &plan.cache.join(format!("{scenario:?}")),
            viewport,
        )?;
        globe.scene = profile.scene()?;
        globe.warm_picking()?;
        globe
            .camera
            .reset(&profile.camera_at(0).camera(viewport)?)?;
        globe.configure_object_detail(LodBudget::new(MOVING_VERTICES, STATIONARY_VERTICES)?);
        let mut widget = GlobeWidget::new(state.clone(), globe)?;
        widget.configure_render_mode(plan.mode)?;
        let mut pass = Self {
            widget,
            profile,
            references,
            output,
            epoch,
            scenario,
            repetition,
            phase: Phase::Loading,
            phase_start: clock,
            input: 0,
            pending_visual: [None; 2],
            visible_inputs: [None; 2],
            incidents: vec![],
            edit_step: 0,
            edit_results: [None; 3],
            selected_before: None,
            first_edit_submission: None,
            bounds_missed: false,
            finalized: false,
            resident,
            last_clock: None,
            calibration: plan.calibration,
        };
        pass.start_phase(Phase::Positioning)?;
        Ok(pass)
    }

    fn record(&mut self, data: Event) -> Result<()> {
        self.record_at(Instant::now(), data)
    }

    fn record_at(&mut self, time: Instant, data: Event) -> Result<()> {
        events::write(
            &mut self.output,
            &Observation {
                at_ns: events::nanos(time.duration_since(self.epoch)),
                scenario: self.scenario,
                repetition: self.repetition,
                phase: self.phase,
                data,
            },
        )?;
        Ok(())
    }

    fn start_phase(&mut self, phase: Phase) -> Result<()> {
        self.phase = phase;
        self.phase_start = Instant::now();
        self.record_at(self.phase_start, Event::Phase)?;
        self.record_clock(true)?;
        self.output.flush()?;
        Ok(())
    }

    fn invalidate(&mut self, reason: impl Into<String>) {
        self.incidents.push(reason.into());
    }

    fn frame(&mut self, ui: &mut egui::Ui, frame: u64) -> Result<bool> {
        let ui_started = Instant::now();
        self.record_clock(false)?;
        let (positioning, navigation, stationary) = if self.calibration {
            (
                Duration::from_secs(2),
                Duration::from_secs(6),
                Duration::from_secs(3),
            )
        } else {
            (POSITION, NAVIGATION, STATIONARY)
        };
        match self.phase {
            Phase::Positioning if self.phase_start.elapsed() >= positioning => {
                self.start_phase(Phase::Navigation)?
            }
            Phase::Navigation if self.phase_start.elapsed() >= navigation => {
                if self.input != self.profile.interactions().len() {
                    self.invalidate("Navigation ended with unsent inputs");
                }
                self.start_phase(Phase::Stationary)?;
                self.widget.globe.camera.reset(
                    &self
                        .profile
                        .camera_at(60_000)
                        .camera(physical_viewport()?)?,
                )?;
            }
            Phase::Stationary if self.phase_start.elapsed() >= stationary => {
                self.start_phase(Phase::Editing)?
            }
            _ => {}
        }
        let active = self.phase == Phase::Navigation;
        self.widget.globe.set_navigation_active(active);
        let elapsed_ms = self.phase_start.elapsed().as_millis() as u32;
        let input = if active {
            let (pose_time_ms, input) = navigation_sample(&self.profile, self.input, elapsed_ms);
            self.widget.globe.camera.reset(
                &self
                    .profile
                    .camera_at(pose_time_ms)
                    .camera(physical_viewport()?)?,
            )?;
            input
        } else {
            None
        };
        let mut pointer =
            input.map(|input| (input.pixel.map(f64::from), input.action == Action::Click));
        if self.phase == Phase::Editing && self.edit_step < 3 {
            pointer = Some(self.edit_pointer()?);
        }
        let started_input = Instant::now();
        let rendered = self
            .widget
            .show_scripted(ui, VIEWPORT, pointer, UPLOAD_BYTES)?;
        let picked = rendered
            .pick
            .and_then(|result| result.object)
            .map(|id| id.0);
        if let Some(input) = input {
            let number = self.input;
            self.record_at(
                started_input,
                Event::Input {
                    input: number,
                    scheduled_ms: input.at_ms,
                    action: input.action,
                    expected: input.expected_id,
                    picked,
                    picked_revision: picked
                        .and_then(|id| self.widget.globe.scene.object(ObjectId(id)))
                        .map(mercatia_core::scene::Object::revision),
                },
            )?;
            let slot = usize::from(input.action == Action::Click);
            self.pending_visual[slot] = picked.map(|id| (number, ObjectId(id)));
            self.visible_inputs[slot] = self.pending_visual[slot];
            self.input += 1;
        }
        let counts = self.counts();
        if active
            && self.scenario == Scenario::A
            && !self.bounds_missed
            && (counts.visible_zones < 4000 || counts.visible_quads < 40000)
        {
            self.bounds_missed = true;
            self.invalidate(format!(
                "A visibility at {elapsed_ms} ms: {} zones, {} quads",
                counts.visible_zones, counts.visible_quads
            ));
        }
        let full_detail = rendered.full_detail;
        let witness = ObjectId(self.profile.edit().id);
        let edited_representation = self.phase == Phase::Editing
            && self.edit_step >= 2
            && full_detail
            && (self.widget.renderer().overlay_contributes_object(witness)
                || self.widget.renderer().contains_object(witness));
        if edited_representation && self.first_edit_submission.is_none() {
            self.first_edit_submission = Some(Instant::now());
        }
        let visual_inputs = self.visible_inputs.map(|input| {
            input
                .filter(|(_, id)| self.widget.renderer().contains_object(*id))
                .map(|(input, _)| input)
        });
        self.draw_feedback(ui, visual_inputs);
        let timing = self.widget.globe.object_preparation_timing();
        self.record(Event::Frame {
            frame,
            ui_started_ns: Some(events::nanos(ui_started.duration_since(self.epoch))),
            phase_ns: events::nanos(self.phase_start.elapsed()),
            counts,
            pending_object_batches: rendered.pending_object_batches,
            upload_bytes: rendered.object_upload_bytes,
            preparation: Some(PreparationSample {
                submitted: timing.submitted,
                completed: timing.completed,
                discarded: timing.discarded,
                worker_ns: events::nanos(timing.worker_time),
            }),
            overlay: self
                .widget
                .renderer()
                .overlay_report()
                .map(|overlay| OverlaySample {
                    completed: overlay.completed,
                    discarded: overlay.discarded,
                    worker_ns: overlay.worker_ns,
                    raster_submissions: overlay.raster_submissions,
                    contributing_sectors: overlay.contributing_sectors,
                    contributing_objects: overlay.contributing_objects,
                }),
            tracked_cpu_bytes: self.widget.globe.tracked_render_bytes()
                + counts.source_vertices * 24,
            tracked_gpu_bytes: self.widget.renderer().allocated_bytes(),
            resident_cpu_bytes: self.resident.bytes(),
            full_detail,
            edited_representation,
            detail_budget_limited: self.widget.globe.prepared_scene().budget_limited(),
            visual_inputs,
        })?;
        for slot in 0..self.pending_visual.len() {
            if let Some((input, id)) = self.pending_visual[slot]
                && self.widget.renderer().contains_object(id)
            {
                self.pending_visual[slot] = None;
                self.record(Event::VisualCandidate { input, frame })?;
            }
        }
        if self.phase == Phase::Editing && self.edit_step < 3 {
            self.edit_results[usize::from(self.edit_step)] = picked;
            self.edit_step += 1;
            if self.edit_step == 3 {
                self.record(Event::Edit {
                    object: self.profile.edit().id,
                    old_before: self.edit_results[0],
                    old_after: self.edit_results[1],
                    new_after: self.edit_results[2],
                    selected_before: self.selected_before,
                    selected_after: self.widget.globe.scene.selected().map(|id| id.0),
                })?;
            }
        }
        Ok(self.phase == Phase::Editing
            && self.edit_step == 3
            && (self
                .first_edit_submission
                .is_some_and(|first| first.elapsed() >= Duration::from_millis(300))
                || self.phase_start.elapsed() >= STATIONARY))
    }

    fn draw_feedback(&self, ui: &egui::Ui, visible: [Option<usize>; 2]) {
        let origin = ui.min_rect().min + egui::vec2(12.0, 12.0);
        for (slot, (number, state)) in visible.into_iter().zip(self.visible_inputs).enumerate() {
            if let (Some(number), Some((_, id))) = (number, state) {
                let top = origin + egui::vec2(0.0, slot as f32 * 28.0);
                let label = if slot == 0 { "Survol" } else { "Sélection" };
                let galley = ui.painter().layout_no_wrap(
                    format!("{label} {} · entrée {}", id.0, number + 1),
                    egui::FontId::monospace(14.0),
                    egui::Color32::WHITE,
                );
                let padding = egui::vec2(6.0, 4.0);
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(top, galley.size() + padding * 2.0),
                    2.0,
                    egui::Color32::BLACK,
                );
                ui.painter()
                    .galley(top + padding, galley, egui::Color32::WHITE);
            }
        }
    }

    fn edit_pointer(&mut self) -> Result<([f64; 2], bool)> {
        self.visible_inputs[0] = None;
        self.pending_visual[0] = None;
        let edit = self.profile.edit();
        if self.edit_step == 0 {
            self.selected_before = self.widget.globe.scene.selected().map(|id| id.0);
        } else if self.edit_step == 1 {
            self.widget
                .globe
                .scene
                .replace(ObjectId(edit.id), self.profile.edit_geometry()?)?;
        }
        let target = if self.edit_step == 2 {
            edit.after
        } else {
            edit.before
        };
        let pose = crate::profiles::Pose {
            target,
            ..self.profile.camera_at(60_000)
        };
        self.widget
            .globe
            .camera
            .reset(&pose.camera(physical_viewport()?)?)?;
        Ok(([960.0, 540.0], false))
    }

    fn counts(&self) -> Counts {
        let camera = &self.widget.globe.camera;
        let uploaded = self.widget.renderer().object_counts();
        Counts {
            source_zones: ZONES as u64,
            source_quads: QUADS as u64,
            source_vertices: (ZONES * 160 + QUADS * 4) as u64,
            visible_zones: count_reference_centers(camera, &self.references[..ZONES]),
            visible_quads: count_reference_centers(camera, &self.references[ZONES..]),
            submitted_vertices: uploaded.vertices as u64,
            submitted_objects: uploaded.objects as u64,
        }
    }

    fn finish(&mut self) -> Result<()> {
        self.record_clock(true)?;
        let incidents = std::mem::take(&mut self.incidents);
        self.record(Event::End {
            valid_protocol: incidents.is_empty(),
            incidents,
        })?;
        self.output.flush()?;
        self.finalized = true;
        Ok(())
    }

    fn record_clock(&mut self, force: bool) -> Result<()> {
        let before = Instant::now();
        if !force
            && self
                .last_clock
                .is_some_and(|last| before.duration_since(last) < Duration::from_secs(2))
        {
            return Ok(());
        }
        let Some(anchor) = self.resident.qpc() else {
            return Ok(());
        };
        let unix_ns = events::nanos(SystemTime::now().duration_since(UNIX_EPOCH)?);
        let after = Instant::now();
        if unix_ns.abs_diff(anchor.unix_ns) >= 2_000_000_000 {
            return Ok(());
        }
        self.last_clock = Some(before);
        let bracket = after.duration_since(before);
        self.record_at(
            before + bracket / 2,
            Event::Clock {
                unix_ns,
                bracket_ns: events::nanos(bracket),
                qpc: anchor.counter,
                qpc_bracket: anchor.bracket,
                qpc_frequency: anchor.frequency,
                qpc_unix_ns: anchor.unix_ns,
            },
        )
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        if !self.finalized {
            self.invalidate("Pass interrupted before completion");
            let _ = self.finish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercatia_core::{draping::Surface, geodesy::Geodetic, picking::PickIndex};

    struct AnalyticTerrain;

    impl Surface for AnalyticTerrain {
        fn height(&self, point: Geodetic) -> mercatia_core::error::Result<f64> {
            Ok(crate::generate::elevation(
                point.longitude(),
                point.latitude(),
            ))
        }

        fn height_bounds(&self) -> (f64, f64) {
            (-500.0, 4_700.0)
        }

        fn slope_bound(&self) -> Option<f64> {
            Some(0.1)
        }
    }

    #[test]
    fn late_corridor_input_uses_its_scheduled_camera_pose() {
        let profile = Profile::new(Scenario::C, 1);
        let input = profile.interactions()[48];
        assert_eq!(input.at_ms, 32_250);

        let elapsed_ms = input.at_ms + 4;
        let (pose_time_ms, due) = navigation_sample(&profile, 48, elapsed_ms);
        assert_eq!(due.unwrap().expected_id, input.expected_id);
        assert_eq!(pose_time_ms, input.at_ms);

        let scene = profile.scene().unwrap();
        let mut picker = PickIndex::default();
        picker.synchronize(&scene).unwrap();
        let hit_at = |time| {
            let camera = profile
                .camera_at(time)
                .camera(physical_viewport().unwrap())
                .unwrap();
            picker
                .pick(
                    &scene,
                    camera.generation(),
                    camera.ray(input.pixel.map(f64::from)).unwrap(),
                    &AnalyticTerrain,
                    0.1,
                )
                .unwrap()
                .object
        };
        assert_eq!(hit_at(elapsed_ms), Some(ObjectId(774)));
        assert_eq!(hit_at(pose_time_ms), Some(ObjectId(input.expected_id)));

        let (pose_time_ms, due) = navigation_sample(&profile, 49, elapsed_ms);
        assert!(due.is_none());
        assert_eq!(pose_time_ms, elapsed_ms);
    }
}
