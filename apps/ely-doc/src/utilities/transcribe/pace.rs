use std::{io, time::Duration};

#[derive(Clone, Copy)]
pub(super) struct Pace { min: u32, max: u32 }

impl Pace {
    pub(super) fn read(min: &str, max: Option<&str>) -> io::Result<Self> {
        let parse = |s: &str| -> io::Result<u32> {
            let n = s.trim().parse().map_err(io::Error::other)?;
            if !(1..=3000).contains(&n) { return Err(io::Error::other("invalid transcription speed")); }
            Ok(n)
        };
        let min = parse(min)?;
        let max = max.map(parse).transpose()?.unwrap_or(min);
        if min > max { return Err(io::Error::other("transcription minimum exceeds maximum")); }
        Ok(Self { min, max })
    }

    pub(super) fn rate(self, position: usize) -> u32 {
        let step = position % 40;
        let step = if step <= 20 { step } else { 40 - step } as u32;
        self.min + (self.max - self.min) * step / 20
    }

    pub(super) fn interval(self, position: usize) -> Duration {
        Duration::from_secs_f64(60.0 / f64::from(self.rate(position)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_and_variable_speeds_preserve_bounds_and_endpoints() {
        let fixed = Pace::read(" 240 ", None).unwrap();
        let range = Pace::read("60", Some("3000")).unwrap();
        for n in 0..160 {
            assert_eq!(fixed.interval(n), Duration::from_millis(250));
            assert!((60..=3000).contains(&range.rate(n)));
        }
        assert_eq!(range.rate(0), 60);
        assert_eq!(range.rate(20), 3000);
        assert_eq!(range.rate(40), 60);
        for (a,b) in [("0","3"),("3001","3001"),("2","1"),("1","x"),("-1","20"),("1.5","2")] {
            assert!(Pace::read(a,Some(b)).is_err());
        }
    }
}
