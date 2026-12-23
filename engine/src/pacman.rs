//! CPacManPickups (libGame.so 2.4.379): all empty in this release.

macro_rules! empty {
    ($($name:ident $orig:ident),*) => { $( change!($name, $orig, None, |a| [], |c| {}); )* };
}
// Init, Update, GeneratePMPickUps, GeneratePMPickUpsForRace, GenerateOnePMPickUp, Render, ClearPMPickUps,
// StartPacManRace, StartPacManRecord, ResetPowerPillsEatenInRace, CleanUpPacManStuff, StartPacManScramble,
// ResetPowerPillsCarriedByPlayer
empty!(G_3d8e08 G_3d8e08_orig, G_3d8e0c G_3d8e0c_orig, G_3d8e10 G_3d8e10_orig, G_3d8e14 G_3d8e14_orig,
    G_3d8e18 G_3d8e18_orig, G_3d8e1c G_3d8e1c_orig, G_3d8e20 G_3d8e20_orig, G_3d8e28 G_3d8e28_orig,
    G_3d8e2c G_3d8e2c_orig, G_3d8e38 G_3d8e38_orig, G_3d8e3c G_3d8e3c_orig, G_3d8e40 G_3d8e40_orig,
    G_3d8e4c G_3d8e4c_orig);
// QueryPowerPillsEatenInRace, QueryPowerPillsCarriedByPlayer
change!(G_3d8e30, G_3d8e30_orig, W0, |a| [], |c| { c.set_w(0, 0) });
change!(G_3d8e44, G_3d8e44_orig, W0, |a| [], |c| { c.set_w(0, 0) });
