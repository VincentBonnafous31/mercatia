//! Thin egui adapter sharing the host device and queue.
use crate::coordinates::physical_pointer;
use mercatia_core::{
    camera::Viewport,
    error::{Error, Result},
    globe::Globe,
    pick_result::PickResult,
    tiles::TileKey,
};
use mercatia_wgpu::renderer::{OUTPUT_FORMAT, Renderer};

pub struct GlobeWidget {
    pub globe: Globe,
    renderer: Renderer,
    state: egui_wgpu::RenderState,
    texture: egui::TextureId,
}
pub struct WidgetResponse {
    pub hover: Option<mercatia_core::pick_result::PickResult>,
    pub selection: Option<mercatia_core::pick_result::PickResult>,
    pub pointer: Option<[f64; 2]>,
    pub clicked: bool,
    pub view_generation: u64,
}

/// Outcome from a scripted render through the same integrated globe widget.
pub struct ScriptedFrame {
    pub pick: Option<PickResult>,
    pub pending_object_batches: usize,
    pub object_upload_bytes: u64,
}
impl GlobeWidget {
    pub fn new(state: egui_wgpu::RenderState, globe: Globe) -> Result<Self> {
        let renderer = Renderer::new(
            &state.device,
            &state.queue,
            globe.camera.viewport().size(),
            OUTPUT_FORMAT,
            256 * 1024 * 1024,
        )?;
        let texture = state.renderer.write().register_native_texture(
            &state.device,
            renderer.output(),
            mercatia_wgpu::wgpu::FilterMode::Linear,
        );
        Ok(Self {
            globe,
            renderer,
            state,
            texture,
        })
    }
    pub fn renderer(&self) -> &Renderer {
        &self.renderer
    }
    /// Drag to rotate, secondary drag to tilt, wheel to zoom, R to reset.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Result<WidgetResponse> {
        let available = ui.available_size().max(egui::vec2(1.0, 1.0));
        let (rect, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
        let scale = ui.ctx().pixels_per_point();
        let size = [
            (rect.width() * scale).round().max(1.0) as u32,
            (rect.height() * scale).round().max(1.0) as u32,
        ];
        self.resize(size)?;
        if response.dragged_by(egui::PointerButton::Primary) {
            let delta = response.drag_delta();
            let speed = (self.globe.camera.distance() / 16_000_000.0).clamp(0.00001, 1.0) * 0.25;
            self.globe.camera.navigate(
                -f64::from(delta.x) * speed,
                f64::from(delta.y) * speed,
                1.0,
                0.0,
            )?;
        }
        if response.dragged_by(egui::PointerButton::Secondary) {
            self.globe
                .camera
                .navigate(0.0, 0.0, 1.0, f64::from(response.drag_delta().y) * 0.2)?;
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.globe
                    .camera
                    .navigate(0.0, 0.0, (-f64::from(scroll) * 0.002).exp(), 0.0)?;
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::R)) {
            self.globe.reset()?;
        }
        let visible = self.prepare_terrain()?;
        match self.globe.prepare_objects() {
            Ok(changed) => self
                .renderer
                .sync_objects(self.globe.prepared_scene(), &changed)?,
            Err(Error::MissingCoverage) => {}
            Err(error) => self.globe.diagnostics.push(error.to_string()),
        }
        let pointer = response
            .hover_pos()
            .map(|pos| physical_pointer([pos.x, pos.y], [rect.min.x, rect.min.y], scale))
            .transpose()?;
        let mut hover = None;
        let mut selection = None;
        if let Some(pixel) = pointer {
            match self.globe.point(pixel, false) {
                Ok(result) => hover = Some(result),
                Err(error) => self.globe.diagnostics.push(error.to_string()),
            }
            if response.clicked() {
                match self.globe.point(pixel, true) {
                    Ok(result) => selection = Some(result),
                    Err(error) => self.globe.diagnostics.push(error.to_string()),
                }
            }
        } else {
            self.globe.scene.hover(None)?;
        }
        self.draw(ui, rect, &visible)?;
        Ok(WidgetResponse {
            hover,
            selection,
            pointer,
            clicked: response.clicked(),
            view_generation: self.globe.camera.generation(),
        })
    }

    /// Render a fixed physical viewport and apply at most one scripted pointer
    /// gesture before submitting the first frame eligible to show its result.
    pub fn show_scripted(
        &mut self,
        ui: &mut egui::Ui,
        size: [u32; 2],
        pointer: Option<([f64; 2], bool)>,
        upload_bytes: u64,
    ) -> Result<ScriptedFrame> {
        let scale = ui.ctx().pixels_per_point();
        let requested = egui::vec2(size[0] as f32 / scale, size[1] as f32 / scale);
        let (rect, _) = ui.allocate_exact_size(requested, egui::Sense::hover());
        if !ui.clip_rect().expand(0.01).contains_rect(rect) {
            return Err(Error::InvalidData(format!(
                "scripted globe requires {} by {} physical pixels inside the host, available {:.0} by {:.0}",
                size[0],
                size[1],
                ui.clip_rect().width() * scale,
                ui.clip_rect().height() * scale,
            )));
        }
        self.resize(size)?;
        let visible = self.prepare_terrain()?;
        let pick = pointer
            .map(|(pixel, select)| self.globe.point(pixel, select))
            .transpose()?;
        let changed = self.globe.prepare_objects()?;
        let upload = self.renderer.sync_objects_bounded(
            self.globe.prepared_scene(),
            &changed,
            upload_bytes,
        )?;
        self.draw(ui, rect, &visible)?;
        Ok(ScriptedFrame {
            pick,
            pending_object_batches: upload.pending_batches,
            object_upload_bytes: upload.bytes,
        })
    }

    fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        self.globe.camera.resize(Viewport::new(size[0], size[1])?)?;
        if self.renderer.resize(&self.state.device, size)? {
            self.state
                .renderer
                .write()
                .update_egui_texture_from_wgpu_texture(
                    &self.state.device,
                    self.renderer.output(),
                    mercatia_wgpu::wgpu::FilterMode::Linear,
                    self.texture,
                );
        }
        Ok(())
    }

    fn prepare_terrain(&mut self) -> Result<Vec<TileKey>> {
        let (ready, visible) = self.globe.update()?;
        for tile in ready {
            if let Err(error) = self
                .renderer
                .upload(tile.key.clone(), &tile.mesh, &tile.imagery)
            {
                self.globe.reject(&tile.key);
                return Err(error);
            }
        }
        Ok(visible)
    }

    fn draw(&self, ui: &egui::Ui, rect: egui::Rect, visible: &[TileKey]) -> Result<()> {
        self.renderer.render(&self.globe.camera, visible)?;
        self.renderer
            .render_objects(&self.globe.camera, &self.globe.scene)?;
        ui.painter().image(
            self.texture,
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        ui.ctx().request_repaint();
        Ok(())
    }
}
impl Drop for GlobeWidget {
    fn drop(&mut self) {
        self.state.renderer.write().free_texture(&self.texture);
    }
}
