#[derive(Default)]
pub(crate) struct Pointer {
    pub(crate) position: Option<[f64; 2]>,
    press: Option<[f64; 2]>,
    dragged: bool,
}

impl Pointer {
    pub(crate) fn primary_pressed(&mut self) {
        self.press = self.position;
        self.dragged = false;
    }

    /// Returns the start of the rotation delta once the drag threshold is crossed.
    pub(crate) fn moved(&mut self, position: [f64; 2]) -> Option<[f64; 2]> {
        let previous = self.position.replace(position);
        if let Some([x, y]) = self.press {
            let was_dragging = self.dragged;
            self.dragged |= (position[0] - x).hypot(position[1] - y) >= 4.0;
            if self.dragged {
                return if was_dragging { previous } else { self.press };
            }
        }
        None
    }

    pub(crate) fn primary_released(&mut self) -> Option<[f64; 2]> {
        let press = self.press.take();
        if press.is_some() && !self.dragged {
            self.position
        } else {
            None
        }
    }

    pub(crate) fn cancel(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_click_is_distinct_from_drag_and_canceled_press() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.moved([100.0, 100.0]), None);
        pointer.primary_pressed();
        assert_eq!(pointer.moved([102.0, 100.0]), None);
        assert_eq!(pointer.primary_released(), Some([102.0, 100.0]));
        pointer.primary_pressed();
        assert_eq!(pointer.moved([110.0, 100.0]), Some([102.0, 100.0]));
        pointer.moved([102.0, 100.0]);
        assert_eq!(pointer.primary_released(), None);
        pointer.primary_pressed();
        pointer.cancel();
        pointer.moved([102.0, 100.0]);
        assert_eq!(pointer.primary_released(), None);
    }
}
