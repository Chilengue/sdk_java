//! Cobra — jogo da cobrinha no terminal, só com a biblioteca padrão do Rust.
//! Controlo: setas ou W A S D · P pausa · R recomeça · Q sai
use std::collections::VecDeque;
use std::io::{self, Write};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const W: i32 = 26;
const H: i32 = 18;

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Up,
    Down,
    Left,
    Right,
    Pause,
    Restart,
    Quit,
    Other,
}

fn map_char(c: u8) -> Key {
    match c {
        b'w' | b'W' => Key::Up,
        b's' | b'S' => Key::Down,
        b'a' | b'A' => Key::Left,
        b'd' | b'D' => Key::Right,
        b'p' | b'P' | b' ' => Key::Pause,
        b'r' | b'R' => Key::Restart,
        b'q' | b'Q' | 3 | 27 => Key::Quit,
        _ => Key::Other,
    }
}

// ---------- terminal (Windows) ----------
#[cfg(windows)]
mod term {
    use super::{map_char, Key};
    use std::ffi::c_void;

    extern "C" {
        fn _kbhit() -> i32;
        fn _getch() -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut c_void;
        fn GetConsoleMode(h: *mut c_void, m: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut c_void, m: u32) -> i32;
    }

    pub struct Term;

    impl Term {
        pub fn new() -> Term {
            // ativa as sequências de cores ANSI na consola
            unsafe {
                let h = GetStdHandle(-11i32 as u32);
                let mut m = 0;
                if GetConsoleMode(h, &mut m) != 0 {
                    SetConsoleMode(h, m | 0x0004);
                }
            }
            Term
        }
        pub fn poll(&self) -> Option<Key> {
            unsafe {
                if _kbhit() == 0 {
                    return None;
                }
                let c = _getch();
                if c == 0 || c == 224 {
                    return Some(match _getch() {
                        72 => Key::Up,
                        80 => Key::Down,
                        75 => Key::Left,
                        77 => Key::Right,
                        _ => Key::Other,
                    });
                }
                Some(map_char(c as u8))
            }
        }
        pub fn restore(&self) {}
    }
}

// ---------- terminal (Linux / macOS) ----------
#[cfg(not(windows))]
mod term {
    use super::{map_char, Key};
    use std::io::Read;
    use std::process::Command;
    use std::sync::mpsc::{channel, Receiver};

    pub struct Term {
        rx: Receiver<u8>,
    }

    impl Term {
        pub fn new() -> Term {
            let _ = Command::new("stty").args(["-icanon", "-echo"]).status();
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let mut b = [0u8; 1];
                let mut stdin = std::io::stdin();
                while stdin.read_exact(&mut b).is_ok() {
                    if tx.send(b[0]).is_err() {
                        break;
                    }
                }
            });
            Term { rx }
        }
        pub fn poll(&self) -> Option<Key> {
            let c = self.rx.try_recv().ok()?;
            if c == 27 {
                // setas: ESC [ A/B/C/D
                std::thread::sleep(std::time::Duration::from_millis(2));
                if self.rx.try_recv().ok() == Some(b'[') {
                    return Some(match self.rx.try_recv().ok() {
                        Some(b'A') => Key::Up,
                        Some(b'B') => Key::Down,
                        Some(b'C') => Key::Right,
                        Some(b'D') => Key::Left,
                        _ => Key::Other,
                    });
                }
                return Some(Key::Quit);
            }
            Some(map_char(c))
        }
        pub fn restore(&self) {
            let _ = Command::new("stty").args(["icanon", "echo"]).status();
        }
    }
}

// ---------- lógica do jogo ----------
#[derive(Clone, Copy, PartialEq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }
    fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
}

struct Game {
    snake: VecDeque<(i32, i32)>, // frente = cabeça
    dir: Dir,
    queued: VecDeque<Dir>,
    food: (i32, i32),
    score: u32,
    alive: bool,
    won: bool,
    paused: bool,
    rng: u64,
}

impl Game {
    fn new(seed: u64) -> Game {
        let (cx, cy) = (W / 2, H / 2);
        let mut g = Game {
            snake: VecDeque::from(vec![(cx, cy), (cx - 1, cy), (cx - 2, cy)]),
            dir: Dir::Right,
            queued: VecDeque::new(),
            food: (0, 0),
            score: 0,
            alive: true,
            won: false,
            paused: false,
            rng: seed | 1,
        };
        g.place_food();
        g
    }

    fn rand(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    fn place_food(&mut self) {
        if self.snake.len() as i32 >= W * H {
            self.won = true;
            self.alive = false;
            return;
        }
        loop {
            let p = ((self.rand() % W as u64) as i32, (self.rand() % H as u64) as i32);
            if !self.snake.contains(&p) {
                self.food = p;
                return;
            }
        }
    }

    fn turn(&mut self, d: Dir) {
        let last = *self.queued.back().unwrap_or(&self.dir);
        if d != last && d != last.opposite() && self.queued.len() < 3 {
            self.queued.push_back(d);
        }
    }

    fn step(&mut self) {
        if let Some(d) = self.queued.pop_front() {
            self.dir = d;
        }
        let (hx, hy) = self.snake[0];
        let (dx, dy) = self.dir.delta();
        let head = (hx + dx, hy + dy);
        if head.0 < 0 || head.1 < 0 || head.0 >= W || head.1 >= H {
            self.alive = false;
            return;
        }
        let grow = head == self.food;
        if !grow {
            self.snake.pop_back();
        }
        if self.snake.contains(&head) {
            self.alive = false;
            return;
        }
        self.snake.push_front(head);
        if grow {
            self.score += 10;
            self.place_food();
        }
    }

    /// Fica mais rápido à medida que a pontuação sobe.
    fn tick(&self) -> Duration {
        Duration::from_millis(150 - (self.score as u64 / 10 * 4).min(85))
    }
}

// ---------- desenho ----------
const WALL: &str = "\x1b[48;5;240m  ";
const EMPTY: &str = "\x1b[48;5;235m  ";
const BODY: &str = "\x1b[48;5;34m  ";
const HEAD: &str = "\x1b[48;5;46m\x1b[38;5;16m••";
const FOOD: &str = "\x1b[48;5;235m\x1b[38;5;196m●●";

fn render(g: &Game, best: u32, out: &mut String) {
    use std::fmt::Write as _;
    out.clear();
    out.push_str("\x1b[H\x1b[0m");
    let _ = writeln!(out, "  \x1b[1;32mCOBRA\x1b[0m   pontos: \x1b[1m{:<5}\x1b[0m recorde: {:<5}\x1b[K", g.score, best);

    let mut grid = vec![0u8; (W * H) as usize];
    for (i, &(x, y)) in g.snake.iter().enumerate() {
        grid[(y * W + x) as usize] = if i == 0 { 2 } else { 1 };
    }
    if !g.won {
        grid[(g.food.1 * W + g.food.0) as usize] = 3;
    }

    let border = WALL.repeat((W + 2) as usize) + "\x1b[0m\n";
    out.push_str(&border);
    for y in 0..H {
        out.push_str(WALL);
        for x in 0..W {
            out.push_str(match grid[(y * W + x) as usize] {
                1 => BODY,
                2 => HEAD,
                3 => FOOD,
                _ => EMPTY,
            });
        }
        out.push_str(WALL);
        out.push_str("\x1b[0m\n");
    }
    out.push_str(&border);

    let msg = if g.won {
        "\x1b[1;33m  GANHASTE! A cobra encheu o campo.  R recomeça · Q sai"
    } else if !g.alive {
        "\x1b[1;31m  FIM DE JOGO!\x1b[0m  R recomeça · Q sai"
    } else if g.paused {
        "\x1b[1;33m  PAUSA\x1b[0m  P continua"
    } else {
        "  setas/WASD mover · P pausa · Q sai"
    };
    out.push_str(msg);
    out.push_str("\x1b[0m\x1b[K\n");
}

fn seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(42)
}

fn record_file() -> std::path::PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    std::path::Path::new(&home).join(".cobra_recorde")
}

fn main() {
    let term = term::Term::new();
    let mut best: u32 = std::fs::read_to_string(record_file()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let mut g = Game::new(seed());
    let mut buf = String::with_capacity(16 * 1024);
    let mut last = Instant::now();
    let mut dirty = true;
    let stdout = io::stdout();

    print!("\x1b[?25l\x1b[2J");
    'game: loop {
        while let Some(k) = term.poll() {
            dirty = true;
            match k {
                Key::Quit => break 'game,
                Key::Pause if g.alive => g.paused = !g.paused,
                Key::Restart if !g.alive => {
                    g = Game::new(seed());
                    last = Instant::now();
                }
                Key::Up => g.turn(Dir::Up),
                Key::Down => g.turn(Dir::Down),
                Key::Left => g.turn(Dir::Left),
                Key::Right => g.turn(Dir::Right),
                _ => {}
            }
        }
        if g.alive && !g.paused && last.elapsed() >= g.tick() {
            last = Instant::now();
            g.step();
            dirty = true;
            if !g.alive && g.score > best {
                best = g.score;
                let _ = std::fs::write(record_file(), best.to_string());
            }
        }
        if dirty {
            render(&g, best, &mut buf);
            let mut out = stdout.lock();
            let _ = out.write_all(buf.as_bytes());
            let _ = out.flush();
            dirty = false;
        }
        sleep(Duration::from_millis(8)); // poupa CPU
    }
    term.restore();
    print!("\x1b[0m\x1b[?25h\n");
    let _ = io::stdout().flush();
}
