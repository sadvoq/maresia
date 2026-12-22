//! Onde um teleporte pousa. Trecho de `mods/cheat-menu/src/teleport.rs` do PengVIn
//! (GPL-3.0-or-later), só com as partes de procurar o chão.

/// Destination ground gets this many ticks to load before settling on water/fallback or dropping.
pub(crate) const LANDING_TICKS: u32 = 120;
/// Wait after collision loads before settling on water alone so bridges/piers register ground.
pub(crate) const WATER_SETTLE_TICKS: u32 = 30;
const LANDING_LIFT: f32 = 1.0;
const WATER_LIFT: f32 = 0.5;

/// Before a waypoint teleport on foot, the ground there gets this long (about a second) to load
/// from afar, so the teleport can go straight onto it.
pub(crate) const SEEK_TICKS: u32 = 60;
/// Ask for the waypoint's collision this often while seeking.
pub(crate) const SEEK_REQUEST_TICKS: u32 = 10;
/// A surface within this of the player's feet needs no second teleport.
const GROUND_CLOSE: f32 = 2.0;
/// The engine's teleport puts the player's root this far above the height it is given.
const TELEPORT_ROOT: f32 = 0.942;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Surface {
    Ground(f32),
    Water(f32),
}

impl Surface {
    /// The surface itself.
    pub(crate) fn height(self) -> f32 {
        let (Self::Ground(z) | Self::Water(z)) = self;
        z
    }

    /// Where something placed on the surface is put.
    pub(crate) fn z(self) -> f32 {
        match self {
            Self::Ground(z) => z + LANDING_LIFT,
            Self::Water(z) => z + WATER_LIFT,
        }
    }
}

/// Picks the highest surface to land on: a bridge/island above water uses ground; open water
/// or submerged seabed uses the water surface.
pub(crate) fn landing_surface(ground: Option<f32>, water: Option<f32>) -> Option<Surface> {
    match (ground, water) {
        (Some(g), Some(w)) if w > g => Some(Surface::Water(w)),
        (Some(g), _) => Some(Surface::Ground(g)),
        (None, Some(w)) => Some(Surface::Water(w)),
        (None, None) => None,
    }
}

/// The surface at a place, looked for over `waited` ticks: `None` while the ground may still load
/// (before `limit`), then the highest of ground and water, `Some(None)` when neither is there.
pub(crate) fn probe_surface(
    ground: Option<f32>,
    water: impl FnOnce() -> Option<f32>,
    waited: u32,
    limit: u32,
) -> Option<Option<Surface>> {
    if ground.is_none() && waited < limit {
        return None;
    }
    Some(landing_surface(ground, water()))
}

/// Heights a waypoint on foot is held at, in turn, while its collision streams in, each with
/// the ticks it is given. The title streams collision around the player, so the hold must be
/// near the ground's own height: low first, then higher and lower in turn.
const HOLDS: [(f32, u32); 7] = [
    (40.0, 84),
    (140.0, 42),
    (8.0, 42),
    (280.0, 36),
    (450.0, 36),
    (650.0, 36),
    (850.0, 36),
];
/// Water alone is trusted as the landing only from this hold on: lower ones may just not have
/// streamed in the ground above the sea level yet.
pub(crate) const WATER_FROM_HOLD: usize = 3;

/// The height of hold `step` over a waypoint whose own height is `waypoint_z`, and its ticks; the
/// waypoint's height, when it has one, is tried first.
pub(crate) fn hold(waypoint_z: f32, step: usize) -> Option<(f32, u32)> {
    let known = waypoint_z.is_finite() && waypoint_z > 1.0;
    match (known, step) {
        (true, 0) => Some((waypoint_z + 30.0, HOLDS[0].1)),
        (true, n) => HOLDS.get(n - 1).copied(),
        (false, n) => HOLDS.get(n).copied(),
    }
}

/// Where a waypoint teleport on foot goes once seeking ended, and whether it must look for the
/// ground again once there. A surface seen from afar, ground or water, is gone to straight.
pub(crate) fn seek_aim(surface: Option<Surface>, waypoint_z: f32) -> (f32, bool) {
    match (surface, hold(waypoint_z, 0)) {
        (Some(surface), _) => (surface.height(), false),
        (_, Some((z, _))) => (z, true),
        (_, None) => (waypoint_aim(waypoint_z), true),
    }
}

/// Whether the player, standing with its root at `root_z` after a teleport, is far enough from
/// the surface found under it to be teleported down onto it.
pub(crate) fn needs_descent(root_z: f32, surface: Surface) -> bool {
    (root_z - TELEPORT_ROOT - surface.height()).abs() > GROUND_CLOSE
}

/// Where teleport aims before ground loads: above the waypoint's own height when present,
/// otherwise high enough to clear roofs.
pub(crate) fn waypoint_aim(z: f32) -> f32 {
    if z.is_finite() && z > 1.0 {
        z + 20.0
    } else {
        300.0
    }
}
