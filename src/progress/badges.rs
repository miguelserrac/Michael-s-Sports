//! Cuándo se consigue una insignia.

use crate::catalog::{Spec, Test};
use crate::play::Report;

/// ¿La ha ganado con esta partida? `mark`: la suya, si cuenta. `beat`: ha ganado al campeón. `total`: suma de un dato entre
/// todas sus partidas, esta incluida.
pub fn earned(test: &Test, spec: &Spec, mark: Option<f32>, r: &Report, beat: bool, total: impl Fn(&str) -> f32) -> bool {
    match *test {
        Test::Mark(v) => mark.is_some_and(|m| if spec.mark.lower { m <= v } else { m >= v }),
        Test::Stat(name, v) | Test::Secret(name, v) => r.stats.get(name).is_some_and(|s| *s >= v),
        Test::Total(name, v) => total(name) >= v,
        Test::Champion => beat,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{ActivityId, Sport};
    use std::collections::HashSet;

    #[test]
    fn each_kind_of_badge_has_its_rule() {
        let spec = ActivityId::TenFrames.spec();
        let mut r = Report { mark: Some(200.0), ..Default::default() };
        r.stats.insert("strikes", 4.0);
        let check = |t: Test| earned(&t, spec, r.mark, &r, false, |_| 50.0);
        assert!(check(Test::Mark(200.0)) && !check(Test::Mark(201.0)));
        assert!(check(Test::Stat("strikes", 4.0)) && !check(Test::Stat("strikes", 5.0)) && !check(Test::Secret("otra", 1.0)));
        assert!(check(Test::Total("strikes", 50.0)) && !check(Test::Total("strikes", 51.0)));
        assert!(!check(Test::Champion) && earned(&Test::Champion, spec, r.mark, &r, true, |_| 0.0));
    }

    /// `TableTennis` vive en `table_tennis`.
    fn folder(s: Sport) -> String {
        let mut out = String::new();
        for c in format!("{s:?}").chars() {
            if c.is_uppercase() && !out.is_empty() {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        }
        out
    }

    /// Lo que un deporte apunta de verdad: los nombres que pasa a `Court::stat` y `Court::best`,
    /// leídos de su código sin las pruebas.
    fn fed_by(dir: &str) -> HashSet<String> {
        let mut out = HashSet::new();
        for f in std::fs::read_dir(format!("{}/src/sports/{dir}", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let path = f.unwrap().path();
            if path.is_dir() || path.file_name().is_some_and(|n| n == "trial.rs") {
                continue;
            }
            let all = std::fs::read_to_string(&path).unwrap();
            let code = all.split("mod tests {").next().unwrap();
            for call in code.split(".stat(").skip(1).chain(code.split(".best(").skip(1)) {
                // El nombre va detrás de la primera coma, antes de que acabe la orden.
                let line = call.split(';').next().unwrap();
                out.extend(line.split('"').skip(1).step_by(2).map(String::from));
            }
        }
        out
    }

    /// Ninguna insignia de una actividad lista se queda sin quien la alimente.
    #[test]
    fn every_badge_is_fed_by_its_sport() {
        let mut lost = vec![];
        for id in ActivityId::ALL.into_iter().filter(|a| a.spec().ready) {
            let mut fed = fed_by(&folder(id.sport()));
            // El disco se juega con el recorrido del golf, que es quien apunta los hoyos.
            if id.sport() == Sport::Disc {
                fed.extend(fed_by("golf"));
            }
            for b in &id.spec().badges {
                if let Test::Stat(name, _) | Test::Secret(name, _) | Test::Total(name, _) = b.test && !fed.contains(name) {
                    lost.push(format!("{id:?}: «{}» pide `{name}`", b.title));
                }
            }
        }
        assert!(lost.is_empty(), "insignias que nadie alimenta:\n{}", lost.join("\n"));
    }

    /// Todas se ganan justo al llegar a lo que piden, ni antes ni nunca.
    #[test]
    fn every_badge_can_be_earned() {
        let mut n = 0;
        for id in ActivityId::ALL {
            let spec = id.spec();
            for b in &spec.badges {
                n += 1;
                let (mut yes, mut no) = (Report::default(), Report::default());
                let mut sum = (0.0, 0.0);
                match b.test {
                    Test::Mark(v) => (yes.mark, no.mark) = (Some(v), Some(if spec.mark.lower { v + 1.0 } else { v - 1.0 })),
                    Test::Stat(name, v) | Test::Secret(name, v) => {
                        assert!(v > 0.0, "{}: sale gratis", b.title);
                        yes.stats.insert(name, v);
                        no.stats.insert(name, v - 0.5);
                    }
                    Test::Total(_, v) => sum = (v, v - 1.0),
                    Test::Champion => {}
                }
                assert!(earned(&b.test, spec, yes.mark, &yes, true, |_| sum.0) && !earned(&b.test, spec, no.mark, &no, false, |_| sum.1), "{}", b.title);
            }
        }
        assert_eq!(n, 120);
    }
}
