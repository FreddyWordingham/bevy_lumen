/// Describes how frequently a shadow caster is expected to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowMobility {
    /// Persistent world geometry, such as walls and cliffs.
    Static,
    /// Objects that change occasionally, such as doors and trees.
    Stationary,
    /// Frequently moving objects, such as pawns and animals.
    Dynamic,
}
