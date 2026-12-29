//! Cuándo se consigue una insignia.

use crate::catalog::{Spec, Test};
use crate::play::Report;

/// ¿La ha ganado con esta partida? `beat`: ha ganado al campeón. `total`: suma de un dato entre
/// todas sus partidas, esta incluida.
pub fn earned(test: &Test, spec: &Spec, r: &Report, beat: bool, total: impl Fn(&str) -> f32) -> bool {
    match *test {
        Test::Mark(v) => r.mark.is_some_and(|m| if spec.mark.lower { m <= v } else { m >= v }),
        Test::Stat(name, v) | Test::Secret(name, v) => r.stats.get(name).is_some_and(|s| *s >= v),
        Test::Total(name, v) => total(name) >= v,
        Test::Champion => beat,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ActivityId;

    #[test]
    fn each_kind_of_badge_has_its_rule() {
        let spec = ActivityId::TenFrames.spec();
        let mut r = Report { mark: Some(200.0), ..Default::default() };
        r.stats.insert("strikes", 4.0);
        let check = |t: Test| earned(&t, spec, &r, false, |_| 50.0);
        assert!(check(Test::Mark(200.0)) && !check(Test::Mark(201.0)));
        assert!(check(Test::Stat("strikes", 4.0)) && !check(Test::Stat("strikes", 5.0)) && !check(Test::Secret("otra", 1.0)));
        assert!(check(Test::Total("strikes", 50.0)) && !check(Test::Total("strikes", 51.0)));
        assert!(!check(Test::Champion) && earned(&Test::Champion, spec, &r, true, |_| 0.0));
    }
}
