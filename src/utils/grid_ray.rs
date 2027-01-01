use bevy::prelude::*;

/// Visit each cell along a ray, skipping the origin and including the destination.
///
/// At an exact corner crossing, the visitor also receives the two neighbouring orthogonal cells.
pub(crate) fn traverse(displacement: IVec2, mut visit: impl FnMut(IVec2, Option<(IVec2, IVec2)>) -> bool) -> bool {
    let step = displacement.signum();
    let extent = displacement.abs();
    let mut offset = IVec2::ZERO;

    while offset != displacement {
        // Cross-multiply the distances to the next grid lines to avoid division and preserve exact ties.
        let vertical_crossing = (2 * offset.x.abs() + 1) * extent.y;
        let horizontal_crossing = (2 * offset.y.abs() + 1) * extent.x;
        let corner_neighbours = (vertical_crossing == horizontal_crossing)
            .then(|| (offset + IVec2::new(step.x, 0), offset + IVec2::new(0, step.y)));

        if vertical_crossing <= horizontal_crossing {
            offset.x += step.x;
        }
        if horizontal_crossing <= vertical_crossing {
            offset.y += step.y;
        }

        if !visit(offset, corner_neighbours) {
            return false;
        }
    }

    true
}

/// Determine whether a ray reaches its destination.
pub(crate) fn is_visible(origin: IVec2, displacement: IVec2, is_solid: &impl Fn(IVec2) -> bool) -> bool {
    let is_blocked = |offset| origin.checked_add(offset).is_some_and(is_solid);

    // A ray can pass through a corner if either neighbouring cell is open.
    traverse(displacement, |offset, corner_neighbours| {
        !is_blocked(offset)
            && !corner_neighbours.is_some_and(|(horizontal, vertical)| is_blocked(horizontal) && is_blocked(vertical))
    })
}
