//! Un móvil de mentira para las pruebas: habla con el juego por el mismo buzón que los de verdad.

use std::collections::VecDeque;
use std::time::Instant;

use bevy::prelude::*;
use crossbeam_channel::Sender;

use super::outbox::{Mail, outbox};
use super::protocol::ClientMsg;
use super::server::NetEvent;
use super::{Inbox, Link, Os};
use crate::motion::Gesture;

const CONN: u64 = 77;

pub struct Dummy {
    tx: Sender<NetEvent>,
    _mail: Mail,
    /// Con sensores; si no, solo el dedo.
    sensors: bool,
    /// Reloj del móvil, y lo que le queda por hacer: cada mensaje con su hora.
    clock: f64,
    todo: VecDeque<(f64, ClientMsg)>,
    turn: u32,
}

impl Dummy {
    pub fn connect(app: &mut App, sensors: bool) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        app.insert_resource(Inbox(rx));
        let (out, mail) = outbox();
        tx.send(NetEvent::Open { conn: CONN, out, link: Link::default(), from: None }).unwrap();
        let me = Self { tx, _mail: mail, sensors, clock: 100.0, todo: default(), turn: 0 };
        me.send(ClientMsg::Hello { token: "0123456789abcdef0123456789abcdef".into(), hidden: false, os: Os::Android, page: 0 });
        me
    }

    /// Toca una reacción.
    pub fn cheer(&self, id: u8) {
        self.send(ClientMsg::Emote { id });
    }

    /// Centra el mando.
    pub fn center(&self) {
        self.send(ClientMsg::Center);
    }

    /// Muestras hechas a medida, como acabadas de llegar.
    pub fn motion(&self, s: Vec<[f64; 11]>) {
        self.send(ClientMsg::Motion { s });
    }

    fn send(&self, msg: ClientMsg) {
        self.tx.send(NetEvent::Msg { conn: CONN, msg, at: Instant::now() }).unwrap();
    }

    /// Pasa `dt` con el mando de `gesture` en la mano: repite el gesto una y otra vez. `lean`: en vez
    /// de golpear, se inclina a un lado y a otro.
    pub fn live(&mut self, dt: f32, gesture: Gesture, lean: bool) {
        if self.todo.is_empty() {
            self.turn += 1;
            if self.sensors { self.wave(gesture, lean) } else { self.finger(gesture, lean) }
        }
        self.clock += dt as f64;
        let mut batch = vec![];
        while let Some((_, m)) = self.todo.pop_front_if(|m| m.0 <= self.clock) {
            match m {
                ClientMsg::Motion { s } => batch.extend(s),
                other => {
                    if !batch.is_empty() { self.send(ClientMsg::Motion { s: std::mem::take(&mut batch) }) }
                    self.send(other);
                }
            }
        }
        if !batch.is_empty() { self.send(ClientMsg::Motion { s: batch }) }
    }

    /// La traza del gesto, con su botón.
    fn wave(&mut self, gesture: Gesture, lean: bool) {
        let slug = serde_json::to_value(if lean { Gesture::Handlebar } else { gesture }).unwrap();
        let path = format!("{}/tests/traces/sintetica-{}.json", env!("CARGO_MANIFEST_DIR"), slug.as_str().unwrap());
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let samples: Vec<[f64; 11]> = serde_json::from_value(v["samples"].clone()).unwrap();
        let events: Vec<(f64, String, u8)> = serde_json::from_value(v["events"].clone()).unwrap();
        let (first, from) = (samples[0][0], self.clock);
        let mut all: Vec<(f64, ClientMsg)> = samples.into_iter().map(|mut m| {
            m[0] += from - first;
            (m[0], ClientMsg::Motion { s: vec![m] })
        }).collect();
        for (t, what, on) in events {
            all.push((t - first + from, if what == "center" { ClientMsg::Center } else { ClientMsg::Grip { on: on == 1, touch: false } }));
        }
        if gesture == Gesture::Golf {
            all.extend([(from + 0.6, ClientMsg::Grip { on: true, touch: false }), (from + 4.9, ClientMsg::Grip { on: false, touch: false })]);
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.todo = all.into();
    }

    /// Lo mismo con el dedo, como lo manda la web.
    fn finger(&mut self, gesture: Gesture, lean: bool) {
        let side = if self.turn.is_multiple_of(2) { 1.0 } else { -1.0 };
        let from = self.clock;
        let at = |t: f64, m: ClientMsg| (from + t, m);
        let swipe = |x: f32, y: f32, v: f32| ClientMsg::Swipe { x, y, v, c: 0.0 };
        self.todo = match gesture {
            _ if lean => vec![at(0.0, ClientMsg::Stick { x: side, y: 0.0 }), at(0.8, ClientMsg::Stick { x: 0.0, y: 0.0 }), at(0.9, ClientMsg::Center)],
            Gesture::Punch => vec![at(0.3, ClientMsg::Stroke { right: side > 0.0 })],
            Gesture::Golf => vec![
                at(0.8, ClientMsg::Grip { on: true, touch: true }), at(1.2, ClientMsg::Drag { x: 0.0, y: -0.2 }), at(1.5, ClientMsg::Drag { x: 0.0, y: -0.3 }),
                at(1.7, ClientMsg::Grip { on: false, touch: true }), at(1.7, swipe(0.0, -0.3, 1.0)),
            ],
            g if g.releases() => vec![
                at(0.6, ClientMsg::Grip { on: true, touch: true }), at(0.8, ClientMsg::Drag { x: 0.0, y: 0.2 }),
                at(1.0, ClientMsg::Grip { on: false, touch: true }), at(1.0, swipe(0.0, 0.5, 2.4)),
            ],
            // Un solo golpe por lanzamiento: con prisa, siempre sería pronto.
            Gesture::Bat => vec![at(1.1 + 0.17 * (self.turn % 5) as f64, swipe(0.0, 0.5, 2.9))],
            _ => vec![at(0.45, swipe(0.1, 0.4, 2.4))],
        }.into();
    }
}
