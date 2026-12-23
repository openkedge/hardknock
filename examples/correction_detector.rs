// SPDX-License-Identifier: Apache-2.0
//! A compiled example only. No registration or execution of observed commands.
use hardknock::reflection::correction::{CorrectionDetector, Detector};

struct PreviewBuild;

impl CorrectionDetector for PreviewBuild {
    fn detect(&self, markers: &[String], failed: &str, corrected: &str) -> Option<Detector> {
        (markers.iter().any(|marker| marker == "Makefile")
            && failed == "make preview"
            && corrected == "make build")
            .then_some(Detector::BuildSystem)
    }
}

fn main() {
    if let Some(candidate) = PreviewBuild.detect(&["Makefile".into()], "make preview", "make build")
    {
        println!("Candidate for review: {}", candidate.advice());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_the_exact_correction() {
        assert!(matches!(
            PreviewBuild.detect(&["Makefile".into()], "make preview", "make build"),
            Some(Detector::BuildSystem)
        ));
    }

    #[test]
    fn abstains_outside_the_observed_pair() {
        for (marker, before, after) in [
            ("Cargo.toml", "make preview", "make build"),
            ("Makefile", "make clean", "make build"),
            ("Makefile", "make preview", "make build && make deploy"),
            ("Makefile", "make preview", "make preview"),
        ] {
            assert!(
                PreviewBuild
                    .detect(&[marker.into()], before, after)
                    .is_none()
            );
        }
    }
}
