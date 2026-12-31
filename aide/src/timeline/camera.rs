//! Where the timeline is looking, and how it moves.
//!
//! A drag moves the camera exactly with the hand. Glide, spring and smooth zoom act only after
//! release, and any new input takes over from them at once.

/// The least room for each lane.
pub const LANE: f64 = 40.0;
pub const MIN_SCALE: f64 = 0.02;
pub const MAX_SCALE: f64 = 60.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Axis {
    Undecided,
    Time,
    Lanes,
}

#[derive(Clone, Debug)]
struct Drag {
    from: (f64, f64),
    start: (f64, f64),
    axis: Axis,
}

#[derive(Clone, Debug)]
pub struct Camera {
    /// Unit at the anchor, which is where Now rests, and lane at the focus line.
    pub x: f64,
    pub y: f64,
    /// Pixels per unit.
    pub scale: f64,
    pub lane: usize,
    /// Room for each lane, in pixels.
    pub row: f64,
    /// All lanes fit, so they stay where they are and only the focus moves.
    pub fixed: bool,
    velocity: (f64, f64),
    zoom_to: f64,
    /// Zooming keeps the point this many pixels from the anchor still.
    zoom_at: f64,
    drag: Option<Drag>,
    end: f64,
    lanes: usize,
    /// On its way to Now, which moved on.
    follow: bool,
}

impl Camera {
    /// A short history is spread out, a long one shows its latest part.
    pub fn new(end: f64, lanes: usize) -> Self {
        let scale = (900.0 / end.max(1.0)).clamp(16.0, 48.0);
        Self {
            x: end,
            y: 0.0,
            scale,
            lane: 0,
            row: LANE,
            fixed: false,
            velocity: (0.0, 0.0),
            zoom_to: scale,
            zoom_at: 0.0,
            drag: None,
            end,
            lanes,
            follow: false,
        }
    }

    /// The history changed. Someone looking at Now glides along with it; anyone else stays where they
    /// are. Returns whether it has to move.
    pub fn extend(&mut self, end: f64, lanes: usize) -> bool {
        let at_now = (self.follow || self.x >= self.end - 0.5) && self.drag.is_none();
        (self.end, self.lanes) = (end, lanes.max(1));
        self.x = self.x.min(end);
        self.lane = self.lane.min(self.lanes - 1);
        self.follow = at_now && self.x < end;
        self.follow
    }

    pub fn go_to_now(&mut self) {
        *self = Self { row: self.row, fixed: self.fixed, ..Self::new(self.end, self.lanes) };
    }

    /// The lane at the focus line's usual place.
    pub fn top(&self) -> f64 {
        if self.fixed { 0.0 } else { self.y }
    }

    pub fn press(&mut self, at: (f64, f64)) {
        self.velocity = (0.0, 0.0);
        self.follow = false;
        self.zoom_to = self.scale;
        self.drag = Some(Drag { from: at, start: (self.x, self.y), axis: Axis::Undecided });
    }

    /// Follows the hand. `dt` is the time since the last movement, used only for the later glide.
    pub fn drag_to(&mut self, at: (f64, f64), dt: f64) {
        let Some(drag) = &mut self.drag else { return };
        let (dx, dy) = (at.0 - drag.from.0, at.1 - drag.from.1);
        if drag.axis == Axis::Undecided && dx.abs().max(dy.abs()) >= 4.0 {
            drag.axis = if dx.abs() >= dy.abs() { Axis::Time } else { Axis::Lanes };
        }
        match drag.axis {
            Axis::Undecided => {}
            Axis::Time => {
                let x = (drag.start.0 - dx / self.scale).clamp(0.0, self.end);
                let v = (x - self.x) / dt.max(0.001);
                self.velocity.0 += (v - self.velocity.0) * 0.4;
                self.x = x;
            }
            Axis::Lanes => {
                // Either the lanes or the focus are in the hand.
                let by = if self.fixed { dy } else { -dy } / self.row;
                self.y = (drag.start.1 + by).clamp(-0.4, self.lanes as f64 - 0.6);
            }
        }
    }

    /// Past halfway, the nearest lane is already the next one, so rounding is the snap rule.
    pub fn release(&mut self) {
        if self.drag.take().is_some() {
            self.go_to_lane(self.y.round() as i64);
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn go_to_lane(&mut self, lane: i64) {
        self.lane = lane.clamp(0, self.lanes as i64 - 1) as usize;
    }

    pub fn push(&mut self, pixels_per_second: f64) {
        self.follow = false;
        self.velocity.0 = pixels_per_second / self.scale;
    }

    pub fn zoom_by(&mut self, factor: f64, at: f64) {
        self.zoom_to = (self.zoom_to * factor).clamp(MIN_SCALE, MAX_SCALE);
        self.zoom_at = at;
    }

    pub fn stop_glide(&mut self) {
        self.velocity.0 = 0.0;
    }

    /// Advances the animation and says whether anything is still moving.
    pub fn step(&mut self, dt: f64) -> bool {
        let dt = dt.min(1.0 / 30.0);
        let mut moving = false;

        if self.scale != self.zoom_to {
            let old = self.scale;
            let ratio = (self.zoom_to / old).powf(1.0 - (-14.0 * dt).exp());
            self.scale = old * ratio;
            if (self.scale / self.zoom_to).ln().abs() < 0.002 {
                self.scale = self.zoom_to;
            }
            self.x += self.zoom_at / old - self.zoom_at / self.scale;
            self.x = self.x.clamp(0.0, self.end);
            moving = true;
        }
        if self.drag.is_some() {
            return moving;
        }

        if self.follow {
            self.x += (self.end - self.x) * (1.0 - (-5.0 * dt).exp());
            if (self.end - self.x) * self.scale < 0.5 {
                self.x = self.end;
                self.follow = false;
            }
            moving = true;
        }
        if self.velocity.0 != 0.0 {
            self.x += self.velocity.0 * dt;
            self.velocity.0 *= (-3.5 * dt).exp();
            let outside = self.x < 0.0 || self.x > self.end;
            if outside || (self.velocity.0 * self.scale).abs() < 8.0 {
                self.velocity.0 = 0.0;
                self.x = self.x.clamp(0.0, self.end);
            }
            moving = true;
        }

        let target = self.lane as f64;
        if self.y != target || self.velocity.1 != 0.0 {
            // Critically damped, solved exactly, so it cannot overshoot or blow up on a slow frame.
            const K: f64 = 18.0;
            let offset = self.y - target;
            let c = self.velocity.1 + K * offset;
            let decay = (-K * dt).exp();
            self.y = target + (offset + c * dt) * decay;
            self.velocity.1 = (self.velocity.1 - K * c * dt) * decay;
            if (self.y - target).abs() * self.row < 0.3 && self.velocity.1.abs() * self.row < 5.0 {
                self.y = target;
                self.velocity.1 = 0.0;
            }
            moving = true;
        }
        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(c: &mut Camera) {
        for _ in 0..1000 {
            if !c.step(1.0 / 60.0) {
                return;
            }
        }
        panic!("never settled: {c:?}");
    }

    fn drag_down_by(lanes: f64) -> Camera {
        let mut c = Camera::new(100.0, 5);
        c.press((0.0, 0.0));
        c.drag_to((0.0, -lanes * LANE), 0.01);
        assert!((c.y - lanes).abs() < 1e-9, "follows the hand exactly");
        c.release();
        settle(&mut c);
        c
    }

    #[test]
    fn past_halfway_snaps_on_and_short_of_it_springs_back() {
        assert_eq!(drag_down_by(0.6).y, 1.0);
        assert_eq!(drag_down_by(0.4).y, 0.0);
    }

    #[test]
    fn lanes_that_all_fit_stay_and_the_focus_follows_the_hand() {
        let mut c = Camera { fixed: true, ..Camera::new(100.0, 5) };
        c.press((0.0, 0.0));
        c.drag_to((0.0, 2.0 * LANE), 0.01);
        c.release();
        settle(&mut c);
        assert_eq!((c.lane, c.y, c.top()), (2, 2.0, 0.0));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor_still() {
        let mut c = Camera::new(1000.0, 1);
        c.x = 500.0;
        let under = c.x + 200.0 / c.scale;
        c.zoom_by(3.0, 200.0);
        settle(&mut c);
        assert_eq!(c.scale, 48.0);
        assert!((c.x + 200.0 / c.scale - under).abs() < 1e-6);
    }

    #[test]
    fn new_commits_move_only_someone_looking_at_now() {
        let mut c = Camera::new(100.0, 2);
        assert!(c.extend(110.0, 3) && c.x == 100.0, "glides instead of jumping");
        // More can happen on the way.
        c.step(0.016);
        assert!(c.x > 100.0 && c.extend(112.0, 3));
        settle(&mut c);
        assert_eq!(c.x, 112.0);
        c.x = 50.0;
        assert!(!c.extend(120.0, 1));
        assert_eq!(c.x, 50.0);
        c.go_to_now();
        assert_eq!(c.x, 120.0);
    }

    #[test]
    fn grabbing_stops_everything() {
        let mut c = Camera::new(1000.0, 3);
        c.x = 500.0;
        c.push(4000.0);
        c.zoom_by(2.0, 0.0);
        c.step(0.016);
        c.press((0.0, 0.0));
        let before = (c.x, c.y, c.scale);
        assert!(!c.step(0.016));
        assert_eq!(before, (c.x, c.y, c.scale));
    }
}
