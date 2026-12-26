use macroquad::prelude::*;
use noise::{NoiseFn, Perlin};
use std::collections::HashMap;

const WORLD_RADIUS: i32 = 28;
const BLOCK: f32 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Block { Grass, Dirt, Stone, Sand, Wood, Leaves, Water }

impl Block {
    fn color(self) -> Color {
        match self {
            Block::Grass => Color::from_rgba(89, 166, 76, 255),
            Block::Dirt => Color::from_rgba(121, 82, 54, 255),
            Block::Stone => Color::from_rgba(115, 123, 133, 255),
            Block::Sand => Color::from_rgba(218, 198, 137, 255),
            Block::Wood => Color::from_rgba(116, 77, 43, 255),
            Block::Leaves => Color::from_rgba(45, 125, 65, 255),
            Block::Water => Color::from_rgba(42, 119, 190, 170),
        }
    }
    fn texture_index(self) -> usize {
        match self {
            Block::Grass => 0, Block::Dirt => 1, Block::Stone => 2,
            Block::Sand => 3, Block::Wood => 4, Block::Leaves => 5,
            Block::Water => 6,
        }
    }
}

fn make_block_texture(base: Color, seed: u32) -> Texture2D {
    let mut image = Image::gen_image_color(16, 16, base);
    for y in 0..16_u32 {
        for x in 0..16_u32 {
            let n = (x * 37 + y * 73 + seed * 19 + x * y * 11) % 29;
            let pattern = match seed {
                1 => if n % 7 == 0 { 0.13 } else if n % 5 == 0 { -0.07 } else { 0.0 },
                2 => if n % 4 == 0 { -0.10 } else { 0.025 },
                3 => if (x / 4 + y / 4) % 2 == 0 { 0.045 } else { -0.045 },
                4 => if n % 6 == 0 { 0.12 } else { -0.025 },
                5 => if x % 4 == 0 { -0.13 } else { 0.015 },
                6 => if n % 3 == 0 { 0.09 } else { -0.035 },
                _ => 0.0,
            };
            let delta = (n as f32 - 14.0) / 900.0 + pattern;
            image.set_pixel(x, y, Color::new(
                (base.r + delta).clamp(0.0, 1.0),
                (base.g + delta).clamp(0.0, 1.0),
                (base.b + delta).clamp(0.0, 1.0), base.a));
        }
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    texture
}

type Pos = (i32, i32, i32);

struct Game {
    blocks: HashMap<Pos, Block>,
    selected: usize,
    player: Vec3,
    velocity_y: f32,
    yaw: f32,
    pitch: f32,
    on_ground: bool,
    mouse_locked: bool,
    day: f32,
    textures: [Texture2D; 7],
}

fn height(noise: &Perlin, x: i32, z: i32) -> i32 {
    let a = noise.get([x as f64 * 0.035, z as f64 * 0.035]);
    let b = noise.get([x as f64 * 0.09 + 50.0, z as f64 * 0.09]);
    (5.0 + a * 5.0 + b * 1.7).round() as i32
}

impl Game {
    fn new() -> Self {
        let mut blocks = HashMap::new();
        let noise = Perlin::new(42);

        for x in -WORLD_RADIUS..=WORLD_RADIUS {
            for z in -WORLD_RADIUS..=WORLD_RADIUS {
                let h = height(&noise, x, z).max(1);
                for y in 0..=h {
                    let block = if y == h { Block::Grass }
                        else if y >= h - 3 { Block::Dirt }
                        else { Block::Stone };
                    blocks.insert((x, y, z), block);
                }
                if h > 4 && (x * 17 + z * 31).rem_euclid(47) == 0 {
                    for dy in 1..=4 { blocks.insert((x, h + dy, z), Block::Wood); }
                    for dx in -2_i32..=2 {
                        for dz in -2_i32..=2 {
                            for dy in 3_i32..=5 {
                                let canopy = (dx * dx + dz * dz) as f32 / 5.0
                                    + ((dy - 4) * (dy - 4)) as f32 / 2.4;
                                if canopy <= 2.35 {
                                    let p = (x + dx, h + dy, z + dz);
                                    blocks.entry(p).or_insert(Block::Leaves);
                                }
                            }
                        }
                    }
                }
            }
        }
        let textures = [
            make_block_texture(Color::from_rgba(91, 166, 66, 255), 1),
            make_block_texture(Color::from_rgba(126, 83, 52, 255), 2),
            make_block_texture(Color::from_rgba(126, 132, 140, 255), 3),
            make_block_texture(Color::from_rgba(218, 198, 137, 255), 4),
            make_block_texture(Color::from_rgba(133, 91, 51, 255), 5),
            make_block_texture(Color::from_rgba(48, 132, 61, 255), 6),
            make_block_texture(Color::from_rgba(43, 126, 204, 190), 7),
        ];
        Self {
            blocks, selected: 0,
            player: vec3(0.0, 13.0, 0.0), velocity_y: 0.0,
            yaw: 0.0, pitch: 0.0, on_ground: false,
            mouse_locked: false, day: 0.0, textures,
        }
    }

    fn forward(&self) -> Vec3 {
        vec3(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos())
    }

    fn block_at(&self, p: Pos) -> bool { self.blocks.contains_key(&p) }

    fn ray_block(&self, max_dist: f32) -> Option<(Pos, Pos)> {
        let dir = self.forward();
        let mut previous = (self.player.x.floor() as i32, self.player.y.floor() as i32, self.player.z.floor() as i32);
        for i in 1..(max_dist * 20.0) as i32 {
            let p = self.player + dir * (i as f32 * 0.05);
            let cell = (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
            if self.block_at(cell) { return Some((cell, previous)); }
            previous = cell;
        }
        None
    }

    fn update(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::Escape) {
            self.mouse_locked = !self.mouse_locked;
            if self.mouse_locked { set_cursor_grab(true); show_mouse(false); }
            else { set_cursor_grab(false); show_mouse(true); }
        }
        if self.mouse_locked {
            let md = mouse_delta_position();
            self.yaw += md.x * 2.8;
            self.pitch = (self.pitch + md.y * 2.8).clamp(-1.48, 1.48);
        }

        let mut wish = Vec3::ZERO;
        let f = vec3(self.yaw.sin(), 0.0, self.yaw.cos());
        let r = vec3(-f.z, 0.0, f.x);
        if is_key_down(KeyCode::W) { wish += f; }
        if is_key_down(KeyCode::S) { wish -= f; }
        if is_key_down(KeyCode::D) { wish += r; }
        if is_key_down(KeyCode::A) { wish -= r; }
        if wish.length() > 0.0 {
            wish = wish.normalize() * if is_key_down(KeyCode::LeftShift) { 9.0 } else { 5.5 };
        }
        self.player.x += wish.x * dt;
        self.player.z += wish.z * dt;

        if is_key_pressed(KeyCode::Space) && self.on_ground { self.velocity_y = 8.0; self.on_ground = false; }
        self.velocity_y -= 22.0 * dt;
        self.player.y += self.velocity_y * dt;
        let feet = (self.player.y - 1.65).floor() as i32;
        let px = self.player.x.floor() as i32;
        let pz = self.player.z.floor() as i32;
        if self.block_at((px, feet, pz)) && self.velocity_y <= 0.0 {
            self.player.y = feet as f32 + 2.65;
            self.velocity_y = 0.0;
            self.on_ground = true;
        }

        if is_key_pressed(KeyCode::Key1) { self.selected = 0; }
        if is_key_pressed(KeyCode::Key2) { self.selected = 1; }
        if is_key_pressed(KeyCode::Key3) { self.selected = 2; }
        if is_key_pressed(KeyCode::Key4) { self.selected = 3; }
        if is_mouse_button_pressed(MouseButton::Left) {
            if let Some((hit, _)) = self.ray_block(6.0) { self.blocks.remove(&hit); }
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            if let Some((_, place)) = self.ray_block(6.0) {
                if (place.0 - px).abs() + (place.1 - feet).abs() + (place.2 - pz).abs() > 1 {
                    let b = [Block::Grass, Block::Dirt, Block::Stone, Block::Wood][self.selected];
                    self.blocks.insert(place, b);
                }
            }
        }
        self.day += dt * 0.035;
    }

    fn draw_world(&self) {
        let eye = self.player + vec3(0.0, 0.15, 0.0);
        let target = eye + self.forward();
        set_camera(&Camera3D {
            position: eye, target, up: vec3(0.0, 1.0, 0.0),
            fovy: 72.0_f32.to_radians(), z_near: 0.05, z_far: 180.0,
            ..Default::default()
        });

        let center = (self.player.x as i32, self.player.z as i32);
        let mut visible: Vec<(f32, Pos, Block)> = self.blocks.iter()
            .filter_map(|(p, b)| {
                let dx = p.0 - center.0; let dz = p.2 - center.1;
                if dx.abs() > 12 || dz.abs() > 12 { return None; }
                // Пропускаем кубы, полностью закрытые соседними блоками.
                let (x, y, z) = *p;
                let exposed =
                    !self.block_at((x + 1, y, z)) || !self.block_at((x - 1, y, z)) ||
                    !self.block_at((x, y + 1, z)) || !self.block_at((x, y - 1, z)) ||
                    !self.block_at((x, y, z + 1)) || !self.block_at((x, y, z - 1));
                if !exposed { return None; }
                let d = (dx * dx + dz * dz) as f32;
                Some((d, *p, *b))
            }).collect();
        visible.sort_by(|a, b| b.0.total_cmp(&a.0));

        for (_, p, b) in visible {
            let c = vec3(p.0 as f32, p.1 as f32, p.2 as f32);
            let shade = 0.82 + ((p.0 * 13 + p.2 * 7).rem_euclid(11) as f32) * 0.018;
            let base = b.color();
            let color = Color::new(base.r * shade, base.g * shade, base.b * shade, base.a);
            let texture = &self.textures[b.texture_index()];
            draw_cube(c, vec3(BLOCK, BLOCK, BLOCK), Some(texture), color);
        }
        set_default_camera();
    }

    fn draw_ui(&self) {
        let w = screen_width(); let h = screen_height();
        draw_line(w * 0.5 - 8.0, h * 0.5, w * 0.5 + 8.0, h * 0.5, 2.0, WHITE);
        draw_line(w * 0.5, h * 0.5 - 8.0, w * 0.5, h * 0.5 + 8.0, 2.0, WHITE);

        draw_rectangle(14.0, 14.0, 300.0, 72.0, Color::new(0.02, 0.04, 0.08, 0.72));
        draw_text("RUSTCRAFT+", 26.0, 40.0, 22.0, Color::from_rgba(170, 235, 255, 255));
        draw_text(&format!("XYZ  {:.1}  {:.1}  {:.1}", self.player.x, self.player.y, self.player.z),
            26.0, 66.0, 18.0, WHITE);

        let slot_w = 54.0;
        let start = w * 0.5 - slot_w * 2.0;
        for i in 0..4 {
            let x = start + i as f32 * slot_w;
            draw_rectangle(x, h - 76.0, 50.0, 50.0, Color::new(0.02, 0.03, 0.06, 0.8));
            draw_rectangle_lines(x, h - 76.0, 50.0, 50.0, if i == self.selected { 3.0 } else { 1.0 },
                if i == self.selected { SKYBLUE } else { GRAY });
            let c = [Block::Grass, Block::Dirt, Block::Stone, Block::Wood][i].color();
            draw_rectangle(x + 13.0, h - 63.0, 24.0, 24.0, c);
            draw_text(&(i + 1).to_string(), x + 4.0, h - 60.0, 14.0, WHITE);
        }
        draw_text("WASD move  |  SPACE jump  |  LMB mine  |  RMB place  |  ESC mouse",
            16.0, h - 14.0, 17.0, WHITE);
        if !self.mouse_locked {
            draw_rectangle(w * 0.5 - 190.0, h * 0.5 + 35.0, 380.0, 44.0, BLACK.with_alpha(0.72));
            draw_text("CLICK GAME TO CAPTURE MOUSE  •  ESC TO RELEASE",
                w * 0.5 - 174.0, h * 0.5 + 63.0, 18.0, WHITE);
        }
    }
}

#[macroquad::main("RustCraft+")]
async fn main() {
    let mut game = Game::new();
    loop {
        let dt = get_frame_time().min(0.04);
        if is_mouse_button_pressed(MouseButton::Left) && !game.mouse_locked {
            game.mouse_locked = true; set_cursor_grab(true); show_mouse(false);
        }
        game.update(dt);

        let sky = Color::new(0.30, 0.58, 0.88, 1.0);
        clear_background(sky);
        game.draw_world();
        game.draw_ui();
        next_frame().await;
    }
}
