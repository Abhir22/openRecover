use openrecover_core::MediaType;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FragmentRegion {
    pub source_offset: u64,
    pub length: u64,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FragmentAnalysis {
    pub media_type: MediaType,
    pub regions: Vec<FragmentRegion>,
    pub missing_regions: Vec<String>,
    pub order_proven: bool,
    pub reconstruction_attempted: bool,
    pub notes: Vec<String>,
}

/// Records fragment evidence without guessing an order. Reconstruction is only
/// permitted when callers provide non-overlapping regions and independently prove
/// their order from filesystem/container metadata.
pub fn analyze(
    media_type: MediaType,
    mut regions: Vec<FragmentRegion>,
    order_proven: bool,
    missing_regions: Vec<String>,
) -> FragmentAnalysis {
    regions.sort_by_key(|region| region.source_offset);
    let non_overlapping = regions.windows(2).all(|pair| {
        pair[0]
            .source_offset
            .checked_add(pair[0].length)
            .is_some_and(|end| end <= pair[1].source_offset)
    });
    let reconstruction_attempted = order_proven && non_overlapping && missing_regions.is_empty();
    let mut notes = Vec::new();
    if !order_proven {
        notes.push("fragment order is not proven; arbitrary concatenation is prohibited".into());
    }
    if !non_overlapping {
        notes.push("fragment regions overlap or overflow".into());
    }
    if !missing_regions.is_empty() {
        notes.push("one or more source regions are missing".into());
    }
    FragmentAnalysis {
        media_type,
        regions,
        missing_regions,
        order_proven,
        reconstruction_attempted,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_unproven_fragment_order() {
        let analysis = analyze(
            MediaType::Jpeg,
            vec![
                FragmentRegion {
                    source_offset: 8192,
                    length: 100,
                    evidence: "entropy fragment".into(),
                },
                FragmentRegion {
                    source_offset: 1024,
                    length: 200,
                    evidence: "SOI and headers".into(),
                },
            ],
            false,
            vec!["unknown middle extent".into()],
        );
        assert!(!analysis.reconstruction_attempted);
        assert_eq!(analysis.regions[0].source_offset, 1024);
    }
    #[test]
    fn permits_only_proven_complete_nonoverlapping_layout() {
        let analysis = analyze(
            MediaType::Mp4,
            vec![
                FragmentRegion {
                    source_offset: 100,
                    length: 20,
                    evidence: "extent 1".into(),
                },
                FragmentRegion {
                    source_offset: 500,
                    length: 40,
                    evidence: "extent 2".into(),
                },
            ],
            true,
            vec![],
        );
        assert!(analysis.reconstruction_attempted);
    }
}
