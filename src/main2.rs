use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};
use rand::RngExt;
use rand::rngs::ThreadRng;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::game_of_life::GameOfLife;

const WIDTH: usize = 44;
const HEIGHT: usize = 11;
const SCALE: usize = 8;
const REFRESH: Duration = Duration::from_millis(16);

pub mod game_of_life;

#[derive(Clone)]
struct Screen {
    width: usize,
    height: usize,
    pixels: Arc<Mutex<Vec<Color32>>>,
}

impl Screen {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: Arc::new(Mutex::new(vec![Color32::BLACK; width * height])),
        }
    }

    fn set_pixel(&self, x: usize, y: usize, color: Color32) {
        if x < self.width && y < self.height {
            self.pixels.lock().unwrap()[y * self.width + x] = color;
        }
    }
}

fn window_size(screen: &Screen, scale: usize) -> Vec2 {
    Vec2::new(
        (screen.width * scale) as f32,
        (screen.height * scale) as f32,
    )
}

fn cell_rect(origin: Pos2, x: usize, y: usize, scale: usize) -> Rect {
    let min = origin + Vec2::new((x * scale) as f32, (y * scale) as f32);
    Rect::from_min_size(min, Vec2::splat(scale as f32))
}

struct ScreenApp {
    screen: Screen,
    scale: usize,
}

impl eframe::App for ScreenApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let (response, painter) =
            ui.allocate_painter(window_size(&self.screen, self.scale), Sense::hover());
        let pixels = self.screen.pixels.lock().unwrap();
        for y in 0..self.screen.height {
            for x in 0..self.screen.width {
                let color = pixels[y * self.screen.width + x];
                let rect = cell_rect(response.rect.min, x, y, self.scale);
                painter.rect_filled(rect, 0.0, color);
            }
        }
        drop(pixels);
        ui.ctx().request_repaint_after(REFRESH);
    }
}

const MIN_POINTS_TO_GENERATE: usize = 45;
const MAX_POINTS_TO_GENERATE: usize = 100;

struct SeedGenerator {
    rng: ThreadRng,
}

impl SeedGenerator {
    fn new() -> Self {
        Self { rng: rand::rng() }
    }

    fn generate_coordinates(&mut self) -> Vec<(usize, usize)> {
        // Pick a random number of coordinates between MIN and MAX (inclusive)
        let count = self
            .rng
            .random_range(MIN_POINTS_TO_GENERATE..=MAX_POINTS_TO_GENERATE);

        // Generate `count` pairs where 0 <= x < WIDTH and 0 <= y < HEIGHT
        (0..count)
            .map(|_| {
                let x = self.rng.random_range(0..WIDTH);
                let y = self.rng.random_range(0..HEIGHT);
                (x, y)
            })
            .collect()
    }
}

const FRAMES_PER_SECOND: usize = 14;
const MILLIS_BETWEEN_FRAMES: u64 = (1000.0 / FRAMES_PER_SECOND as f32) as u64;

fn program(screen: Screen) {
    let mut game_of_life: GameOfLife<WIDTH, HEIGHT> = GameOfLife::empty();
    let mut seed_gen = SeedGenerator::new();
    game_of_life
        .set_seed(&seed_gen.generate_coordinates())
        .expect("Failed to set seed");

    loop {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let color = if game_of_life.get_pixel_usize(x, y) {
                    Color32::PURPLE
                } else {
                    Color32::BLACK
                };

                screen.set_pixel(x, y, color);
            }
        }

        thread::sleep(Duration::from_millis(MILLIS_BETWEEN_FRAMES));

        if !game_of_life.update() {
            // No update, we're stuck.
            game_of_life = GameOfLife::empty();
            game_of_life
                .set_seed(&seed_gen.generate_coordinates())
                .expect("Failed to set new seed");

            // Sleep a few extra frames in the last state.
            thread::sleep(Duration::from_millis(3 * MILLIS_BETWEEN_FRAMES));

            // Show one frame of full purple during reset.
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    screen.set_pixel(x, y, Color32::PURPLE);
                }
            }
            thread::sleep(Duration::from_millis(MILLIS_BETWEEN_FRAMES));

            // Show one frame of full black.
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    screen.set_pixel(x, y, Color32::BLACK);
                }
            }
            thread::sleep(Duration::from_millis(MILLIS_BETWEEN_FRAMES));
        }
    }
}

fn main() -> eframe::Result {
    let screen = Screen::new(WIDTH, HEIGHT);
    let program_screen = screen.clone();
    thread::spawn(move || program(program_screen));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("game-of-badge")
            .with_inner_size(window_size(&screen, SCALE))
            .with_resizable(false),
        ..Default::default()
    };

    eframe::run_native(
        "game-of-badge",
        options,
        Box::new(|_cc| {
            Ok(Box::new(ScreenApp {
                screen,
                scale: SCALE,
            }))
        }),
    )
}
