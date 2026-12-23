//! O diretor de cinema e a fuga com nota contra um jogo de mentira. Nada daqui prova o jogo real.

mod falso;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use falso::*;
use maresia::cartao_fuga;
use maresia::diretor::{Plan, Subject, frame};
use maresia::draw::{Loose, Painter};
use maresia::fly::Fly;
use maresia::fuga::{Card, Grade, Tally, helped};
use maresia::game::{Entity, Game, NONE, id, joaat};
use maresia::menu::*;

const DT: f32 = 0.016;
const COP: Entity = [0x71, 0x72];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sight {
    Clear,
    Wall,
    Traffic,
    Silent,
    /// Uma parede ao longo da rua, neste x, com um carro de cada lado do mapa.
    Beside(f32),
}

struct World {
    vel: Cell<[f32; 3]>,
    air: Cell<bool>,
    clock: Cell<u64>,
    paused: Cell<bool>,
    stars: Cell<u64>,
    sight: Cell<Sight>,
    ray: Cell<bool>,
    /// Quantas viaturas estão perto.
    cops: Cell<u64>,
    /// Funções de sim ou não que respondem sim agora.
    yes: Cell<u64>,
    nobody: Cell<bool>,
    game_cam: Cell<bool>,
}

/// Um motor com arquivo só dele: a marca do diretor é por arquivo, e os testes rodam juntos.
fn fresh() -> Run {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let mut r = Run::new();
    let name = format!("maresia-cine-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    r.engine = maresia::engine::Engine::new(std::env::temp_dir().join(name), Arc::new(Fly::default()));
    r.ticks(80);
    r.api.calls.borrow_mut().clear();
    r
}

fn un(a: u64, b: u64) -> [f32; 3] {
    [a as u32, (a >> 32) as u32, b as u32].map(f32::from_bits)
}
fn num(v: f32) -> [u64; 2] {
    [u64::from(v.to_bits()), 0]
}

fn world(r: &Run) -> Rc<World> {
    let w = Rc::new(World {
        vel: Cell::new([0.0; 3]),
        air: Cell::new(false),
        clock: Cell::new(1000),
        paused: Cell::new(false),
        stars: Cell::new(0),
        sight: Cell::new(Sight::Clear),
        ray: Cell::new(false),
        cops: Cell::new(0),
        yes: Cell::new(0),
        nobody: Cell::new(false),
        game_cam: Cell::new(true),
    });
    let s = Rc::clone(&w);
    *r.api.extra.borrow_mut() = Some(Box::new(move |fake, hash, a| {
        let yes = |b: bool| Some([u64::from(b), 0]);
        // Viaturas: a primeira célula diz qual é.
        let cop = a.first().is_some_and(|e| (0x7100..0x7180).contains(e));
        if s.yes.get() == hash {
            return yes(true);
        }
        match hash {
            id::PLAYER_PED if s.nobody.get() => Some(NONE),
            id::GAME_TIMER => Some([s.clock.get(), 0]),
            id::GAME_CAM => yes(s.game_cam.get()),
            id::IN_AIR => yes(s.air.get()),
            id::WANTED => Some([s.stars.get(), 0]),
            id::HEADING => Some(num(0.0)),
            id::SPEED => Some(num(s.vel.get().iter().map(|c| c * c).sum::<f32>().sqrt())),
            id::VELOCITY => Some(v(s.vel.get())),
            id::EXISTS if cop => yes(true),
            id::COORDS if cop => {
                let at = fake.at.get();
                Some(v([at[0] + 2.0, at[1] - 14.0, at[2]]))
            }
            id::IN_SEAT if cop => Some(COP),
            id::IN_SEAT => Some(ME),
            id::SIDE if a[0] == COP[0] => Some([u64::from(joaat("COP")), 0]),
            id::NEARBY_CARS => {
                unsafe { (a[2] as *mut u64).write(if s.cops.get() == 0 { 0 } else { 0x13_0000 }) };
                Some([0, 0])
            }
            id::GROUND_Z => {
                unsafe { (a[2] as *mut u64).write(u64::from(4.3f32.to_bits())) };
                yes(un(a[0], a[1])[2] > 4.3)
            }
            id::WATER_Z => yes(false),
            id::RAY => {
                let (from, to) = (un(a[0], a[1]), un(a[2], a[3]));
                s.ray.set(match s.sight.get() {
                    Sight::Beside(x) => (from[0] - x) * (to[0] - x) < 0.0,
                    other => other != Sight::Clear,
                });
                Some([77, 0])
            }
            id::RAY_RESULT => unsafe {
                (a[1] as *mut u64).write(u64::from(s.ray.get()));
                (a[2] as *mut [u64; 2]).write(v([1.0, 1.0, 1.0]));
                (a[4] as *mut [u64; 2]).write(if s.sight.get() == Sight::Traffic { PARKED } else { NONE });
                Some([if s.sight.get() == Sight::Silent { 0 } else { 2 }, 0])
            },
            _ => None,
        }
    }));
    w
}

fn cops(r: &Run, w: &World, n: u64) {
    w.cops.set(n);
    r.api.poke(0x13_0010, n);
    for i in 0..n {
        r.api.poke(0x13_0028 + i * 16, 0x7100 + i);
        r.api.poke(0x13_0030 + i * 16, 0x9);
    }
}

fn go(r: &mut Run, w: &World, n: u32) -> Vec<String> {
    let mut notes = Vec::new();
    for _ in 0..n {
        let (at, vel) = (r.api.at.get(), w.vel.get());
        r.api.at.set([0, 1, 2].map(|i| at[i] + vel[i] * DT));
        if !w.paused.get() {
            w.clock.set(w.clock.get() + 16);
        }
        notes.extend(r.ticks(1));
    }
    notes
}
fn load(r: &mut Run) {
    r.frame += 1;
    let (t, c, _) = maresia::engine::take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, DT, false, t, c, Vec::new());
}
fn pick(r: &mut Run, c: Choice, n: usize) {
    r.menu.choices[c as usize] = n;
}
fn count(r: &Run, hash: u64) -> usize {
    r.api.calls.borrow().iter().filter(|c| c.0 == hash).count()
}
fn cam_at(r: &Run) -> [f32; 3] {
    let a = r.api.last(id::CAM_PLACE).unwrap();
    un(a[1], a[2])
}
fn seconds(s: f32) -> u32 {
    (s / DT) as u32
}

/// Dirigindo a 90 km/h, com o diretor ligado e a polícia atrás.
fn driver(mode: usize) -> (Run, Rc<World>) {
    let mut r = fresh();
    let w = world(&r);
    r.api.in_car.set(true);
    w.vel.set([0.0, 25.0, 0.0]);
    w.stars.set(3);
    pick(&mut r, Choice::Director, mode);
    (r, w)
}
fn filming(mode: usize) -> (Run, Rc<World>) {
    let (mut r, w) = driver(mode);
    let mut waited = 0;
    while !r.engine.director.on() {
        go(&mut r, &w, 1);
        waited += 1;
        assert!(waited < seconds(6.0), "não começou a filmar");
    }
    go(&mut r, &w, 5);
    assert!(r.engine.director.on());
    assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 1);
    assert_eq!(r.api.last(id::HUD_ON).unwrap(), [0]);
    (r, w)
}
#[track_caller]
fn given_back(r: &Run, what: &str) {
    assert!(!r.engine.director.on(), "{what}: continuou filmando");
    assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 0, "{what}: câmera");
    assert_eq!(r.api.last(id::HUD_ON).unwrap(), [1], "{what}: tela");
    if let Some(t) = r.api.last(id::TIME_SCALE) {
        assert_eq!(t, [u64::from(1.0f32.to_bits())], "{what}: tempo");
    }
}

// ---- o diretor ----

#[test]
fn off_costs_nothing() {
    let (mut r, w) = driver(0);
    r.api.calls.borrow_mut().clear();
    go(&mut r, &w, 200);
    for native in [id::WANTED, id::RAY, id::GAME_TIMER, id::NEARBY_CARS, id::RENDER_CAMS, id::CUTSCENE, id::VELOCITY] {
        assert_eq!(count(&r, native), 0, "{native:#x}");
    }
}

#[test]
fn a_chase_is_filmed_and_the_road_comes_back() {
    let (mut r, w) = driver(1);
    w.stars.set(0);
    go(&mut r, &w, seconds(8.0));
    assert!(!r.engine.director.on(), "sem polícia não filma");
    w.stars.set(3);
    cops(&r, &w, 2);
    for style in [0, 1] {
        pick(&mut r, Choice::Cuts, style);
        let (mut shots, mut filmed, mut takes, mut longest, mut now) = (Vec::new(), 0u32, 0, 0u32, 0u32);
        let total = seconds(240.0);
        let mut was = None;
        for _ in 0..total {
            go(&mut r, &w, 1);
            let plan = r.engine.director.plan();
            if plan.is_some() {
                (filmed, now) = (filmed + 1, now + 1);
                longest = longest.max(now);
            } else {
                now = 0;
            }
            if plan != was {
                shots.extend(plan);
                takes += u32::from(was.is_none());
                was = plan;
            }
        }
        assert!(shots.windows(2).all(|p| p[0] != p[1]), "plano repetido: {shots:?}");
        for plan in [Plan::Wheel, Plan::Front, Plan::High, Plan::Road, Plan::Far] {
            assert!(shots.contains(&plan), "nunca usou {plan:?} no estilo {style}: {shots:?}");
        }
        assert!(!shots.contains(&Plan::Leap));
        let share = filmed as f32 / total as f32;
        assert!((0.25..0.5).contains(&share), "filmou {share} do tempo");
        assert!(longest < seconds(9.5), "{longest} quadros sem devolver a câmera");
        assert!(takes > 10);
    }
    // Cada câmera criada foi apagada.
    w.stars.set(0);
    go(&mut r, &w, 60);
    given_back(&r, "acabou a perseguição");
    assert_eq!(count(&r, id::CAM_DESTROY), r.api.calls.borrow().iter().filter(|c| c.0 == id::RENDER_CAMS && c.1[0] == 1).count());
}

#[test]
fn the_camera_is_smooth_and_above_the_ground() {
    let (mut r, w) = filming(2);
    let mut old: Option<(Plan, [f32; 3])> = None;
    for i in 0..seconds(120.0) {
        // A suspensão treme e a velocidade oscila.
        let shake = if i % 2 == 0 { 0.25 } else { -0.25 };
        w.vel.set([0.0, 25.0 + shake * 4.0, shake * 2.0]);
        go(&mut r, &w, 1);
        let Some(plan) = r.engine.director.plan() else { old = None; continue };
        let (cam, car) = (cam_at(&r), r.api.at.get());
        assert!(cam[2] >= 4.6, "{plan:?} enterrada: {cam:?}");
        let rel = [0, 1, 2].map(|k| cam[k] - car[k]);
        if let Some((p, last)) = old && p == plan && plan != Plan::Road {
            let step = maresia::game::distance(last, rel);
            assert!(step < 0.12, "{plan:?} pulou {step} m");
        }
        if let Some((p, last)) = old && p == plan && plan == Plan::Road {
            // A parada na beira não sai do lugar: quem anda é o carro.
            assert!((rel[1] - last[1] + w.vel.get()[1] * DT).abs() < 0.05);
        }
        old = Some((plan, rel));
    }
}

#[test]
fn every_way_out_gives_the_camera_back() {
    type Out = (&'static str, fn(&mut Run, &World));
    let outs: [Out; 17] = [
        ("opção desligada", |r, _| pick(r, Choice::Director, 0)),
        ("desligar tudo", |r, _| r.menu.push(Command::AllOff)),
        ("devolver a câmera", |r, _| r.menu.push(Command::CameraBack)),
        ("menu aberto", |r, _| r.engine.senses.open = true),
        ("sair do carro", |r, _| r.api.in_car.set(false)),
        ("mira do carro", |r, _| r.engine.director.aim = true),
        ("mira do jogo", |_, w| w.yes.set(id::FREE_AIM)),
        ("atirando", |r, _| r.api.shooting.set(true)),
        ("cena do jogo", |_, w| w.yes.set(id::CUTSCENE)),
        ("tela escurecendo", |_, w| w.yes.set(id::FADING_OUT)),
        ("tela escura", |_, w| w.yes.set(id::FADED_OUT)),
        ("morte", |_, w| w.yes.set(id::DEAD)),
        ("preso", |_, w| w.yes.set(id::ARRESTED)),
        ("câmera livre", |r, _| r.menu.toggles[Toggle::FreeCam as usize] = true),
        ("voo", |r, _| r.menu.toggles[Toggle::Fly as usize] = true),
        ("sem personagem", |_, w| w.nobody.set(true)),
        ("teleporte", |r, _| { let at = r.api.at.get(); r.api.at.set([at[0], at[1] + 300.0, at[2]]) }),
    ];
    for (what, out) in outs {
        // Também no meio da câmera lenta de uma batida.
        for crash in [false, true] {
            let (mut r, w) = filming(2);
            if crash {
                w.vel.set([0.0, 6.0, 0.0]);
                go(&mut r, &w, 2);
                assert!(r.engine.director.time().is_some());
            }
            out(&mut r, &w);
            go(&mut r, &w, 1);
            if what == "câmera livre" {
                // As duas usam a mesma função: a livre abre logo depois, e o diretor já saiu.
                assert!(!r.engine.director.on() && r.engine.camera.on());
                r.menu.toggles[Toggle::FreeCam as usize] = false;
                go(&mut r, &w, 1);
            }
            given_back(&r, what);
            assert!(count(&r, id::CAM_DESTROY) > 0 || w.nobody.get(), "{what}: câmera não apagada");
        }
    }
}

#[test]
fn a_pause_and_a_mission_camera_are_respected() {
    let (mut r, w) = filming(2);
    w.paused.set(true);
    go(&mut r, &w, 40);
    given_back(&r, "pausa");
    let (mut r, w) = driver(2);
    w.game_cam.set(false);
    go(&mut r, &w, seconds(8.0));
    assert!(!r.engine.director.on() && r.api.last(id::RENDER_CAMS).is_none());
}

#[test]
fn loading_in_the_middle_returns_the_camera() {
    let (mut r, w) = filming(2);
    load(&mut r);
    given_back(&r, "carregando");
    r.api.calls.borrow_mut().clear();
    load(&mut r);
    assert_eq!(count(&r, id::RENDER_CAMS), 0);
    // Na volta, a câmera velha some e ele só recomeça depois de esperar.
    go(&mut r, &w, 70);
    assert_eq!(count(&r, id::CAM_DESTROY), 1);
    assert!(!r.engine.director.on());
    go(&mut r, &w, seconds(4.0));
    assert!(r.engine.director.on());
}

#[test]
fn a_reload_in_the_middle_frees_the_camera() {
    let spot = std::env::temp_dir().join(format!("maresia-diretor-{}", std::process::id()));
    let mut r = fresh();
    r.engine = maresia::engine::Engine::new(spot.clone(), Arc::new(Fly::default()));
    let w = world(&r);
    r.api.in_car.set(true);
    w.vel.set([0.0, 25.0, 0.0]);
    pick(&mut r, Choice::Director, 2);
    go(&mut r, &w, seconds(5.0));
    assert!(r.engine.director.on() && spot.with_extension("diretor").exists());
    // O mod sai e volta sem fechar nada.
    r.engine = maresia::engine::Engine::new(spot.clone(), Arc::new(Fly::default()));
    pick(&mut r, Choice::Director, 0);
    r.api.calls.borrow_mut().clear();
    go(&mut r, &w, 70);
    given_back(&r, "recarregado");
    assert!(!spot.with_extension("diretor").exists());
}

#[test]
fn walls_are_never_filmed_through() {
    // Sem lugar para câmera nenhuma: nunca abre, e não insiste a cada quadro.
    let (mut r, w) = driver(2);
    w.sight.set(Sight::Wall);
    r.api.calls.borrow_mut().clear();
    go(&mut r, &w, seconds(10.0));
    assert_eq!(count(&r, id::RENDER_CAMS), 0);
    assert!(count(&r, id::RAY) < 60, "{}", count(&r, id::RAY));
    // A parede chegou no meio do plano: sai em três quadros.
    let (mut r, w) = filming(2);
    w.sight.set(Sight::Wall);
    go(&mut r, &w, 3);
    given_back(&r, "parede");
    // Um carro que só passa na frente não corta; um que fica, corta.
    let (mut r, w) = filming(2);
    go(&mut r, &w, 60);
    w.sight.set(Sight::Traffic);
    r.api.parked.set(true);
    go(&mut r, &w, 12);
    assert!(r.engine.director.on());
    w.sight.set(Sight::Clear);
    go(&mut r, &w, 6);
    assert!(r.engine.director.on());
    w.sight.set(Sight::Traffic);
    go(&mut r, &w, 40);
    given_back(&r, "carro parado na frente");
}

#[test]
fn a_wall_on_one_side_uses_the_other() {
    let (mut r, w) = driver(2);
    w.sight.set(Sight::Beside(r.api.at.get()[0] + 2.2));
    let x = r.api.at.get()[0];
    let mut seen = 0;
    for _ in 0..seconds(90.0) {
        go(&mut r, &w, 1);
        if r.engine.director.on() {
            seen += 1;
            assert!(cam_at(&r)[0] < x + 2.2, "{:?} do outro lado da parede", r.engine.director.plan());
        }
    }
    assert!(seen > 500);
}

#[test]
fn without_an_answer_about_walls_it_gives_up_once() {
    let (mut r, w) = driver(2);
    w.sight.set(Sight::Silent);
    let notes = go(&mut r, &w, seconds(40.0));
    assert_eq!(notes, ["Não dá para conferir as paredes: o diretor não vai filmar"]);
    assert_eq!(count(&r, id::RENDER_CAMS), 0);
    // Sem as funções do jogo, silêncio e nenhuma câmera.
    let (mut r, w) = driver(2);
    r.api.missing.set(true);
    go(&mut r, &w, seconds(20.0));
    assert!(!r.engine.director.on());
}

#[test]
fn a_jump_has_its_own_shot_and_a_crash_slows_time() {
    let (mut r, w) = filming(2);
    go(&mut r, &w, 70);
    w.air.set(true);
    go(&mut r, &w, 25);
    assert_eq!(r.engine.director.plan(), Some(Plan::Leap));
    go(&mut r, &w, 40);
    assert_eq!(r.engine.director.plan(), Some(Plan::Leap));
    w.air.set(false);
    go(&mut r, &w, 70);
    assert_ne!(r.engine.director.plan(), Some(Plan::Leap));

    let (mut r, w) = filming(2);
    // Frear forte não é bater.
    w.vel.set([0.0, 24.0, 0.0]);
    go(&mut r, &w, 1);
    assert!(r.engine.director.time().is_none());
    w.vel.set([0.0, 8.0, 0.0]);
    go(&mut r, &w, 1);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [u64::from(0.35f32.to_bits())]);
    go(&mut r, &w, seconds(0.8));
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [u64::from(1.0f32.to_bits())]);
    // Outra pancada logo em seguida não para o tempo de novo.
    w.vel.set([0.0, 25.0, 0.0]);
    go(&mut r, &w, 2);
    w.vel.set([0.0, 8.0, 0.0]);
    go(&mut r, &w, 2);
    assert!(r.engine.director.time().is_none());
    // Quem já escolheu câmera lenta fica com a dele.
    let (mut r, w) = filming(2);
    pick(&mut r, Choice::Speed, 1);
    go(&mut r, &w, 1);
    w.vel.set([0.0, 6.0, 0.0]);
    go(&mut r, &w, 1);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [u64::from(0.5f32.to_bits())]);
}

#[test]
fn shortcuts_film_now_cut_and_give_back() {
    let mut r = fresh();
    let w = world(&r);
    r.api.in_car.set(true);
    assert_eq!(r.ask(Command::Film, 1), ["Escolha antes quando o diretor filma"]);
    pick(&mut r, Choice::Director, 1);
    // Parado e sem polícia, mas pedido.
    assert!(r.ask(Command::Film, 1).is_empty());
    go(&mut r, &w, 2);
    let first = r.engine.director.plan().expect("filmando");
    w.vel.set([0.0, 15.0, 0.0]);
    go(&mut r, &w, 30);
    r.menu.push(Command::Film);
    go(&mut r, &w, 2);
    assert!(r.engine.director.plan().is_some_and(|p| p != first));
    r.menu.push(Command::CameraBack);
    assert_eq!(go(&mut r, &w, 1), ["Câmera de volta ao normal"]);
    given_back(&r, "atalho");
    w.stars.set(4);
    go(&mut r, &w, seconds(18.0));
    assert!(!r.engine.director.on(), "voltou cedo demais");
    go(&mut r, &w, seconds(6.0));
    assert!(r.engine.director.on());
}

#[test]
fn it_waits_for_a_good_moment_and_films_on_foot_only_in_a_chase() {
    let (mut r, w) = driver(2);
    r.engine.controls.steer = 0.9;
    go(&mut r, &w, seconds(8.0));
    assert!(!r.engine.director.on(), "no meio da curva não");
    r.engine.controls.steer = 0.0;
    w.vel.set([0.0, -6.0, 0.0]);
    go(&mut r, &w, seconds(5.0));
    assert!(!r.engine.director.on(), "de ré não");
    for (mode, films) in [(2, false), (1, true)] {
        let (mut r, w) = driver(mode);
        r.api.in_car.set(false);
        w.vel.set([0.0, 5.0, 0.0]);
        go(&mut r, &w, seconds(5.0));
        assert_eq!(r.engine.director.on(), films);
    }
}

#[test]
fn bars_and_hud_follow_the_choices() {
    let (mut r, w) = filming(2);
    r.menu.toggles[Toggle::ShowSpeed as usize] = true;
    go(&mut r, &w, 1);
    assert!(r.engine.hud.bars && r.engine.hud.speed.is_none());
    pick(&mut r, Choice::Bars, 1);
    pick(&mut r, Choice::FilmHud, 1);
    go(&mut r, &w, 2);
    assert!(!r.engine.hud.bars && r.engine.hud.speed.is_some());
    assert_eq!(r.api.last(id::HUD_ON).unwrap(), [1]);
    pick(&mut r, Choice::Director, 0);
    go(&mut r, &w, 1);
    assert!(!r.engine.hud.bars);
}

#[test]
fn shots_are_well_framed() {
    let s = Subject { who: CAR, car: true, at: [0.0; 3], vel: [0.0, 20.0, 0.0], yaw: 0.0, half: [1.0, 2.4] };
    for side in [-1.0, 1.0] {
        for u in [0.0, 0.5, 1.0] {
            for plan in [Plan::Wheel, Plan::Front, Plan::High, Plan::Far, Plan::Leap] {
                let (cam, look, fov) = frame(plan, &s, side, u, [0.0; 3]);
                // Fora da lataria, do lado certo e com o carro inteiro perto do meio.
                assert!(cam[0].abs() > 1.4 || cam[1].abs() > 2.9, "{plan:?}: {cam:?}");
                assert!(cam[0] * side > 0.0);
                let far = maresia::game::distance(cam, look);
                let tall = 2.0 * far * (fov.to_radians() * 0.5).tan();
                assert!((1.6..26.0).contains(&tall), "{plan:?} mostra {tall} m de altura");
            }
        }
        let (front, _, _) = frame(Plan::Front, &s, side, 0.0, [0.0; 3]);
        assert!(front[1] > 6.0);
    }
    // Na beira da estrada, o zoom fecha com a distância.
    let fov = |y: f32| frame(Plan::Road, &s, 1.0, 0.0, [5.5, y, 0.0]).2;
    assert!(fov(8.0) > fov(30.0) && fov(30.0) >= 15.0);
}

// ---- a fuga ----

fn file(name: &str) -> PathBuf {
    let f = std::env::temp_dir().join(format!("maresia-fuga-{name}-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&f);
    f
}
fn runner(name: &str) -> (Run, Rc<World>, PathBuf) {
    let (mut r, w) = driver(0);
    w.stars.set(0);
    let f = file(name);
    r.engine.getaway.open(f.clone());
    r.menu.toggles[Toggle::Getaway as usize] = true;
    go(&mut r, &w, 30);
    (r, w, f)
}
/// Uma fuga de `time` segundos com `stars` estrelas; devolve o cartão.
fn flee(r: &mut Run, w: &World, stars: u64, time: f32) -> Option<Card> {
    w.stars.set(stars);
    go(r, w, seconds(time));
    w.stars.set(0);
    go(r, w, seconds(5.0));
    r.engine.getaway.take_card()
}

#[test]
fn a_getaway_is_measured_graded_and_kept() {
    let (mut r, w, f) = runner("mede");
    cops(&r, &w, 3);
    w.stars.set(2);
    go(&mut r, &w, seconds(20.0));
    w.stars.set(4);
    w.vel.set([0.0, 40.0, 0.0]);
    go(&mut r, &w, seconds(20.0));
    // Duas batidas; os quadros do tranco não contam duas vezes.
    for _ in 0..2 {
        w.vel.set([0.0, 20.0, 0.0]);
        go(&mut r, &w, 5);
        w.vel.set([0.0, 5.0, 0.0]);
        go(&mut r, &w, seconds(1.0));
        w.vel.set([0.0, 25.0, 0.0]);
        go(&mut r, &w, 5);
    }
    // Sumiu do radar por um instante: ainda é a mesma fuga.
    w.stars.set(0);
    go(&mut r, &w, seconds(2.0));
    w.stars.set(1);
    go(&mut r, &w, seconds(1.0));
    assert!(r.engine.getaway.take_card().is_none());
    w.stars.set(0);
    go(&mut r, &w, seconds(5.0));
    let c = r.engine.getaway.take_card().expect("cartão");
    let t = c.tally;
    assert_eq!((t.hits, t.cops, t.stars), (2, 3, 4), "{t:?}");
    assert!((44.0..47.5).contains(&t.time), "{}", t.time);
    assert!((t.top - 40.0).abs() < 0.1 && (1250.0..1450.0).contains(&t.far), "{t:?}");
    assert!(c.fair && c.record && c.best.is_none());
    assert_eq!(c.points, t.points());
    // Uma pior não apaga, e o arquivo devolve a melhor depois de reiniciar.
    let worse = flee(&mut r, &w, 1, 12.0).unwrap();
    assert!(!worse.record && worse.best == Some(c.points) && worse.grade() == Grade::D);
    let mut again = maresia::fuga::Getaway::default();
    again.open(f.clone());
    assert_eq!(again.best().map(|b| b.points()), Some(c.points));
    assert!(maresia::idioma::english(&again.tell()).is_some());
    // Apagar pede para confirmar e vale para os dois.
    r.ask(Command::ClearScores, 1);
    assert!(r.engine.getaway.best().is_some());
    r.ask(Command::ClearScores, 1);
    assert!(r.engine.getaway.best().is_none());
    let mut again = maresia::fuga::Getaway::default();
    again.open(f.clone());
    assert!(again.best().is_none());
    let _ = std::fs::remove_file(f);
}

#[test]
fn help_never_makes_a_record() {
    let (mut r, w, f) = runner("ajuda");
    for t in [Toggle::God, Toggle::CarGod, Toggle::PoliceIgnore, Toggle::Nitro] {
        r.menu.toggles[t as usize] = true;
        w.stars.set(3);
        go(&mut r, &w, 40);
        r.menu.toggles[t as usize] = false;
        let c = flee(&mut r, &w, 3, 15.0).unwrap();
        assert!(!c.fair && !c.record, "{t:?}");
    }
    w.stars.set(3);
    go(&mut r, &w, 40);
    r.menu.push(Command::Boost);
    assert!(!flee(&mut r, &w, 3, 15.0).unwrap().fair, "turbo");
    assert!(r.engine.getaway.best().is_none() && !f.exists());
    // O diretor e os gostos não são ajuda.
    pick(&mut r, Choice::Director, 1);
    r.menu.toggles[Toggle::ShowSpeed as usize] = true;
    assert!(!helped(&r.menu.toggles, &r.menu.choices));
    assert!(flee(&mut r, &w, 3, 15.0).unwrap().record);
    let _ = std::fs::remove_file(f);
}

#[test]
fn caught_dead_or_cleared_by_the_menu_gives_no_card() {
    type End = (&'static str, fn(&mut Run, &World));
    let ends: [End; 6] = [
        ("limpar estrelas", |r, _| r.menu.push(Command::ClearWanted)),
        ("nunca procurado", |r, _| r.menu.toggles[Toggle::NeverWanted as usize] = true),
        ("desligar tudo", |r, _| r.menu.push(Command::AllOff)),
        ("morte", |_, w| w.yes.set(id::DEAD)),
        ("preso", |_, w| w.yes.set(id::ARRESTED)),
        ("carregando", |r, _| load(r)),
    ];
    for (what, end) in ends {
        let (mut r, w, _) = runner("fim");
        w.stars.set(4);
        go(&mut r, &w, seconds(20.0));
        assert!(r.engine.getaway.running());
        end(&mut r, &w);
        go(&mut r, &w, 1);
        assert!(!r.engine.getaway.running(), "{what}");
        w.stars.set(0);
        go(&mut r, &w, seconds(6.0));
        assert!(r.engine.getaway.take_card().is_none(), "{what}");
    }
    // Preso logo depois de as estrelas sumirem: também não escapou.
    let (mut r, w, _) = runner("tarde");
    w.stars.set(4);
    go(&mut r, &w, seconds(20.0));
    w.stars.set(0);
    go(&mut r, &w, seconds(2.0));
    load(&mut r);
    go(&mut r, &w, seconds(8.0));
    assert!(r.engine.getaway.take_card().is_none());
    // Curta demais: nada na tela.
    assert!(flee(&mut r, &w, 1, 4.0).is_none());
}

#[test]
fn grades_go_from_d_to_s() {
    let t = |stars, time, far, top: f32, cops, hits| Tally { stars, time, far, top: top / 3.6, cops, hits };
    assert_eq!(Grade::of(t(1, 20.0, 300.0, 80.0, 1, 1).points()), Grade::D);
    assert_eq!(Grade::of(t(2, 60.0, 1500.0, 130.0, 3, 1).points()), Grade::C);
    assert_eq!(Grade::of(t(3, 120.0, 3500.0, 160.0, 5, 3).points()), Grade::B);
    assert_eq!(Grade::of(t(4, 170.0, 5000.0, 190.0, 8, 3).points()), Grade::A);
    assert_eq!(Grade::of(t(5, 200.0, 6000.0, 210.0, 9, 2).points()), Grade::S);
    // Uma estrela perfeita nunca dá A, e bater sempre custa.
    assert!(Grade::of(t(1, 999.0, 99_999.0, 400.0, 32, 0).points()) < Grade::A);
    assert!(t(5, 200.0, 6000.0, 210.0, 9, 6).points() < t(5, 200.0, 6000.0, 210.0, 9, 2).points());
    assert_eq!(t(6, 999.0, 99_999.0, 400.0, 32, 0).points(), 100);
    assert_eq!(t(1, 0.0, 0.0, 0.0, 0, 50).points(), 0);
}

// ---- a tela ----

fn card(points: u32, record: bool, fair: bool, tally: Tally) -> Card {
    Card { tally, points, best: Some(71), record, fair }
}

/// Um quadro já parado; `age` é a idade do cartão.
fn picture(size: (u32, u32), menu: &Menu, loose: impl Fn() -> Loose) -> ((u32, u32), (u32, u32), Vec<[u8; 4]>) {
    let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), Painter::default(), Instant::now());
    let mut last = None;
    for s in 0..400 {
        last = canvas.render(size, |o| painter.paint(o, menu.view(), &menu.hud, menu.look(), loose(), true, t + Duration::from_secs(s)));
        if s > 2 && !painter.busy() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let f = last.unwrap();
    (f.origin, f.size, f.pixels)
}
fn save(name: &str, shot: &((u32, u32), (u32, u32), Vec<[u8; 4]>)) {
    let Ok(dir) = std::env::var("MARESIA_PREVIEW") else { return };
    let ((x, y), (w, h), px) = shot;
    let mut out = format!("P7\n# {x} {y}\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n").into_bytes();
    out.extend(px.iter().flatten());
    std::fs::write(format!("{dir}/{name}.pam"), out).unwrap();
}

#[test]
fn the_card_fits_and_previews() {
    let best = Tally { time: 214.0, far: 7420.0, top: 61.0, hits: 3, cops: 11, stars: 5 };
    let poor = Tally { time: 38.0, far: 640.0, top: 27.0, hits: 7, cops: 2, stars: 1 };
    let cases = [
        ("fuga-s", card(best.points(), true, true, best), 0, 0, (1920, 1080)),
        ("fuga-d", card(poor.points(), false, true, poor), 1, 0, (1920, 1080)),
        ("fuga-ajuda", card(66, false, false, Tally { stars: 4, ..best }), 9, 0, (1280, 720)),
        ("fuga-en", card(best.points(), true, true, best), 5, 1, (2560, 1440)),
    ];
    for (name, c, theme, lang, size) in cases {
        let mut m = Menu::default();
        (m.choices[Choice::Theme as usize], m.choices[Choice::Language as usize]) = (theme, lang);
        m.choices[Choice::Unit as usize] = lang;
        let shot = picture(size, &m, || Loose { getaway: Some((c, cartao_fuga::settle(3.0, false))), lang: m.lang(), ..Loose::default() });
        let ((x, y), (w, h), _) = shot;
        assert!(x + w <= size.0 && y + h <= size.1 && w < size.0 / 2 + 200);
        save(name, &shot);
    }
    // Com um aviso junto e as barras de cinema.
    let mut m = Menu::default();
    m.hud.bars = true;
    let toast = |text: &str| Toast { text: text.into(), icon: maresia::icones::Icon::Bell, mood: maresia::icones::Mood::News, age: 1.0, length: 3.0 };
    let shot = picture((1920, 1080), &m, || Loose { getaway: Some((card(83, true, true, best), 4.0)), toasts: vec![toast("Carteira: $20.000")], ..Loose::default() });
    assert_eq!((shot.0, shot.1), ((0, 0), (1920, 1080)));
    assert_eq!(shot.2[0], [0, 0, 0, 255]);
    save("fuga-barras", &shot);
}

#[test]
fn the_card_waits_for_a_closed_menu_and_calm_means_still() {
    let mut m = Menu::default();
    m.show_getaway(card(83, true, true, Tally { time: 60.0, stars: 3, ..Tally::default() }));
    assert!(m.getaway().is_some());
    m.open = true;
    assert!(m.getaway().is_none());
    // Com animações reduzidas não há entrada: a idade é sempre a mesma.
    let ages: Vec<f32> = (0..90).map(|i| cartao_fuga::settle(i as f32 * 0.1, true)).collect();
    assert!(ages.windows(2).all(|a| a[0] == a[1]));
    assert_ne!(cartao_fuga::settle(0.2, false), cartao_fuga::settle(0.3, false));
    assert_eq!(cartao_fuga::settle(2.0, false), cartao_fuga::settle(8.0, false));
}

#[test]
fn choices_are_kept_and_all_off_turns_the_director_off() {
    let mut m = Menu::default();
    pick_menu(&mut m, &[(Choice::Director, 2), (Choice::Cuts, 1), (Choice::Bars, 1)]);
    m.toggles[Toggle::Getaway as usize] = true;
    let mut back = Menu::default();
    back.load_prefs(&m.prefs());
    // Sem "Lembrar opções", só os gostos voltam.
    assert_eq!((back.pick(Choice::Director), back.pick(Choice::Cuts), back.on(Toggle::Getaway)), (0, 1, true));
    m.toggles[Toggle::Remember as usize] = true;
    back.load_prefs(&m.prefs());
    // Nem com ele: ninguém espera a câmera sair do lugar ao abrir o jogo.
    assert_eq!(back.pick(Choice::Director), 0);
    back.choices[Choice::Director as usize] = 2;
    back.all_off();
    assert_eq!((back.pick(Choice::Director), back.pick(Choice::Cuts), back.on(Toggle::Getaway)), (0, 1, true));
}
fn pick_menu(m: &mut Menu, picks: &[(Choice, usize)]) {
    picks.iter().for_each(|p| m.choices[p.0 as usize] = p.1);
}

/// Cada função com o tanto de células que a assinatura pede; com MARESIA_CALLS, grava para conferir.
#[test]
fn natives_get_the_cells_they_expect() {
    let (mut r, w) = filming(2);
    r.menu.toggles[Toggle::Getaway as usize] = true;
    cops(&r, &w, 2);
    go(&mut r, &w, seconds(60.0));
    let seen: std::collections::BTreeSet<_> = r.api.calls.borrow().iter().map(|c| (c.0, c.1.len())).collect();
    let mine = [
        (id::GAME_CAM, 0), (id::FADED_OUT, 0), (id::FADING_OUT, 0), (id::CUTSCENE, 0), (id::FREE_AIM, 1), (id::ARRESTED, 3),
        (id::NEARBY_CARS, 3), (id::IN_SEAT, 3), (id::SIDE, 2), (id::RAY, 8), (id::RAY_RESULT, 6), (id::MODEL_SIZE, 3),
    ];
    for call in mine {
        assert!(seen.contains(&call), "{:#x}", call.0);
        assert_eq!(seen.iter().filter(|c| c.0 == call.0).count(), 1);
    }
    if let Ok(path) = std::env::var("MARESIA_CALLS") {
        std::fs::write(path, seen.iter().map(|(h, n)| format!("{h:016X} {n}\n")).collect::<String>()).unwrap();
    }
}
