const MAX_SLIDE: f32 = 32.0;
const SETTLED: f32 = 0.002;

#[derive(Default)]
struct Position {
    target: i16,
    // Fractional distance from the target in cells, including across the i16 boundary.
    offset: f32,
}

impl Position {
    fn move_to(&mut self, target: i16) -> bool {
        self.offset -= f32::from(target.wrapping_sub(self.target));
        self.target = target;
        if self.offset.abs() > MAX_SLIDE {
            self.offset = 0.0;
            return true;
        }
        false
    }

    fn advance(&mut self, factor: f32) {
        self.offset *= factor;
        if self.offset.abs() < SETTLED {
            self.offset = 0.0;
        }
    }
}

#[derive(Default)]
pub(crate) struct TapeMotion {
    initialized: bool,
    moving_together: bool,
    camera: Position,
    pointer: Position,
}

pub(crate) struct TapeView {
    pub first: i16,
    pub fraction: f32,
    pub caret_slot: f32,
}

impl TapeMotion {
    pub fn snap(&mut self, start: i16, ptr: i16) {
        self.initialized = true;
        self.moving_together = false;
        self.camera = Position {
            target: start,
            offset: 0.0,
        };
        self.pointer = Position {
            target: ptr,
            offset: 0.0,
        };
    }

    pub fn sync(&mut self, start: i16, ptr: i16) {
        if self.initialized {
            let pan = start.wrapping_sub(self.camera.target);
            let step = ptr.wrapping_sub(self.pointer.target);
            if pan != 0 || step != 0 {
                self.moving_together = pan == step;
                let camera_jumped = self.camera.move_to(start);
                let pointer_jumped = self.pointer.move_to(ptr);
                if self.moving_together && (camera_jumped || pointer_jumped) {
                    self.snap(start, ptr);
                }
            }
        } else {
            self.snap(start, ptr);
        }
    }

    pub fn tick(&mut self, seconds: f64) {
        let dt = seconds.max(0.0) as f32;
        self.camera.advance((-10.0 * dt).exp());
        self.pointer.advance((-26.0 * dt).exp());
        if self.moving_together {
            // Keep the caret in view even when each frame executes many pointer steps.
            self.camera.offset = self
                .camera
                .offset
                .clamp(self.pointer.offset - 2.0, self.pointer.offset + 2.0);
        }
    }

    pub fn active(&self) -> bool {
        self.camera.offset != 0.0 || self.pointer.offset != 0.0
    }

    pub fn view(&self) -> TapeView {
        let whole = self.camera.offset.floor();
        let distance = self.pointer.target.wrapping_sub(self.camera.target);
        TapeView {
            first: self.camera.target.wrapping_add(whole as i16),
            fraction: self.camera.offset - whole,
            caret_slot: f32::from(distance) + self.pointer.offset - self.camera.offset,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 0.0001, "{a} ≠ {b}");
    }

    #[test]
    fn follow_step_moves_caret_ahead_of_strip_then_stops() {
        let mut motion = TapeMotion::default();
        motion.sync(-5, 0);
        motion.sync(-4, 1);
        close(motion.view().caret_slot, 5.0);
        motion.tick(0.035);
        let view = motion.view();
        assert_eq!(view.first, -5);
        assert!(view.fraction > 0.0 && view.fraction < 1.0);
        assert!(view.caret_slot > 5.2 && view.caret_slot < 6.0);
        for _ in 0..60 {
            motion.tick(1.0 / 60.0);
        }
        assert!(!motion.active());
        assert_eq!(motion.view().first, -4);
        close(motion.view().caret_slot, 5.0);
    }

    #[test]
    fn crossing_the_signed_boundary_is_one_step_in_both_directions() {
        let mut motion = TapeMotion::default();
        for (start, delta) in [(i16::MAX, 1), (i16::MIN, -1)] {
            motion.snap(start, start.wrapping_add(5));
            let next = start.wrapping_add(delta);
            motion.sync(next, next.wrapping_add(5));
            assert!(motion.active());
            assert_eq!(motion.view().first, start);
            close(motion.view().caret_slot, 5.0);
            motion.tick(1.0);
            assert_eq!(motion.view().first, next);
            close(motion.view().caret_slot, 5.0);
        }
        motion.snap(i16::MAX - 5, i16::MAX);
        motion.sync(i16::MAX - 5, i16::MIN);
        close(motion.view().caret_slot, 5.0);
        motion.tick(1.0);
        close(motion.view().caret_slot, 6.0);
    }

    #[test]
    fn paging_and_returning_mid_slide_preserve_current_positions() {
        let mut motion = TapeMotion::default();
        motion.sync(-4, 0);
        motion.sync(4, 0);
        motion.tick(0.03);
        let halfway = motion.view();
        assert!((-4..4).contains(&halfway.first));
        close(
            halfway.first as f32 + halfway.fraction + halfway.caret_slot,
            0.0,
        );
        motion.sync(-3, 1);
        let back = motion.view();
        assert_eq!(back.first, halfway.first);
        close(back.fraction, halfway.fraction);
        close(back.caret_slot, halfway.caret_slot);
        motion.tick(1.1);
        assert_eq!(motion.view().first, -3);
        close(motion.view().caret_slot, 4.0);
        assert!(!motion.active());
    }

    #[test]
    fn large_jumps_and_explicit_resets_settle_immediately() {
        let mut motion = TapeMotion::default();
        motion.sync(0, 5);
        motion.sync(2_000, 2_005);
        assert!(!motion.active());
        assert_eq!(motion.view().first, 2_000);
        close(motion.view().caret_slot, 5.0);
        motion.sync(2_001, 2_006);
        assert!(motion.active());
        motion.snap(-6, 0);
        assert!(!motion.active());
        assert_eq!(motion.view().first, -6);
        close(motion.view().caret_slot, 6.0);
    }

    #[test]
    fn fast_follow_keeps_the_caret_on_the_narrowest_strip() {
        let mut motion = TapeMotion::default();
        let mut ptr = i16::MAX - 30;
        motion.sync(ptr.wrapping_sub(3), ptr);
        for delta in [7, 7, 7, 18, 30, -10, -20, -8, -8, -8, -8, 2_500] {
            ptr = ptr.wrapping_add(delta);
            motion.sync(ptr.wrapping_sub(3), ptr);
            motion.tick(1.0 / 60.0);
            assert!((0.0..6.0).contains(&motion.view().caret_slot));
        }
    }
}
