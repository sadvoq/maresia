//! O estúdio, para os poucos veículos sem foto no jogo: cria cada um, enquadra, fotografa e apaga.
//! A câmera segue o que o Wasted Extender do PengVIn faz (GPL-3.0-or-later); a medida dos modelos, o Kerosene (MIT).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use pengvin_mod::vehicles::{VEHICLES, Vehicle};

use crate::data::WEATHERS;
use crate::fotos::Shelf;
use crate::game::{Entity, Game, Out, distance, f, id, joaat, vector};

pub const PHOTO: (usize, usize) = (400, 225);
const FOV: f32 = 35.0;
/// Quanto da altura da tela a foto pega: fica longe do radar e dos avisos.
const CROP: f32 = 0.72;
/// Quanto o veículo vira em relação à câmera.
const TURN: f32 = 0.9;
const MAKE_TIME: f32 = 40.0;
const FIND_TIME: f32 = 2.0;
/// O veículo assenta no chão, congela, e as texturas terminam de chegar.
const STILL_AT: f32 = 0.7;
const SHOOT_AT: f32 = 2.2;
const GRAB_TIME: f32 = 3.0;
const REST: f32 = 0.3;
/// Falhas seguidas antes de desistir.
const MOST_FAILS: u32 = 8;
const CLEAR: usize = 1;

pub fn file(folder: &Path, v: &Vehicle) -> PathBuf {
    folder.join(format!("{}.jpg", v.model))
}

/// Um quadro do jogo: largura, altura e RGBA.
pub type Frame = (u32, u32, Vec<u8>);

enum Step {
    Next,
    Making,
    Finding,
    Posing { car: Entity, still: bool },
    Shooting { car: Entity, seq: u32, tries: u32 },
    Clearing,
}

struct Session {
    queue: VecDeque<&'static Vehicle>,
    total: usize,
    now: Option<&'static Vehicle>,
    step: Step,
    /// Segundos neste passo.
    t: f32,
    me: [f32; 3],
    heading: f32,
    ground: f32,
    hour: u64,
    before: Vec<Entity>,
    /// Onde a câmera fica e a altura para onde olha.
    size: Size,
    done: usize,
    fails: u32,
}

#[derive(Clone, Copy)]
struct Size {
    long: f32,
    tall: f32,
    bottom: f32,
    from: f32,
    ahead: f32,
}

#[derive(Default)]
pub struct Studio {
    /// Onde guardar, e onde ficam as que vêm com o mod.
    folder: PathBuf,
    shipped: PathBuf,
    /// As que já vêm no jogo.
    shelf: Arc<Shelf>,
    session: Option<Session>,
    cam: Option<u32>,
    made: Option<bool>,
    stop: bool,
    seq: u32,
    jobs: Vec<JoinHandle<()>>,
}

impl Drop for Studio {
    fn drop(&mut self) {
        // As threads rodam código deste mod: ele não pode sair da memória antes delas.
        for job in self.jobs.drain(..) {
            let _ = job.join();
        }
    }
}

fn size_of(g: &Game, v: &Vehicle) -> Size {
    let (mut lo, mut hi) = (Out::new(), Out::new());
    g.run(id::MODEL_SIZE, &[v.key, lo.ptr(), hi.ptr()]);
    let read = |o: &Out| {
        let [a, b] = [o.0[0], o.0[1]];
        [a as u32, (a >> 32) as u32, b as u32].map(f32::from_bits)
    };
    let (lo, hi) = (read(&lo), read(&hi));
    let [wide, long, tall] = [0, 1, 2].map(|i| hi[i] - lo[i]);
    let ok = (0.3..60.0).contains(&wide) && (0.5..90.0).contains(&long) && (0.3..30.0).contains(&tall) && (-8.0..0.0).contains(&lo[2]);
    let (wide, long, tall, bottom) = if ok { (wide, long, tall, -lo[2]) } else { (2.2, 5.0, 1.6, 1.0) };
    let half = (FOV.to_radians() * 0.5).tan() * CROP;
    let across = long * TURN.sin() + wide * TURN.cos();
    let from = (across * 0.5 / (half * 16.0 / 9.0)).max(tall * 0.5 / half) * 1.12 + (long * TURN.cos() + wide * TURN.sin()) * 0.5;
    // Perto o bastante para o jogo carregar tudo; você fica invisível, então pode sobrar na frente da câmera.
    let ahead = (from + 3.0).min((long.max(wide) * 0.5 + 6.0).max(20.0));
    Size { long, tall, bottom, from, ahead }
}

impl Studio {
    pub fn new(folder: PathBuf, shipped: PathBuf, shelf: Arc<Shelf>) -> Self {
        let mut studio = Self::default();
        (studio.folder, studio.shipped, studio.shelf) = (folder, shipped, shelf);
        studio
    }

    pub fn on(&self) -> bool {
        self.session.is_some()
    }

    pub fn stop(&mut self) {
        self.stop = true;
    }

    /// Resposta do PengVIn ao pedido de criar o veículo.
    pub fn made(&mut self, ok: bool) {
        self.made = Some(ok);
    }

    /// O jogador sumiu (carregando): a câmera é devolvida quando ele voltar.
    pub fn lost(&mut self) {
        self.session = None;
    }

    pub fn start(&mut self, g: &Game, me: Entity) -> String {
        let missing = |v: &&Vehicle| !self.shelf.has(v) && !file(&self.folder, v).is_file() && !file(&self.shipped, v).is_file();
        let queue: VecDeque<_> = VEHICLES.iter().filter(missing).collect();
        if queue.is_empty() {
            return "Todos os veículos já têm foto".into();
        }
        let (Some(at), Some(heading)) = (g.coords(me), g.float(id::HEADING, &me)) else {
            return "Personagem indisponível agora".into();
        };
        if std::fs::create_dir_all(&self.folder).is_err() {
            return "Não consegui guardar as fotos".into();
        }
        let Some(cam) = g.0.camera() else { return "O jogo não liberou a câmera".into() };
        self.cam = Some(cam);
        (self.stop, self.made) = (false, None);
        let hour = g.0.call(id::HOURS, &[]).map_or(12, |r| r[0] & 0xFF);
        g.on(id::FREEZE, me, &[1]);
        g.run(id::SET_CLOCK, &[15, 0, 0, 0]);
        g.run(id::WEATHER, &[u64::from(joaat(WEATHERS[CLEAR].1)), 1, 1, 0, 0, 0, 0]);
        let total = queue.len();
        self.session = Some(Session {
            queue, total, now: None, step: Step::Next, t: 0.0, me: at, heading,
            ground: at[2] - 1.0, hour, before: Vec::new(),
            size: Size { long: 5.0, tall: 1.6, bottom: 1.0, from: 9.0, ahead: 12.0 },
            done: 0, fails: 0,
        });
        format!("Estúdio aberto: {total} fotos")
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32) -> Option<String> {
        self.jobs.retain(|j| !j.is_finished());
        let Some(s) = self.session.as_mut() else {
            // Sobrou de uma sessão que o carregamento interrompeu.
            if self.cam.is_some() {
                self.release(g, me);
            }
            return None;
        };
        s.t += dt;
        if self.stop || s.fails >= MOST_FAILS {
            return Some(self.close(g, me));
        }
        let mut next = None;
        match s.step {
            Step::Next => {
                let Some(v) = s.queue.pop_front() else { return Some(self.close(g, me)) };
                s.now = Some(v);
                s.size = size_of(g, v);
                let (sin, cos) = s.heading.sin_cos();
                let at = [s.me[0] - sin * s.size.ahead, s.me[1] + cos * s.size.ahead];
                s.ground = g.ground_z(at[0], at[1], s.me[2] + 4.0).unwrap_or(s.me[2] - 1.0);
                s.before = g.around(me, 200.0).into_iter().map(|e| e.0).collect();
                self.made = None;
                let heading = s.heading + std::f32::consts::PI - TURN;
                let z = s.ground + s.size.bottom + 0.1;
                if g.0.spawn_vehicle(&format!("{:#x} {} {} {} {}", v.key, at[0], at[1], z, heading)) {
                    let count = format!("Foto {} de {}", s.total - s.queue.len(), s.total);
                    s.aim(g, self.cam, [at[0], at[1], s.ground]);
                    (s.step, s.t) = (Step::Making, 0.0);
                    return Some(count);
                }
                s.fails += 1;
            }
            Step::Making => match self.made.take() {
                Some(true) => next = Some(Step::Finding),
                Some(false) => next = Some(s.failed(g, "o jogo não criou")),
                None if s.t > MAKE_TIME => next = Some(s.failed(g, "demorou demais")),
                None => {}
            },
            Step::Finding => {
                let (sin, cos) = s.heading.sin_cos();
                let at = [s.me[0] - sin * s.size.ahead, s.me[1] + cos * s.size.ahead, s.ground];
                let near = |e: &(Entity, [f32; 3], f32)| distance(e.1, at);
                let car = g
                    .around(me, 200.0)
                    .into_iter()
                    .filter(|e| !s.before.contains(&e.0) && g.is(id::IS_VEHICLE, e.0) && near(e) < s.size.long + 10.0)
                    .min_by(|a, b| near(a).total_cmp(&near(b)));
                if let Some((car, ..)) = car {
                    g.on(id::DIRT, car, &[f(0.0)]);
                    next = Some(Step::Posing { car, still: false });
                } else if s.t > FIND_TIME {
                    next = Some(s.failed(g, "não achei ele na rua"));
                }
            }
            Step::Posing { car, ref mut still } => {
                if s.t > STILL_AT && !*still {
                    *still = true;
                    g.on(id::FREEZE, car, &[1]);
                    if let Some(at) = g.coords(car) {
                        s.aim(g, self.cam, [at[0], at[1], at[2] - s.size.bottom]);
                    }
                }
                if s.t > SHOOT_AT {
                    self.seq = self.seq.wrapping_add(1);
                    g.0.ask_frame(self.seq, CROP);
                    next = Some(Step::Shooting { car, seq: self.seq, tries: 0 });
                }
            }
            Step::Shooting { car, seq, tries } => {
                let frame = g.0.take_frame(seq);
                let good = frame.as_ref().is_some_and(|f| bright(f));
                if let (true, Some(frame), Some(v)) = (good, frame, s.now) {
                    let to = file(&self.folder, v);
                    let job = std::thread::Builder::new().name("maresia-foto".into()).spawn(move || {
                        let part = to.with_extension("novo");
                        // Sem disco, a foto fica faltando e o estúdio tenta de novo na próxima vez.
                        if let Some(jpg) = develop(&frame)
                            && std::fs::write(&part, jpg).is_ok()
                        {
                            let _ = std::fs::rename(&part, &to);
                        }
                    });
                    self.jobs.extend(job.ok());
                    (s.done, s.fails) = (s.done + 1, 0);
                    g.delete(car);
                    next = Some(Step::Clearing);
                } else if s.t > GRAB_TIME && tries < 2 {
                    // Quadro preto ou perdido: pede outro.
                    self.seq = self.seq.wrapping_add(1);
                    g.0.ask_frame(self.seq, CROP);
                    next = Some(Step::Shooting { car, seq: self.seq, tries: tries + 1 });
                } else if s.t > GRAB_TIME {
                    g.delete(car);
                    next = Some(s.failed(g, "a imagem não veio"));
                }
            }
            Step::Clearing => {
                if s.t > REST {
                    next = Some(Step::Next);
                }
            }
        }
        if let Some(step) = next {
            (s.step, s.t) = (step, 0.0);
        }
        None
    }

    fn close(&mut self, g: &Game, me: Entity) -> String {
        let Some(s) = self.session.take() else { return String::new() };
        if let Step::Posing { car, .. } | Step::Shooting { car, .. } = s.step {
            g.delete(car);
        }
        g.run(id::SET_CLOCK, &[s.hour, 0, 0, 0]);
        for native in id::FREE_WEATHER {
            g.run(native, &[]);
        }
        self.release(g, me);
        if s.fails >= MOST_FAILS {
            return "O estúdio parou: tente num lugar mais aberto".into();
        }
        format!("Estúdio fechado: {} fotos novas", s.done)
    }

    fn release(&mut self, g: &Game, me: Entity) {
        g.on(id::FREEZE, me, &[0]);
        if let Some(cam) = self.cam.take() {
            g.run(id::RENDER_CAMS, &[0, 0, 0, 0, 0, 0]);
            g.run(id::CAM_ACTIVE, &[u64::from(cam), 0]);
            g.run(id::CAM_DESTROY, &[u64::from(cam), 1]);
        }
    }
}

impl Session {
    fn failed(&mut self, g: &Game, why: &str) -> Step {
        self.fails += 1;
        g.0.log(&format!("estúdio: {} sem foto: {why}", self.now.map_or("?", |v| v.model)));
        Step::Clearing
    }

    /// A câmera fica entre você e o veículo, um pouco acima. `base` é o chão embaixo dele.
    fn aim(&self, g: &Game, cam: Option<u32>, base: [f32; 3]) {
        let Some(cam) = cam.map(u64::from) else { return };
        let (sin, cos) = self.heading.sin_cos();
        let z = &self.size;
        let up = z.tall * 0.5 + z.from * 0.2;
        let at = vector([base[0] + sin * z.from * 0.98, base[1] - cos * z.from * 0.98, base[2] + up]);
        let to = vector([base[0], base[1], base[2] + z.tall * 0.46]);
        g.run(id::CAM_FOV, &[cam, f(FOV)]);
        g.run(id::CAM_PLACE, &[cam, at[0], at[1], 1]);
        g.run(id::CAM_LOOK, &[cam, to[0], to[1]]);
        g.run(id::CAM_ACTIVE, &[cam, 1]);
        g.run(id::RENDER_CAMS, &[1, 0, 0, 1, 0, 0]);
    }
}

/// O pedaço do meio do quadro, em 16:9.
pub fn middle(w: u32, h: u32, share: f32) -> [u32; 4] {
    let ch = ((h as f32 * share) as u32).min(w * 9 / 16).max(1);
    let cw = (ch * 16 / 9).clamp(1, w);
    [(w - cw) / 2, (h - ch) / 2, cw, ch]
}

fn whole(f: &Frame) -> bool {
    f.0 > 0 && f.1 > 0 && f.2.len() == f.0 as usize * f.1 as usize * 4
}

/// Um quadro quase preto não é uma foto.
fn bright(f: &Frame) -> bool {
    let step = 4 * 97;
    let sum: u64 = f.2.chunks(step).map(|p| p.iter().take(3).map(|&c| u64::from(c)).sum::<u64>()).sum();
    whole(f) && sum / (f.2.len().div_ceil(step) as u64 * 3) > 8
}

/// Reduz pela média e guarda em JPEG.
pub fn develop(frame: &Frame) -> Option<Vec<u8>> {
    if !whole(frame) {
        return None;
    }
    let (w, h, px) = (frame.0 as usize, frame.1 as usize, &frame.2);
    let (tw, th) = PHOTO;
    let mut out = Vec::with_capacity(tw * th * 3);
    for y in 0..th {
        let (y0, y1) = (y * h / th, ((y + 1) * h / th).max(y * h / th + 1));
        for x in 0..tw {
            let (x0, x1) = (x * w / tw, ((x + 1) * w / tw).max(x * w / tw + 1));
            let mut sum = [0u32; 3];
            for line in y0..y1 {
                for p in px[(line * w + x0) * 4..(line * w + x1) * 4].chunks_exact(4) {
                    (0..3).for_each(|i| sum[i] += u32::from(p[i]));
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(sum.map(|c| ((c + n / 2) / n) as u8));
        }
    }
    let mut jpg = Vec::new();
    let encoder = jpeg_encoder::Encoder::new(&mut jpg, 84);
    encoder.encode(&out, tw as u16, th as u16, jpeg_encoder::ColorType::Rgb).ok()?;
    Some(jpg)
}

/// Abre uma foto tirada pelo estúdio.
pub fn open(path: &Path) -> Option<Frame> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let bytes = std::fs::read(path).ok().filter(|b| b.len() < 4 << 20)?;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA).set_max_width(2048).set_max_height(2048);
    let mut d = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let px = d.decode().ok()?;
    let (w, h) = d.dimensions()?;
    Some((w as u32, h as u32, px)).filter(whole)
}

/// Arredonda os cantos de cima, na medida do painel.
pub fn round(frame: &mut Frame, corner: f32) {
    let (w, h, px) = (frame.0 as usize, frame.1 as usize, &mut frame.2);
    let r = corner * w as f32;
    for y in 0..(r.ceil() as usize).min(h) {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let qx = (r - fx).max(fx - (w as f32 - r)).max(0.0);
            let a = (r - qx.hypot((r - fy).max(0.0)) + 0.5).clamp(0.0, 1.0);
            if let Some(p) = px.get_mut((y * w + x) * 4 + 3) {
                *p = (a * 255.0 + 0.5) as u8;
            }
        }
    }
}

