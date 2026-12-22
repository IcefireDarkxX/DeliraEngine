#[derive(Debug, Clone, Copy)]
pub struct FixedStep {
    pub dt: f32,
    accumulator: f32,
    max_steps: u32,
}

impl FixedStep {
    pub fn new(dt: f32, max_steps: u32) -> Self {
        Self {
            dt,
            accumulator: 0.0,
            max_steps,
        }
    }

    pub fn advance(&mut self, frame_dt: f32) -> u32 {
        self.accumulator += frame_dt.min(0.25);
        let mut steps = 0;
        while self.accumulator >= self.dt && steps < self.max_steps {
            self.accumulator -= self.dt;
            steps += 1;
        }
        if steps >= self.max_steps {
            self.accumulator = 0.0;
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accumulates_until_step() {
        let mut step = FixedStep::new(1.0 / 60.0, 5);
        assert_eq!(step.advance(1.0 / 120.0), 0);
        assert_eq!(step.advance(1.0 / 120.0), 1);
        assert_eq!(step.advance(1.0 / 60.0), 1);
    }

    #[test]
    fn clamps_spiral_of_death() {
        let mut step = FixedStep::new(1.0 / 60.0, 5);
        assert_eq!(step.advance(10.0), 5);
        assert_eq!(step.advance(1.0 / 120.0), 0);
    }
}
