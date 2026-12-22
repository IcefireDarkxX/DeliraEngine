#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Antialiasing {
    Off,
    Msaa2,
    Msaa4,
    Msaa8,
}

impl Default for Antialiasing {
    fn default() -> Self {
        Antialiasing::Msaa4
    }
}

impl Antialiasing {
    pub const ALL: [Antialiasing; 4] = [
        Antialiasing::Off,
        Antialiasing::Msaa2,
        Antialiasing::Msaa4,
        Antialiasing::Msaa8,
    ];

    pub fn samples(self) -> u32 {
        match self {
            Antialiasing::Off => 1,
            Antialiasing::Msaa2 => 2,
            Antialiasing::Msaa4 => 4,
            Antialiasing::Msaa8 => 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Antialiasing::Off => "off",
            Antialiasing::Msaa2 => "msaa2",
            Antialiasing::Msaa4 => "msaa4",
            Antialiasing::Msaa8 => "msaa8",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_scale_with_quality() {
        let samples: Vec<u32> = Antialiasing::ALL.iter().map(|a| a.samples()).collect();
        assert_eq!(samples, vec![1, 2, 4, 8]);
        for pair in Antialiasing::ALL.windows(2) {
            assert!(pair[0].samples() < pair[1].samples());
        }
    }

    #[test]
    fn name_roundtrip_and_default() {
        for aa in Antialiasing::ALL {
            assert_eq!(Antialiasing::from_name(aa.name()), Some(aa));
        }
        assert_eq!(Antialiasing::from_name("fxaa"), None);
        assert_eq!(Antialiasing::default(), Antialiasing::Msaa4);
    }
}
