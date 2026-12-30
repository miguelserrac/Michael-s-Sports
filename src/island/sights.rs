//! Los 80 rincones con nombre de Isla Brisa. El vuelo los apunta al pasar cerca; cada uno tiene
//! algo que ver, y algunos solo salen de día, al atardecer o de noche.

use bevy::prelude::*;

use super::life::{Afloat, Circles, Shown};
use super::pieces::*;
use super::relief::height;
use super::build;
use crate::geo::Geo;
use crate::kit::Kit;
use crate::state::Daytime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Always,
    Day,
    Dusk,
    Night,
}

impl When {
    pub fn at(self, t: Daytime) -> bool {
        match self {
            When::Always => true,
            When::Day => t == Daytime::Day,
            When::Dusk => t == Daytime::Sunset,
            When::Night => t == Daytime::Night,
        }
    }
}

/// Qué se pone en el sitio.
enum Piece {
    /// Ya está: es parte del paisaje o de los edificios.
    There,
    /// Pieza quieta, con su giro y su escala.
    Set(fn() -> Geo, f32, f32),
    /// Pieza que flota en la bahía.
    Float(fn() -> Geo, f32, f32),
    /// Pieza que da vueltas: radio, metros por segundo.
    Ring(fn() -> Geo, f32, f32),
    /// Varias cosas a la vez, en coordenadas del sitio.
    Scene(fn(&mut Kit) -> Vec<Entity>),
}

pub struct Sight {
    pub name: &'static str,
    /// Lo que se cuenta al descubrirlo.
    pub line: &'static str,
    /// Centro en la isla: x, metros sobre el suelo o el agua, z.
    spot: [f32; 3],
    /// A cuántos metros se da por visto.
    pub radius: f32,
    pub when: When,
    piece: Piece,
    /// Radio de suelo que ocupa: ahí no crece nada.
    clear: f32,
}

impl Sight {
    /// Centro del rincón, en coordenadas de la isla.
    pub fn at(&self) -> Vec3 {
        let [x, up, z] = self.spot;
        Vec3::new(x, height(x, z).max(0.0) + up, z)
    }

    /// Lo mismo, a ras de suelo o de agua.
    fn foot(&self) -> Vec3 {
        self.at() - Vec3::Y * self.spot[1]
    }

}

#[allow(clippy::too_many_arguments)]
const fn s(name: &'static str, line: &'static str, spot: [f32; 3], radius: f32, when: When, clear: f32, piece: Piece) -> Sight {
    Sight { name, line, spot, radius, when, piece, clear }
}

use Piece::*;
use When::*;

pub static SIGHTS: [Sight; 80] = [
    // Volcán, cascada y bosque.
    s("Cráter de Brisa", "Lleva tres mil años de siesta. No hagas ruido.", [-60.0, 4.0, -440.0], 45.0, Always, 0.0, There),
    s("Fumarola Resfriada", "El volcán no está enfadado: estornuda.", [-23.0, 5.0, -409.0], 24.0, Always, 4.0, Scene(fumarole)),
    s("Mirador del Cráter", "Un catalejo, un banco y toda la isla debajo.", [-112.0, 2.0, -452.0], 22.0, Always, 4.0, Set(telescope, 0.6, 1.0)),
    s("Cascada Cola de Cometa", "Sesenta metros de agua con mucha prisa.", [2.0, 30.0, -281.0], 30.0, Always, 0.0, There),
    s("Arcoíris Fijo", "Vive en la cascada y no paga alquiler.", [24.0, 22.0, -250.0], 24.0, Day, 0.0, Scene(rainbow)),
    s("Dragón de Roca", "Dicen que se durmió esperando el autobús.", [118.0, 3.0, -330.0], 24.0, Always, 9.0, Set(dragon, -0.5, 1.0)),
    s("Árbol Abuelo", "El único de la isla que recuerda el diluvio.", [-172.0, 9.0, -205.0], 26.0, Always, 9.0, Set(elder_tree, 0.0, 1.0)),
    s("Cabaña de las Alturas", "Prohibida la entrada a los mayores de cien.", [172.0, 7.0, -300.0], 22.0, Always, 5.0, Set(tree_house, 2.6, 1.0)),
    s("Corro de Piedras", "Doce piedras jugando al corro desde hace siglos.", [-250.0, 2.0, -270.0], 24.0, Always, 9.0, Set(stone_ring, 0.0, 1.0)),
    s("Cueva de las Luciérnagas", "Por la noche se encienden y se cuentan el día.", [-225.0, 3.0, -382.0], 24.0, Night, 8.0, Scene(firefly_cave)),
    s("Campamento Marmota", "Fuego, nubes de azúcar y una guitarra desafinada.", [100.0, 2.0, -212.0], 24.0, Night, 7.0, Scene(camp)),
    s("Oso Dormilón", "Hiberna en verano, por llevar la contraria.", [-327.0, 2.0, -320.0], 22.0, Always, 5.0, Set(sleepy_bear, 0.9, 1.0)),
    s("Setas Gigantes", "No se comen: se usan de paraguas.", [240.0, 3.0, -238.0], 22.0, Always, 6.0, Set(mushrooms, 0.0, 1.0)),
    s("Termas de Vapor", "El único charco de la isla con lista de espera.", [-106.0, 2.0, -267.0], 22.0, Always, 7.0, Scene(hot_spring)),
    s("Puente de los Patos", "Los coches pasan por arriba; la familia, por debajo.", [17.0, 2.0, -113.0], 24.0, Always, 0.0, Scene(ducks)),
    s("Presa del Castor", "Obra sin licencia, pero muy bien rematada.", [213.0, 1.5, -206.0], 20.0, Always, 0.0, Set(beaver_dam, 0.9, 1.0)),
    s("Observatorio Ojo de Búho", "De día duerme. De noche no parpadea.", [270.0, 8.0, -330.0], 26.0, Always, 9.0, Set(observatory, 0.4, 1.0)),
    s("Luces Raras", "Los de la isla juran que solo es un farolero volador.", [-60.0, 100.0, -400.0], 40.0, Night, 0.0, Ring(saucer, 26.0, 9.0)),
    // Terrazas del oeste.
    s("Molino Mareado", "Lleva cien años girando y aún no vomita.", [-352.0, 8.0, -26.0], 26.0, Always, 6.0, Scene(windmill)),
    s("Pelota Colosal", "Alguien perdió la cabeza y también la pelota.", [-634.0, 3.0, -80.0], 22.0, Always, 5.0, Set(giant_ball, 0.0, 1.0)),
    s("Carrito Perdido", "Salió a por la bola en 1987.", [-500.0, 1.5, 239.0], 20.0, Always, 3.0, Set(golf_cart, 2.2, 1.0)),
    s("Gnomo de los Hoyos", "Cambia las banderas de sitio cuando no miras.", [-625.0, 2.0, 162.0], 20.0, Always, 3.0, Set(gnome, 1.2, 1.0)),
    s("Ciudad Topo", "Catorce chimeneas y ni una ventana.", [-422.0, 1.0, -118.0], 20.0, Always, 6.0, Set(mole_town, 0.0, 1.0)),
    s("Espantapájaros Simpático", "Los cuervos vienen a verlo a propósito.", [-346.0, 2.0, 247.0], 22.0, Always, 9.0, Set(scarecrow, 0.8, 1.0)),
    s("Colmenas del Risco", "Zumban en do mayor.", [-600.0, 2.0, -290.0], 22.0, Always, 5.0, Set(hives, 0.3, 1.0)),
    s("Cesta del Último Disco", "Si la rodeas tres veces, no pasa nada.", [-478.0, 1.5, -242.0], 22.0, Always, 0.0, There),
    s("Silla del Gigante", "Se levantó a por agua y no ha vuelto.", [-560.0, 5.0, -350.0], 24.0, Always, 7.0, Set(giant_chair, 0.4, 1.0)),
    s("Acantilado Milhojas", "Una capa por cada mil años. Sabe a piedra.", [-662.0, -8.0, -90.0], 30.0, Always, 0.0, There),
    // Pueblo y paseo.
    s("Reloj de la Plaza", "Da las horas cuando le apetece.", [-163.0, 9.0, -43.0], 24.0, Always, 4.0, Set(clock_tower, -0.68, 1.0)),
    s("Mercadillo de Brisa", "Todo a un euro, menos lo que cuesta dos.", [-214.0, 2.0, -24.0], 20.0, Always, 6.0, Set(market, -0.9, 1.0)),
    s("Pozo de los Deseos", "Acepta monedas, no devuelve cambio.", [-157.0, 2.0, -72.0], 18.0, Always, 3.0, Set(well, -0.6, 1.0)),
    s("Huerto de los Tomates", "Se ruega no mirarlos fijamente: se ponen rojos.", [-201.0, 1.5, -66.0], 18.0, Always, 6.0, Set(vegetable_patch, -0.7, 1.0)),
    s("Fuente de las Olas", "Tres pisos de agua y ninguno alquilado.", [-19.0, 3.0, -89.0], 20.0, Always, 5.0, Scene(fountain)),
    s("Embarcadero Viejo", "Cruje, pero con cariño.", [-103.0, 4.0, 22.0], 24.0, Always, 0.0, There),
    s("Heladería Polo Sur", "Treinta sabores, y uno de ellos es sorpresa.", [-118.0, 2.0, -51.0], 18.0, Always, 4.0, Set(ice_cream_stand, -0.45, 1.0)),
    s("Chiringuito La Medusa", "El zumo pica un poco. Avisados estáis.", [152.0, 2.0, -31.0], 18.0, Always, 4.0, Set(beach_bar, 0.6, 1.0)),
    s("Templete de Música", "Aforo: ocho músicos o un tubista.", [180.0, 4.0, -4.0], 20.0, Always, 5.0, Set(bandstand, 0.7, 1.0)),
    s("Farolillos del Puerto", "Cada uno lleva un secreto escrito dentro.", [-60.0, 6.0, 60.0], 34.0, Night, 0.0, Scene(lanterns)),
    // La bahía.
    s("Pato Hinchable", "Se escapó de una bañera enorme.", [70.0, 4.0, 90.0], 26.0, Always, 0.0, Float(duck, 0.5, 1.0)),
    s("Sirena de la Boya", "Canta fatal, pero con mucho sentimiento.", [-88.0, 2.5, 150.0], 22.0, Always, 0.0, Set(mermaid, 0.4, 1.0)),
    s("Periscopio Curioso", "Te mira. Tú lo miras. Nadie habla.", [40.0, 1.5, 200.0], 22.0, Always, 0.0, Float(periscope, 0.0, 1.0)),
    s("Boya Campanera", "Toca a la hora de comer. Siempre es la hora de comer.", [-30.0, 2.5, 262.0], 22.0, Always, 0.0, Float(bell_buoy, 0.0, 1.0)),
    s("Medusas de Luz", "El alumbrado público de los peces.", [110.0, 1.0, 250.0], 28.0, Night, 0.0, Scene(jellyfish)),
    s("Serpiente de la Bahía", "Tres jorobas, dos ojos y cero ganas de fotos.", [-40.0, 2.5, 340.0], 28.0, Dusk, 0.0, Float(serpent, 0.6, 1.0)),
    s("Islote de Toallas", "Quien llega primero elige sitio.", [241.0, 1.5, 253.0], 22.0, Always, 7.0, Set(beach_day, -1.4, 1.0)),
    s("Castillo de Arena", "Tres torres, un foso y cero hipoteca.", [226.0, 2.5, 325.0], 22.0, Always, 6.0, Set(sand_castle, -1.2, 1.0)),
    s("Puesto del Socorrista", "Vigila las olas para que no se cuelen.", [-262.0, 3.0, 160.0], 20.0, Always, 4.0, Set(lifeguard, 1.57, 1.0)),
    s("Tablas Clavadas", "El bosque más surfero del mundo.", [-254.0, 2.0, 232.0], 20.0, Always, 5.0, Set(surfboards, 1.4, 1.0)),
    s("Hoguera de la Playa", "Se apaga sola cuando se acaban los chistes.", [240.0, 1.5, 173.0], 24.0, Night, 5.0, Scene(bonfire)),
    // Puente, ruinas.
    s("Torre Coral", "El pilar del oeste. Presume de vistas.", [-78.0, 40.0, 473.0], 22.0, Always, 0.0, There),
    s("Torre Coral Gemela", "El pilar del este. Dice que las suyas son mejores.", [78.0, 40.0, 473.0], 22.0, Always, 0.0, There),
    s("Ojo del Puente", "Pasar por debajo da suerte. Por encima, viento.", [0.0, 6.0, 473.0], 20.0, Always, 0.0, There),
    s("Corro de los Duelos", "Aquí se discutía con espada y buenos modales.", [-158.0, 4.0, 330.0], 24.0, Always, 0.0, There),
    s("Templo de la Brisa", "Consagrado a la diosa de los ventiladores.", [-232.0, 5.0, 402.0], 24.0, Always, 8.0, Set(temple, 0.6, 1.0)),
    s("Arco del Viento", "Si silba, viene poniente. Si tose, levante.", [-330.0, 5.0, 372.0], 22.0, Always, 6.0, Set(arch, 1.02, 1.0)),
    s("Cabezón Risueño", "Lleva siglos aguantándose la risa.", [-214.0, 4.0, 448.0], 22.0, Always, 5.0, Set(stone_head, 0.9, 1.0)),
    s("Reloj de Sol", "Muy puntual, salvo de noche.", [-352.0, 1.5, 428.0], 20.0, Always, 5.0, Set(sundial, 0.0, 1.0)),
    s("Teatro de las Lagartijas", "Función diaria. Público muy quieto.", [-392.0, 2.0, 392.0], 24.0, Always, 9.0, Set(amphitheatre, -0.6, 1.0)),
    // Polideportivo y este.
    s("Coloso del Disco", "Lleva dos mil años a punto de lanzar.", [420.0, 6.0, 150.0], 24.0, Always, 4.0, Set(colossus, -0.8, 1.0)),
    s("Parque de los Columpios", "El tobogán quema a las tres de la tarde.", [262.0, 2.5, -16.0], 20.0, Always, 7.0, Set(playground, 0.5, 1.0)),
    s("Nido de las Cigüeñas", "Alquiler de temporada, con vistas al diamante.", [400.0, 9.0, -20.0], 22.0, Always, 3.0, Set(stork_nest, 0.0, 1.0)),
    s("Globo Remolón", "Prometió bajar para la cena.", [330.0, 70.0, -130.0], 34.0, Day, 0.0, Ring(balloon, 34.0, 2.2)),
    s("Cometas al Viento", "El cielo, tendido a secar.", [560.0, 26.0, 250.0], 30.0, Day, 0.0, Scene(kites)),
    s("Furgoneta de Verano", "Se quedó sin gasolina en el mejor sitio.", [560.0, 1.5, -20.0], 20.0, Always, 4.0, Set(camper, 0.3, 1.0)),
    s("Faro de la Punta Este", "Guiña el ojo a todos los barcos.", [672.0, 22.0, 212.0], 28.0, Always, 0.0, There),
    s("Banco del Último Sol", "Reservado para parejas, abuelos y gaviotas.", [700.0, 1.5, 236.0], 20.0, Dusk, 3.0, Set(sunset_bench, -2.2, 1.0)),
    s("Campo de Girasoles", "Miran al sol. De noche, al faro.", [440.0, 2.0, -150.0], 26.0, Always, 11.0, Set(sunflowers, -1.4, 1.0)),
    s("Charca de los Flamencos", "Solo apoyan una pata para no gastar la otra.", [352.0, 2.0, 262.0], 24.0, Dusk, 9.0, Set(flamingos, 0.0, 1.0)),
    s("Hamaca de la Cala", "Quien se tumba, no vuelve al trabajo.", [622.0, 2.0, -60.0], 22.0, Always, 5.0, Set(hammock, 1.3, 1.0)),
    // Mar abierto e islotes.
    s("Naufragio del Tragón", "Se hundió por exceso de bocadillos.", [452.0, 3.0, -500.0], 28.0, Always, 0.0, Set(shipwreck, 0.9, 1.0)),
    s("Isla del Tesoro Regular", "La equis está. El tesoro, según el día.", [380.0, 4.0, 640.0], 32.0, Always, 8.0, Set(treasure, 0.4, 1.0)),
    s("Isla de Uno", "Una palmera, una silla y ningún vecino.", [-360.0, 4.0, 640.0], 30.0, Always, 6.0, Set(lonely_isle, 0.5, 1.0)),
    s("Los Dos Hermanos", "No se hablan desde la última marea.", [350.0, 18.0, -710.0], 40.0, Always, 0.0, There),
    s("La Muela", "La isla la perdió de pequeña. El ratón no la quiso.", [-724.0, 20.0, -146.0], 38.0, Always, 0.0, There),
    s("Roca de las Focas", "Toman el sol por turnos, y ninguna respeta el suyo.", [700.0, 1.5, -262.0], 28.0, Always, 0.0, Set(seals, 0.6, 1.0)),
    s("Ballena Puntual", "Sale a ver la puesta de sol y a resoplar.", [60.0, 4.0, 690.0], 38.0, Dusk, 0.0, Scene(whale)),
    s("Delfines Saltarines", "Ensayan una coreografía que nadie les pidió.", [220.0, 4.0, 700.0], 36.0, Day, 0.0, Scene(dolphins)),
    s("Barca de Don Anzuelo", "Lleva años contando lo grande que era.", [-560.0, 2.0, 470.0], 26.0, Always, 0.0, Float(fishing_boat, 0.8, 1.0)),
    s("Arco Marino", "La puerta trasera de la isla. Siempre abierta.", [-640.0, 9.0, 420.0], 30.0, Always, 0.0, Set(sea_arch, 0.4, 1.0)),
    s("Nube Oveja", "Se perdió del rebaño y aquí se quedó.", [-300.0, 170.0, 120.0], 46.0, Day, 0.0, Ring(sheep_cloud, 40.0, 1.6)),
];

/// Sitio libre de rincones para algo de radio `r`.
pub(super) fn clear(p: Vec2, r: f32) -> bool {
    SIGHTS.iter().all(|s| s.clear == 0.0 || p.distance(Vec2::new(s.spot[0], s.spot[2])) > s.clear + r)
}

pub(super) fn spawn(kit: &mut Kit, kids: &mut Vec<Entity>) {
    for (i, s) in SIGHTS.iter().enumerate() {
        let foot = s.foot();
        let at = |yaw: f32, size: f32| Transform::from_translation(foot).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(size));
        let mut own = vec![];
        match s.piece {
            There => {}
            Set(f, yaw, size) => {
                let g = f();
                // Lo pequeño deja de verse antes: a 90 veces su tamaño ocupa cuatro pelos.
                let (lo, hi) = g.bounds();
                let far = (90.0 * (hi - lo).max_element()).clamp(170.0, 1200.0);
                build::set(kit, &mut own, "rincón", i, 0.0, far, at(yaw, size), || g);
            }
            Float(f, yaw, size) => {
                let base = at(yaw, size);
                let e = build::set(kit, &mut own, "rincón", i, 0.0, 1200.0, base, f);
                kit.commands.entity(e).insert(Afloat { base, phase: i as f32 });
            }
            Ring(f, r, v) => {
                let e = build::set(kit, &mut own, "rincón", i, 0.0, 2600.0, Transform::from_translation(s.at()), f);
                kit.commands.entity(e).insert(Circles { center: s.at(), r, speed: v / r, phase: i as f32, bob: 1.5, bank: 0.0 });
            }
            Scene(f) => {
                let parts = f(kit);
                let e = kit.root(Transform::from_translation(foot));
                kit.adopt(e, &parts);
                own.push(e);
            }
        }
        if s.when != Always {
            own.iter().for_each(|e| { kit.commands.entity(*e).insert(Shown(s.when)); });
        }
        kids.extend(own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::{relief, river, road};

    #[test]
    fn there_are_eighty_different_places_on_the_map() {
        let names: std::collections::HashSet<_> = SIGHTS.iter().map(|s| s.name).collect();
        assert_eq!(names.len(), 80);
        for (i, s) in SIGHTS.iter().enumerate() {
            let p = s.at();
            assert!(p.x.abs() < relief::HALF && p.z.abs() < relief::HALF, "{} fuera del mapa", s.name);
            assert!(s.name.chars().count() <= 28 && s.line.chars().count() <= 60, "{}: {} letras", s.name, s.line.chars().count());
            assert!((18.0..=50.0).contains(&s.radius), "{}", s.name);
            for o in &SIGHTS[i + 1..] {
                assert!(p.distance(o.at()) > 20.0, "{} y {} están pegados", s.name, o.name);
            }
        }
        for t in Daytime::ALL {
            assert!(SIGHTS.iter().filter(|s| s.when.at(t)).count() >= 65, "a cualquier hora hay mucho que ver");
        }
    }

    /// Lo que cuesta cada pieza: con `--nocapture` se ve la lista.
    #[test]
    fn pieces_are_light() {
        let mut worst = (0, "");
        for s in &SIGHTS {
            if let Set(f, ..) | Float(f, ..) | Ring(f, ..) = s.piece {
                let n = f().triangles();
                println!("{n:6} {}", s.name);
                worst = worst.max((n, s.name));
            }
        }
        assert!(worst.0 < 11_000, "{worst:?}");
    }

    /// Por qué no se puede poner ahí algo de radio `r`.
    fn trouble(p: Vec2, r: f32) -> Option<String> {
        let v = Vec3::new(p.x, 0.0, p.y);
        for (c, what) in [(road(), "carretera"), (river(), "río")] {
            let k = c.at(c.nearest(v).0);
            let gap = k.pos.xz().distance(p) - k.half - r;
            if gap < 0.5 { return Some(format!("{what} a {gap:.1}")) }
        }
        if relief::pads().iter().any(|k| k.outside(p) < r) { return Some("en una explanada".into()) }
        let rim = |k: f32| (0..12).map(move |i| p + Vec2::from_angle(i as f32 * 0.52) * r * k);
        if rim(0.8).any(|q| relief::soil(q.x, q.y).mown > 0.3) { return Some("en una calle de golf".into()) }
        let (lo, hi) = rim(0.7).map(|q| height(q.x, q.y)).fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        if lo < 0.4 { return Some(format!("con los pies en el agua, {lo:.1}")) }
        (hi - lo > 0.55 * r).then(|| format!("en cuesta, de {lo:.1} a {hi:.1}"))
    }

    #[test]
    fn pieces_do_not_block_roads_courts_or_fairways() {
        let mut bad = vec![];
        for s in SIGHTS.iter().filter(|s| s.clear > 0.0) {
            let p = Vec2::new(s.spot[0], s.spot[2]);
            if let Some(why) = trouble(p, s.clear) {
                let better = (1..900).map(|k| p + Vec2::from_angle(k as f32 * 2.4) * 3.2 * (k as f32).sqrt()).find(|q| trouble(*q, s.clear + 0.5).is_none());
                bad.push(format!("{}: {why}; cabe en {better:?}", s.name));
            }
        }
        // Lo que flota, en agua honda.
        for s in SIGHTS.iter().filter(|s| matches!(s.piece, Float(..))) {
            let y = height(s.spot[0], s.spot[2]);
            if y > -1.2 { bad.push(format!("{}: fondo a {y:.1}", s.name)) }
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
}
