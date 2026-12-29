//! Movimientos sencillos que se ponen como un componente: parábolas, caídas, giros, vaivenes.

use bevy::prelude::*;

/// Vuela en parábola de un sitio a otro.
#[derive(Component)]
pub struct Toss {
    pub from: Vec3,
    pub to: Vec3,
    pub height: f32,
    pub spin: Vec3,
    pub t: f32,
    pub seconds: f32,
    /// Al llegar, desaparece.
    pub vanish: bool,
}

/// Cae con su peso, rebota y rueda.
#[derive(Component)]
pub struct Debris {
    pub velocity: Vec3,
    pub spin: Vec3,
    /// Altura del suelo; sin suelo, cae hasta perderse.
    pub floor: Option<f32>,
}

/// Gira sin parar sobre un eje: radianes por segundo.
#[derive(Component)]
pub struct Spin(pub Vec3);

/// Se balancea alrededor de su postura.
#[derive(Component)]
pub struct Sway {
    pub base: Quat,
    pub axis: Vec3,
    pub amp: f32,
    pub speed: f32,
    pub phase: f32,
}

/// Flota arriba y abajo.
#[derive(Component)]
pub struct Bob {
    pub base: Vec3,
    pub amp: f32,
    pub speed: f32,
    pub phase: f32,
}

/// Cruza el cielo y vuelve a empezar.
#[derive(Component)]
pub struct Cross {
    pub velocity: Vec3,
    pub limit: f32,
}

fn movers(
    mut commands: Commands,
    time: Res<Time>,
    mut toss: Query<(Entity, &mut Toss, &mut Transform)>,
    mut debris: Query<(&mut Debris, &mut Transform), Without<Toss>>,
    mut spin: Query<(&Spin, &mut Transform), (Without<Toss>, Without<Debris>)>,
    mut sway: Query<(&Sway, &mut Transform), (Without<Toss>, Without<Debris>, Without<Spin>)>,
    mut bob: Query<(&Bob, &mut Transform), (Without<Toss>, Without<Debris>, Without<Spin>, Without<Sway>)>,
    mut cross: Query<(&Cross, &mut Transform), (Without<Toss>, Without<Debris>, Without<Spin>, Without<Sway>, Without<Bob>)>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    for (e, mut m, mut t) in &mut toss {
        m.t += dt;
        let k = (m.t / m.seconds).clamp(0.0, 1.0);
        t.translation = m.from.lerp(m.to, k) + Vec3::Y * m.height * 4.0 * k * (1.0 - k);
        t.rotation = Quat::from_scaled_axis(m.spin * k);
        if k >= 1.0 {
            if m.vanish {
                commands.entity(e).despawn();
            } else {
                commands.entity(e).remove::<Toss>();
            }
        }
    }
    for (mut d, mut t) in &mut debris {
        d.velocity.y -= 13.0 * dt;
        t.translation += d.velocity * dt;
        t.rotate(Quat::from_scaled_axis(d.spin * dt));
        if let Some(y) = d.floor.filter(|y| t.translation.y < *y) {
            t.translation.y = y;
            d.velocity *= Vec3::new(0.6, -0.35, 0.6);
            d.spin *= 0.5;
        }
    }
    for (s, mut t) in &mut spin {
        t.rotate(Quat::from_scaled_axis(s.0 * dt));
    }
    for (s, mut t) in &mut sway {
        t.rotation = s.base * Quat::from_axis_angle(s.axis, s.amp * (now * s.speed + s.phase).sin());
    }
    for (b, mut t) in &mut bob {
        t.translation = b.base + Vec3::Y * b.amp * (now * b.speed + b.phase).sin();
    }
    for (c, mut t) in &mut cross {
        t.translation += c.velocity * dt;
        if t.translation.x.abs() > c.limit {
            t.translation.x = -c.limit * c.velocity.x.signum();
        }
    }
}


/// Cae despacio y vuelve a empezar arriba: nieve, hojas, chispas.
#[derive(Component)]
pub struct Flake {
    pub velocity: Vec3,
    pub low: f32,
    pub high: f32,
}

/// Late como una llama.
#[derive(Component)]
pub struct Flicker(pub Vec3, pub f32);

fn ambience(time: Res<Time>, mut flakes: Query<(&Flake, &mut Transform)>, mut flames: Query<(&Flicker, &mut Transform), Without<Flake>>) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    for (f, mut t) in &mut flakes {
        t.translation += f.velocity * dt;
        t.translation.x += 0.35 * (now * 0.9 + t.translation.z * 3.0).sin() * dt;
        if t.translation.y < f.low {
            t.translation.y = f.high;
        } else if t.translation.y > f.high {
            t.translation.y = f.low;
        }
    }
    for (f, mut t) in &mut flames {
        let k = (now * 9.0 + f.1).sin() * 0.12 + (now * 23.0 + f.1 * 2.0).sin() * 0.06;
        t.scale = f.0 * Vec3::new(1.0 - k * 0.5, 1.0 + k, 1.0 - k * 0.5);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (movers, ambience));
}
