// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider.h (DRC_TEST_PROVIDER_REGISTRY). KiCad registers each provider
// from a static object, so the providers run in the link order of pcbnew/CMakeLists.txt; this list keeps that order.

use super::code::DrcCode;
use super::code::DrcCode::*;
use super::provider::Provider;
use super::{
    annular_width, connection_width, connectivity, creepage, diff_pair_coupling, disallow, footprint_checks, hole_size, library_parity, matched_length, misc, schematic_parity, sliver_checker, text_dims, text_mirroring, track_angle,
    track_segment_length, track_width, via_diameter,
};

/// A registered provider: its name, the function, and the codes it reports. `run` is `None` until its stream
/// ports it.
pub struct ProviderEntry {
    pub name: &'static str,
    pub run: Option<Provider>,
    pub codes: &'static [DrcCode],
}

pub const PROVIDERS: &[ProviderEntry] = &[
    ProviderEntry { name: "annular_width", run: Some(annular_width::run), codes: &[AnnularWidth] },
    ProviderEntry { name: "disallow", run: Some(disallow::run), codes: &[AllowedItems, TextOnEdgecuts] },
    ProviderEntry { name: "creepage", run: Some(creepage::run), codes: &[Creepage] },
    ProviderEntry {
        name: "connectivity",
        run: Some(connectivity::run),
        codes: &[DanglingTrack, DanglingVia, TrackOnPostMachinedLayer, TrackNotCenteredOnVia, IsolatedCopper, UnconnectedItems],
    },
    ProviderEntry { name: "connection_width", run: Some(connection_width::run), codes: &[ConnectionWidth] },
    ProviderEntry {
        name: "copper_clearance",
        run: None,
        codes: &[Clearance, HoleClearance, ShortingItems, TracksCrossing, ZonesIntersect],
    },
    ProviderEntry { name: "physical_clearance", run: None, codes: &[Clearance, HoleClearance] },
    ProviderEntry {
        name: "courtyard_clearance",
        run: None,
        codes: &[MalformedCourtyard, MissingCourtyard, NpthInCourtyard, OverlappingFootprints, PthInCourtyard],
    },
    ProviderEntry { name: "edge_clearance", run: None, codes: &[EdgeClearance, SilkEdgeClearance] },
    ProviderEntry {
        name: "footprint_checks",
        run: Some(footprint_checks::run),
        codes: &[FootprintTypeMismatch, PadThWithNoHole, Padstack, PadstackInvalid, ShortingItems, Footprint],
    },
    ProviderEntry { name: "hole_to_hole", run: None, codes: &[DrilledHolesColocated, DrilledHolesTooClose] },
    ProviderEntry { name: "hole_size", run: Some(hole_size::run), codes: &[DrillOutOfRange, MicroviaDrillOutOfRange] },
    ProviderEntry { name: "library_parity", run: Some(library_parity::run), codes: &[LibFootprintIssues, LibFootprintMismatch] },
    ProviderEntry {
        name: "schematic_parity",
        run: Some(schematic_parity::run),
        codes: &[DuplicateFootprint, ExtraFootprint, FootprintFilters, MissingFootprint, NetConflict, SchematicFieldsParity, SchematicParity],
    },
    ProviderEntry {
        name: "misc",
        run: Some(misc::run),
        codes: &[AssertionFailure, DisabledLayerItem, GenericError, GenericWarning, InvalidOutline, MissingTuningProfile, UnresolvedVariable],
    },
    ProviderEntry { name: "text_dims", run: Some(text_dims::run), codes: &[TextHeight, TextThickness] },
    ProviderEntry { name: "track_angle", run: Some(track_angle::run), codes: &[TrackAngle] },
    ProviderEntry { name: "track_width", run: Some(track_width::run), codes: &[TrackWidth] },
    ProviderEntry { name: "track_segment_length", run: Some(track_segment_length::run), codes: &[TrackSegmentLength] },
    ProviderEntry { name: "zone_connections", run: None, codes: &[StarvedThermal] },
    ProviderEntry { name: "via_diameter", run: Some(via_diameter::run), codes: &[ViaDiameter] },
    ProviderEntry { name: "solder_mask", run: None, codes: &[SilkMaskClearance, SoldermaskBridge] },
    ProviderEntry { name: "silk_clearance", run: None, codes: &[SilkClearance, SilkMaskClearance] },
    ProviderEntry { name: "matched_length", run: Some(matched_length::run), codes: &[LengthOutOfRange, SkewOutOfRange, ViaCountOutOfRange] },
    ProviderEntry {
        name: "diff_pair_coupling",
        run: Some(diff_pair_coupling::run),
        codes: &[DiffPairGapOutOfRange, DiffPairUncoupledLengthTooLong, ViaCountOutOfRange],
    },
    ProviderEntry { name: "sliver_checker", run: Some(sliver_checker::run), codes: &[CopperSliver] },
    ProviderEntry { name: "text_mirroring", run: Some(text_mirroring::run), codes: &[MirroredTextOnFrontLayer, NonmirroredTextOnBackLayer] },
];

/// The codes that only ported providers report: the codes whose results a comparison can check.
pub fn ported_codes() -> Vec<DrcCode> {
    let mut codes: Vec<DrcCode> = PROVIDERS.iter().filter(|p| p.run.is_some()).flat_map(|p| p.codes.iter().copied()).collect();
    codes.retain(|code| PROVIDERS.iter().all(|p| p.run.is_some() || !p.codes.contains(code)));
    codes.sort();
    codes.dedup();
    codes
}
