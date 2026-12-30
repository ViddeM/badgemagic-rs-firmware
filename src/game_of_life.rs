const STATES_TO_STORE: usize = 10;

type Map<const WIDTH: usize, const HEIGHT: usize> = [[bool; WIDTH]; HEIGHT];

pub struct GameOfLife<const WIDTH: usize, const HEIGHT: usize> {
    map: Map<WIDTH, HEIGHT>,
    last_states: [Map<WIDTH, HEIGHT>; STATES_TO_STORE],
    curr_index: usize,
}

impl<const WIDTH: usize, const HEIGHT: usize> GameOfLife<WIDTH, HEIGHT> {
    pub fn empty() -> Self {
        Self {
            map: [[false; WIDTH]; HEIGHT],
            last_states: [[[false; WIDTH]; HEIGHT]; STATES_TO_STORE],
            curr_index: 0,
        }
    }

    pub fn set_seed(&mut self, seed: &[(usize, usize)]) -> Result<(), ()> {
        for (x, y) in seed.into_iter() {
            self.set_pixel(*x, *y)?;
        }

        Ok(())
    }

    fn set_pixel(&mut self, x: usize, y: usize) -> Result<(), ()> {
        if x >= WIDTH || y >= HEIGHT {
            return Err(());
        }

        self.map[y][x] = true;

        Ok(())
    }

    /// Updates the game 1 tick, returns whether the state changed or not.
    /// Also returns false if a loop is detected!
    pub fn update(&mut self) -> bool {
        let new = self.next();

        for state in self.last_states.iter() {
            if &new == state {
                return false;
            }
        }

        self.last_states[self.curr_index] = self.map;
        self.curr_index = (self.curr_index + 1) % STATES_TO_STORE;

        self.map = new;

        true
    }

    fn next(&self) -> [[bool; WIDTH]; HEIGHT] {
        let mut new_map = [[false; WIDTH]; HEIGHT];

        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let current = self.get_pixel_usize(x, y);

                let new = match (current, self.neighbours(x, y)) {
                    (true, ..=1) => false,
                    (true, 2 | 3) => true,
                    (true, 3..) => false,
                    (false, 3) => true,
                    (false, _) => false,
                };

                new_map[y][x] = new;
            }
        }

        new_map
    }

    /// Returns whether the pixel at the given pixel is set or not.
    /// If the pixel is out of bounds, returns None.
    pub fn get_pixel_usize(&self, x: usize, y: usize) -> bool {
        self.get_pixel(x as i32, y as i32)
    }

    /// Returns whether the pixel at the given pixel is set or not.
    /// If the pixel is out of bounds, loops around.
    pub fn get_pixel(&self, x: i32, y: i32) -> bool {
        let mut x = x;
        while x < 0 {
            x += WIDTH as i32;
        }

        let mut y = y;
        while y < 0 {
            y += HEIGHT as i32;
        }

        let x = (x as usize) % WIDTH;
        let y = (y as usize) % HEIGHT;

        self.map[y][x]
    }

    fn neighbours(&self, x: usize, y: usize) -> usize {
        let x = x as i32;
        let y = y as i32;

        let mut count = 0;
        for dx in x - 1..=x + 1 {
            for dy in y - 1..=y + 1 {
                if (dx, dy) != (x, y) && self.get_pixel(dx, dy) {
                    count += 1;
                }
            }
        }

        count
    }
}
