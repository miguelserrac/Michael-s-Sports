//! Cómo corre la CPU: a su ritmo, chupando rueda, con ataques, botellines y esprint.

/// Azar repetible.
#[derive(Clone, Copy, Debug)]
pub struct Rand(pub u64);

impl Rand {
    /// De 0 a 1.
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn span(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

/// Lo que ve de la carrera en este paso.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sight {
    pub speed: f32,
    pub side: f32,
    pub room: f32,
    /// La buena trazada, un poco más adelante.
    pub good: f32,
    pub stamina: f32,
    pub blown: bool,
    pub draft: f32,
    pub slope: f32,
    /// Metros a la meta.
    pub left: f32,
    /// El más cercano que tiene delante, a menos de 9 m y en su camino: metros, lado y velocidad.
    pub ahead: Option<(f32, f32, f32)>,
    /// El próximo botellín: metros y lado.
    pub bottle: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Pilot {
    pub skill: f32,
    /// Por dónde le gusta ir, respecto a la trazada.
    lane: f32,
    /// Lo que le falta para volver a pensar, y el ataque en marcha.
    think: f32,
    attack: f32,
    /// Lado por el que está adelantando.
    pass: f32,
}

impl Pilot {
    pub fn new(skill: f32, rand: &mut Rand) -> Self {
        Self { skill, lane: rand.span(-1.6, 1.6), think: rand.span(0.5, 4.0), attack: 0.0, pass: 0.0 }
    }

    /// Lo fuerte que es, respecto a una persona.
    pub fn strong(&self) -> f32 {
        0.89 + 0.16 * self.skill + 0.10 * self.skill.powi(4)
    }

    /// Empuje que pide y metros a la derecha del eje a los que quiere ir.
    pub fn ride(&mut self, s: &Sight, dt: f32, rand: &mut Rand) -> (f32, f32) {
        self.think -= dt;
        self.attack = (self.attack - dt).max(0.0);
        if self.think <= 0.0 {
            self.think = rand.span(2.0, 5.5);
            self.lane = rand.span(-1.8, 1.8);
            // De vez en cuando, un tirón: los buenos, con más cabeza.
            if s.stamina > 0.75 - 0.2 * self.skill && rand.next() < 0.12 + 0.2 * self.skill {
                self.attack = rand.span(1.5, 2.5 + 2.0 * self.skill);
            }
        }
        let base = 0.76 + 0.27 * self.skill;
        let mut push = base;
        // Cuesta arriba se aprieta un poco; cuesta abajo, a descansar.
        push += (s.slope * 2.0).clamp(-0.35, 0.10);
        if self.attack > 0.0 {
            push = 1.25 + 0.45 * self.skill;
        }
        let sprint = 50.0 + 170.0 * self.skill;
        if s.left < sprint {
            // Lo que queda se reparte hasta la raya.
            let need = s.left / s.speed.max(6.0) * 0.095;
            push = if s.stamina > need { 1.4 + 0.6 * self.skill } else { 1.05 + 0.4 * self.skill };
        } else if s.stamina < 0.22 {
            push = push.min(0.82);
        }
        let mut to = s.good * (0.35 + 0.5 * self.skill) + self.lane;
        if let Some((gap, side, speed)) = s.ahead {
            let faster = s.speed > speed + 0.15 || self.attack > 0.0 || s.left < sprint;
            if faster && gap < 7.0 {
                if self.pass == 0.0 {
                    // Por donde haya más sitio.
                    self.pass = if side > 0.0 { -1.0 } else { 1.0 };
                }
                to = side + self.pass * 1.5;
            } else {
                // A rueda se descansa.
                self.pass = 0.0;
                to = side;
                if s.left > sprint && s.draft > 0.3 && self.skill > 0.3 {
                    push = push.min(base - 0.05);
                }
            }
        } else {
            self.pass = 0.0;
        }
        if let Some((_, side)) = s.bottle.filter(|b| s.stamina < 0.35 + 0.4 * self.skill && b.0 < 26.0 && (b.1 - s.side).abs() < 3.4) {
            to = side;
        }
        (push, to.clamp(-s.room, s.room))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_rests_in_the_slipstream_passes_slow_ones_and_sprints_at_the_end() {
        let mut r = Rand(77);
        let mut p = Pilot { lane: 0.0, think: 99.0, ..Pilot::new(0.8, &mut r) };
        let calm = Sight { speed: 11.0, room: 4.0, stamina: 0.7, left: 900.0, ..Sight::default() };
        let (alone, _) = p.ride(&calm, 0.016, &mut r);
        let (behind, to) = p.ride(&Sight { draft: 0.8, ahead: Some((3.0, 1.0, 11.2)), ..calm }, 0.016, &mut r);
        assert!(behind < alone && (to - 1.0).abs() < 0.01);
        let (_, to) = p.ride(&Sight { ahead: Some((4.0, 1.0, 9.0)), ..calm }, 0.016, &mut r);
        assert!((to - 1.0).abs() > 1.0, "adelanta por un lado");
        assert!(p.ride(&Sight { left: 60.0, ..calm }, 0.016, &mut r).0 > 1.6);
        assert_eq!(p.ride(&Sight { stamina: 0.3, bottle: Some((12.0, -2.0)), ..calm }, 0.016, &mut r).1, -2.0);
    }
}
