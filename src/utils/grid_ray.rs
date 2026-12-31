use bevy::prelude::*;

/// Walk from the origin towards a relative cell displacement.
///
/// The origin is skipped.
/// The destination is included.
///
/// At an exact corner crossing, the visitor also receives the two neighbouring orthogonal cells.
pub(crate) fn traverse(delta: IVec2, mut visit: impl FnMut(IVec2, Option<(IVec2, IVec2)>) -> bool) -> bool {
    let step = delta.signum();
    let d = delta.abs();

    let mut p = IVec2::ZERO;

    while p != delta {
        let x = (2 * p.x.abs() + 1) * d.y;
        let y = (2 * p.y.abs() + 1) * d.x;

        let corner = (x == y).then(|| (p + IVec2::new(step.x, 0), p + IVec2::new(0, step.y)));

        if x <= y {
            p.x += step.x;
        }

        if y <= x {
            p.y += step.y;
        }

        if !visit(p, corner) {
            return false;
        }
    }

    true
}

/// Determine whether a ray reaches its destination.
pub(crate) fn is_visible(origin: IVec2, delta: IVec2, solid: &impl Fn(IVec2) -> bool) -> bool {
    let blocked = |offset| origin.checked_add(offset).is_some_and(solid);

    traverse(delta, |p, corner| {
        !blocked(p) && !corner.is_some_and(|(a, b)| blocked(a) && blocked(b))
    })
}
