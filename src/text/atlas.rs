use crate::{get_context, get_quad_context, math::Rect, texture::Image, Color};

use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub struct Sprite {
    pub rect: Rect,
}

#[derive(Debug, Eq, PartialEq, Hash, Clone, Copy)]
pub enum SpriteKey {
    Texture(miniquad::TextureId),
    Id(u64),
}
pub struct Atlas {
    texture: miniquad::TextureId,
    image: Image,
    pub sprites: HashMap<SpriteKey, Sprite>,
    cursor_x: usize,
    cursor_y: usize,
    max_line_height: usize,

    pub dirty: bool,

    filter: miniquad::FilterMode,

    unique_id: u64,
}

impl Drop for Atlas {
    fn drop(&mut self) {
        let ctx = &mut get_context().quad_context;
        ctx.delete_texture(self.texture);
    }
}

impl Atlas {
    // pixel gap between glyphs in the atlas
    const GAP: usize = 2;
    // well..
    const UNIQUENESS_OFFSET: u64 = 100000;

    pub fn new(ctx: &mut dyn miniquad::RenderingBackend, filter: miniquad::FilterMode) -> Atlas {
        let image = Image::gen_image_color(512, 512, Color::new(0.0, 0.0, 0.0, 0.0));
        let texture = ctx.new_texture_from_rgba8(image.width, image.height, &image.bytes);
        ctx.texture_set_filter(
            texture,
            miniquad::FilterMode::Nearest,
            miniquad::MipmapFilterMode::None,
        );

        Atlas {
            image,
            texture,
            cursor_x: 0,
            cursor_y: 0,
            dirty: false,
            max_line_height: 0,
            sprites: HashMap::new(),
            filter,
            unique_id: Self::UNIQUENESS_OFFSET,
        }
    }

    pub fn new_unique_id(&mut self) -> SpriteKey {
        self.unique_id += 1;

        SpriteKey::Id(self.unique_id)
    }

    pub fn set_filter(&mut self, filter_mode: miniquad::FilterMode) {
        let ctx = get_quad_context();
        self.filter = filter_mode;
        ctx.texture_set_filter(self.texture, filter_mode, miniquad::MipmapFilterMode::None);
    }

    pub fn get(&self, key: SpriteKey) -> Option<Sprite> {
        self.sprites.get(&key).cloned()
    }

    pub const fn width(&self) -> u16 {
        self.image.width
    }

    pub const fn height(&self) -> u16 {
        self.image.height
    }

    pub fn texture(&mut self) -> miniquad::TextureId {
        let ctx = get_quad_context();
        if self.dirty {
            self.dirty = false;
            let (texture_width, texture_height) = ctx.texture_size(self.texture);
            if texture_width != self.image.width as _ || texture_height != self.image.height as _ {
                ctx.delete_texture(self.texture);

                self.texture = ctx.new_texture_from_rgba8(
                    self.image.width,
                    self.image.height,
                    &self.image.bytes[..],
                );
                ctx.texture_set_filter(self.texture, self.filter, miniquad::MipmapFilterMode::None);
            } else {
                ctx.texture_update(self.texture, &self.image.bytes);
            }
        }

        self.texture
    }

    pub fn get_uv_rect(&self, key: SpriteKey) -> Option<Rect> {
        let ctx = get_quad_context();
        self.get(key).map(|sprite| {
            let (w, h) = ctx.texture_size(self.texture);

            Rect::new(
                sprite.rect.x / w as f32,
                sprite.rect.y / h as f32,
                sprite.rect.w / w as f32,
                sprite.rect.h / h as f32,
            )
        })
    }

    pub fn cache_sprite(&mut self, key: SpriteKey, sprite: Image) {
        let (width, height) = (sprite.width as usize, sprite.height as usize);

        // Include the left gutter when deciding whether to wrap. A row
        // with only one spare pixel used to trigger a whole atlas resize.
        if self.cursor_x + Self::GAP + width > self.image.width as usize {
            self.cursor_y += self.max_line_height + Self::GAP * 2;
            self.cursor_x = 0;
            self.max_line_height = 0;
        }
        let x = self.cursor_x + Self::GAP;
        let y = self.cursor_y;

        if y + height > self.image.height as usize || x + width > self.image.width as usize {
            let mut sprites = self.sprites.drain().collect::<Vec<_>>();
            // Pack tall rows first. Ties keep the previous spatial order,
            // independent of the HashMap's randomized iteration order.
            sprites.sort_unstable_by_key(|(_, s)| {
                (
                    std::cmp::Reverse(s.rect.h as u16),
                    s.rect.y as u16,
                    s.rect.x as u16,
                )
            });
            self.cursor_x = 0;
            self.cursor_y = 0;
            self.max_line_height = 0;

            let new_width = self
                .image
                .width
                .checked_mul(2)
                .expect("atlas width overflow");
            let new_height = self
                .image
                .height
                .checked_mul(2)
                .expect("atlas height overflow");
            let new_image =
                Image::gen_image_color(new_width, new_height, Color::new(0.0, 0.0, 0.0, 0.0));
            let old_image = std::mem::replace(&mut self.image, new_image);
            for (key, sprite) in sprites {
                let image = old_image.sub_image(sprite.rect);
                self.cache_sprite(key, image);
            }
            drop(old_image);
            return self.cache_sprite(key, sprite);
        }
        self.max_line_height = self.max_line_height.max(height);
        self.cursor_x = x + width + Self::GAP;
        self.dirty = true;
        let stride = self.image.width as usize * 4;
        let row = width * 4;
        for j in 0..height {
            let dest = (y + j) * stride + x * 4;
            self.image.bytes[dest..dest + row]
                .copy_from_slice(&sprite.bytes[j * row..(j + 1) * row]);
        }
        self.sprites.insert(
            key,
            Sprite {
                rect: Rect::new(x as f32, y as f32, width as f32, height as f32),
            },
        );
    }
}
