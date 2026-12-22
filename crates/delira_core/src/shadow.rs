#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShadowQuality {
    Low,
    Medium,
    High,
    Ultra,
}

impl Default for ShadowQuality {
    fn default() -> Self {
        ShadowQuality::Medium
    }
}

impl ShadowQuality {
    pub const ALL: [ShadowQuality; 4] = [
        ShadowQuality::Low,
        ShadowQuality::Medium,
        ShadowQuality::High,
        ShadowQuality::Ultra,
    ];

    pub fn map_size(self) -> u32 {
        match self {
            ShadowQuality::Low => 512,
            ShadowQuality::Medium => 1024,
            ShadowQuality::High => 2048,
            ShadowQuality::Ultra => 4096,
        }
    }

    pub fn pcf_radius(self) -> f32 {
        match self {
            ShadowQuality::Low => 0.0,
            ShadowQuality::Medium => 1.0,
            ShadowQuality::High => 2.0,
            ShadowQuality::Ultra => 3.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ShadowQuality::Low => "low",
            ShadowQuality::Medium => "medium",
            ShadowQuality::High => "high",
            ShadowQuality::Ultra => "ultra",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_scales_from_worst_to_best() {
        let sizes: Vec<u32> = ShadowQuality::ALL.iter().map(|q| q.map_size()).collect();
        assert_eq!(sizes, vec![512, 1024, 2048, 4096]);
        let radii: Vec<f32> = ShadowQuality::ALL.iter().map(|q| q.pcf_radius()).collect();
        assert_eq!(radii, vec![0.0, 1.0, 2.0, 3.0]);
        for pair in ShadowQuality::ALL.windows(2) {
            assert!(pair[0].map_size() < pair[1].map_size());
            assert!(pair[0].pcf_radius() < pair[1].pcf_radius());
        }
    }

    #[test]
    fn name_roundtrip_and_default() {
        for quality in ShadowQuality::ALL {
            assert_eq!(ShadowQuality::from_name(quality.name()), Some(quality));
        }
        assert_eq!(ShadowQuality::from_name("nightmare"), None);
        assert_eq!(ShadowQuality::default(), ShadowQuality::Medium);
    }
}
