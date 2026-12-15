//! Inclusive song order and category selectors.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) struct Cycle<T> {
    min: T,
    max: T,
    value: T,
}

impl<T: From<u8>> Default for Cycle<T> {
    fn default() -> Self {
        Self {
            min: T::from(0),
            max: T::from(1),
            value: T::from(0),
        }
    }
}

impl<T: Copy + Ord> Cycle<T> {
    pub(super) fn new(value: T, max: T, min: T) -> Result<Self, &'static str> {
        if min >= max {
            return Err("min must less than max");
        }
        let mut cycle = Self { min, max, value };
        cycle.set(value)?;
        Ok(cycle)
    }

    pub(super) fn set(&mut self, value: T) -> Result<(), &'static str> {
        if value > self.max {
            return Err("value must less or equal than max");
        }
        if value < self.min {
            return Err("value must greater or equal than min");
        }
        self.value = value;
        Ok(())
    }

    pub(super) fn get(self) -> T {
        self.value
    }
}

impl<T: Copy + Into<i32> + TryFrom<i32>> Cycle<T> {
    pub(super) fn shift(&mut self, steps: i32) {
        let min = i64::from(self.min.into());
        let max = i64::from(self.max.into());
        let position = i64::from(self.value.into()) - min + i64::from(steps);
        let next = min + position.rem_euclid(max - min + 1);
        // The result is between two representable endpoints.
        if let Ok(value) = T::try_from(next as i32) {
            self.value = value;
        }
    }
}

impl Cycle<u16> {
    pub(super) fn selector(value: u16, count: usize) -> Self {
        let mut selector = Self::new(0, count as u16 - 1, 0).expect("multiple browser options");
        selector.select(value);
        selector
    }

    pub(super) fn select(&mut self, value: u16) {
        if self.set(value).is_err() {
            self.value = self.min;
        }
    }

    pub(super) fn navigate(&mut self, direction: i32) {
        if direction == 0 {
            self.value = self.min;
        } else {
            self.shift(direction);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_signed_and_unsigned_and_custom_endpoints() {
        assert_eq!(Cycle::<i16>::default(), Cycle::new(0, 1, 0).unwrap());
        assert_eq!(Cycle::<u16>::default(), Cycle::new(0, 1, 0).unwrap());
        let cycle = Cycle::<u16>::new(2, 4, 1).unwrap();
        assert_eq!((cycle.get(), cycle.min, cycle.max), (2, 1, 4));
        for n in -2..=2 {
            assert_eq!(Cycle::<i16>::new(n, 1, -1).is_ok(), (-1..=1).contains(&n));
        }
        assert!(Cycle::new(0, 0, 0).is_err());
        assert!(Cycle::new(0, 0, 1).is_err());
    }

    #[test]
    fn rejected_assignments_keep_the_previous_order() {
        for initial in 0..=2 {
            let mut cycle = Cycle::<u16>::new(initial, 2, 0).unwrap();
            assert_eq!(cycle.get(), initial);
            for n in [2, 0, 1] {
                cycle.set(n).unwrap();
                assert_eq!(cycle.get(), n);
            }
        }
        let mut cycle = Cycle::<u16>::new(1, 2, 1).unwrap();
        assert!(cycle.set(0).is_err());
        assert!(cycle.set(3).is_err());
        assert_eq!(cycle.get(), 1);
    }

    #[test]
    fn both_directions_wrap_including_full_width_endpoints() {
        let mut cycle = Cycle::<u16>::new(0, 2, 0).unwrap();
        for n in [1, 2, 0] {
            cycle.shift(1);
            assert_eq!(cycle.get(), n);
        }
        for n in [2, 1, 0] {
            cycle.shift(-1);
            assert_eq!(cycle.get(), n);
        }
        let mut signed = Cycle::new(i16::MIN, i16::MAX, i16::MIN).unwrap();
        signed.shift(-1);
        assert_eq!(signed.get(), i16::MAX);
        signed.shift(1);
        assert_eq!(signed.get(), i16::MIN);
    }
}
